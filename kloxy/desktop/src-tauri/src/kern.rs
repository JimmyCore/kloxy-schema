//! Core thread: one thread owns the `kxcore::Workspace`. Tauri commands send jobs and wait for the answer. The workspace
//! is not `Send` (Rc caches), so it lives in this thread only. While an AI request runs, the thread asks for results every
//! 40 ms and reports changes as the event "ai".
//!
//! An error (panic) in a job neither ends the thread nor leaves the UI waiting: the job reports an error text, an undo
//! step it began is taken back (`Workspace::run_guarded`).
//!
//! Follow-up (linked texts, references, PLC; `kxcore::plant::follow`) after jobs that changed something: not before the
//! answer, but when the core is free. So the answer and the new sheet come first after a release; the event "follow"
//! reports the result.
//!
//! Worker: while a follow-up is pending, a second thread computes its reports ahead on a read copy of the project
//! (`Workspace::follow_ahead_job`) and sends them back as a job. The core thread stays free for input meanwhile; the
//! follow-up runs as soon as the reports are there and only writes. If the worker does not answer, the follow-up computes
//! them itself after `FOLLOW_FALLBACK`. After the follow-up the worker computes navigator, findings and I/O list
//! (`Workspace::lists_job`): the UI takes them from the cache afterwards. The command `page` draws the sheets beside the
//! core itself (`Workspace::page_job`).
//!
//! Saving an EWF project writes the kloxy twin in the core thread and leaves the write-back into the EWF project to a
//! thread of its own (`Workspace::write_back_job`, one at a time); the event "written" says that it is done. Closing the
//! program waits for it ([`wait_for_writes`]).

use kxcore::Workspace;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, sync_channel, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// follow-up as soon as no job came for this long (the UI fetches the sheet right after the release)
const FOLLOW_IDLE: Duration = Duration::from_millis(15);
/// at the latest this long after the change, even when jobs (pointer moves) keep coming
const FOLLOW_LATEST: Duration = Duration::from_millis(60);
/// wait this long for the worker, then the follow-up computes itself
const FOLLOW_FALLBACK: Duration = Duration::from_millis(400);

/// write-backs into an EWF project under way
static WRITING: AtomicUsize = AtomicUsize::new(0);

pub(crate) struct LocalWrite;
impl LocalWrite {
    pub fn begin() -> Self {
        WRITING.fetch_add(1, Ordering::SeqCst);
        Self
    }
}
impl Drop for LocalWrite {
    fn drop(&mut self) {
        WRITING.fetch_sub(1, Ordering::SeqCst);
    }
}

type Job = Box<dyn FnOnce(&mut Option<Workspace>) + Send>;
/// Work for the worker: computes without the workspace and gives the job that puts the result into the core thread.
type Work = Box<dyn FnOnce(&Weak<()>) -> Option<Job> + Send>;

/// Waits until no write-back into an EWF project is under way, at most `limit`: the program ends only after it.
pub fn wait_for_writes(limit: Duration) {
    let t = Instant::now();
    while WRITING.load(Ordering::SeqCst) > 0 && t.elapsed() < limit {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The handle of the UI on the core thread.
#[derive(Clone)]
pub struct CoreHandle {
    tx: Sender<Job>,
    meter: WorkerMeter,
    saves: Arc<tokio::sync::Mutex<()>>,
}

#[derive(Clone, Default)]
struct WorkerMeter {
    active: Arc<AtomicUsize>,
    pending: Pending,
}
impl CoreHandle {
    pub(crate) fn worker_counts(&self) -> serde_json::Value {
        let pending = self.meter.pending.lock().unwrap();
        serde_json::json!({"active":self.meter.active.load(Ordering::Acquire),"pending":usize::from(pending.is_some()),"limit":PENDING_LIMIT})
    }
    pub async fn save_lock(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.saves.lock().await
    }

    /// Runs `f` in the core thread. Errors (not the `Result` of the job, but a panic in the job or the core thread gone)
    /// come back as text, never as a crash.
    pub async fn call<R: Send + 'static>(&self, f: impl FnOnce(&mut Workspace) -> R + Send + 'static) -> Result<R, String> {
        let (tx, rx) = tokio::sync::oneshot::channel::<Result<R, String>>();
        let sent = self.tx.send(Box::new(move |w: &mut Option<Workspace>| {
            let ws = w.get_or_insert_with(Workspace::default);
            ws.write_behind = true;
            // an error in a job must neither end the core thread nor leave the UI waiting
            let _ = tx.send(ws.run_guarded(f));
        }));
        if sent.is_err() {
            return Err("Der Kern läuft nicht mehr. kloxy.ai bitte neu starten.".into());
        }
        match rx.await {
            Ok(r) => r,
            Err(_) => Err("Der Auftrag an den Kern wurde nicht beantwortet. kloxy.ai bitte neu starten.".into()),
        }
    }

    /// Runs `f` in the core thread without waiting for it (putting results away). A panic drops only this job.
    pub fn post(&self, f: impl FnOnce(&mut Workspace) + Send + 'static) {
        let _ = self.tx.send(Box::new(move |w: &mut Option<Workspace>| {
            if let Some(ws) = w.as_mut() {
                ws.write_behind = true;
                let _ = ws.run_guarded(f);
            }
        }));
    }

    /// Like [`call`](Self::call) for jobs that give a `Result<T, String>` themselves: both kinds of error become one.
    pub async fn call_r<T: Send + 'static>(&self, f: impl FnOnce(&mut Workspace) -> Result<T, String> + Send + 'static) -> Result<T, String> {
        self.call(f).await.and_then(|r| r)
    }
}

/// `emit("ai")` is called when the state of the AI changed, `emit("follow")` when a follow-up is done, `emit("written")`
/// when a write-back into an EWF project is done.
pub fn spawn(project: Option<PathBuf>, emit: impl Fn(&'static str) + Send + 'static) -> CoreHandle {
    let (tx, rx) = channel::<Job>();
    let meter = WorkerMeter::default();
    let mut worker = spawn_metered(tx.clone(), meter.clone());
    let core = tx.clone();
    std::thread::Builder::new()
        .name("kern".into())
        .spawn(move || {
            // the first open must not end the thread either: then kloxy.ai starts without a schematic
            let mut ws: Option<Workspace> = project.and_then(|p| catch_unwind(AssertUnwindSafe(|| Workspace::open(&p))).ok());
            let mut seen = 0u64;
            // since when a follow-up is pending; the state of the result reported last
            let mut due: Option<Instant> = None;
            let mut told: Option<u64> = None;
            let mut written = 0u64;
            loop {
                let busy = ws.as_ref().and_then(|w| catch_unwind(AssertUnwindSafe(|| w.ai_busy())).ok()).unwrap_or(false);
                let received = if due.is_some() {
                    rx.recv_timeout(FOLLOW_IDLE)
                } else if busy {
                    rx.recv_timeout(Duration::from_millis(40))
                } else {
                    rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
                };
                let idle = match received {
                    Ok(job) => {
                        job(&mut ws);
                        false
                    }
                    Err(RecvTimeoutError::Timeout) => true,
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                if let Some(w) = ws.as_mut() {
                    if !w.doc.is_open() {
                        worker.cancel();
                    }
                    let pending = catch_unwind(AssertUnwindSafe(|| w.follow_due())).unwrap_or(false);
                    due = if pending { due.or_else(|| Some(Instant::now())) } else { None };
                    // the worker computes the reports ahead
                    if pending {
                        if let Ok(Some(job)) = catch_unwind(AssertUnwindSafe(|| w.follow_ahead_job())) {
                            worker.submit(Box::new(move |ticket| job.run_while(|| ticket.strong_count() != 0).map(|a| back(move |w| w.doc.take_ahead(a)))));
                        }
                    }
                    let (ready, waiting) = catch_unwind(AssertUnwindSafe(|| (w.doc.ahead_ready(), w.doc.ahead_pending()))).unwrap_or((false, false));
                    let run = due.is_some_and(|t| {
                        if ready {
                            true
                        } else if waiting {
                            t.elapsed() >= FOLLOW_FALLBACK
                        } else {
                            idle || t.elapsed() >= FOLLOW_LATEST
                        }
                    });
                    if run {
                        // a panic in the follow-up: not again at once, only after the next job
                        let _ = catch_unwind(AssertUnwindSafe(|| w.follow_pending()));
                        due = None;
                    }
                    // after the follow-up: the lists in the worker
                    if due.is_none() {
                        if let Ok(Some(job)) = catch_unwind(AssertUnwindSafe(|| w.lists_job())) {
                            worker.submit(Box::new(move |ticket| {
                                let l = job.run_while(|| ticket.strong_count() != 0)?;
                                Some(back(move |w| w.doc.take_lists(l)))
                            }));
                        }
                    }
                    // also the follow-up a command or click caught up with before
                    let ready = catch_unwind(AssertUnwindSafe(|| w.doc.followed_gen())).ok().flatten();
                    if ready.is_some() && ready != told {
                        told = ready;
                        emit("follow");
                    }
                    // a saved twin: the write-back into the EWF project on a thread of its own
                    if let Ok(Some(job)) = catch_unwind(AssertUnwindSafe(|| w.write_back_job())) {
                        write_back(job, core.clone());
                    }
                    let done = w.write_backs_done();
                    if done != written {
                        written = done;
                        emit("written");
                    }
                }
                if let Some(w) = ws.as_mut() {
                    let rev = catch_unwind(AssertUnwindSafe(|| {
                        if w.ai_busy() {
                            w.poll_ai();
                        }
                        // tasks stay: what changed goes into the store
                        if w.ai.rev() != seen {
                            for e in w.ai_persist() {
                                eprintln!("{e}");
                            }
                        }
                        w.ai.rev()
                    }));
                    if let Ok(rev) = rev {
                        if rev != seen {
                            seen = rev;
                            emit("ai");
                        }
                    } else {
                        // the AI poll crashed: draw the state of the sheets again, go on
                        w.recover_after_panic(w.doc.step_mark());
                    }
                }
            }
        })
        .expect("Kern-Thread");
    CoreHandle { tx, meter, saves: Arc::default() }
}

/// Runs a write-back on a thread of its own and gives its result to the core thread; the event "written" follows there.
fn write_back(job: kxcore::workspace::WriteBackJob, core: Sender<Job>) {
    WRITING.fetch_add(1, Ordering::SeqCst);
    let kxs = job.kxs().to_path_buf();
    let spawned = std::thread::Builder::new().name("rueckschreiben".into()).spawn(move || {
        let done = catch_unwind(AssertUnwindSafe(|| job.run()));
        let _ = core.send(Box::new(move |w: &mut Option<Workspace>| {
            if let Some(w) = w.as_mut() {
                match done {
                    Ok(d) => w.take_write_back(d),
                    Err(_) => w.write_back_lost(&kxs),
                }
            }
            WRITING.fetch_sub(1, Ordering::SeqCst);
        }));
    });
    if spawned.is_err() {
        WRITING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The result of the worker as a job for the core thread.
fn back(f: impl FnOnce(&mut Workspace) + Send + 'static) -> Job {
    Box::new(move |w: &mut Option<Workspace>| {
        if let Some(w) = w.as_mut() {
            f(w);
        }
    })
}

/// Only derived data uses this slot. Input, saves and history always go through CoreHandle.
/// A replacement invalidates both running work and results already on the way back to the core.
const PENDING_LIMIT: usize = 1;
type Pending = Arc<Mutex<Option<(Weak<()>, Work)>>>;

struct Worker {
    pending: Pending,
    current: Option<Arc<()>>,
    wake: SyncSender<()>,
}

impl Worker {
    fn cancel(&mut self) {
        if self.current.take().is_some() {
            let old = self.pending.lock().unwrap().take();
            drop(old);
        }
    }

    fn submit(&mut self, work: Work) {
        let ticket = self.current.insert(Arc::new(()));
        let old = self.pending.lock().unwrap().replace((Arc::downgrade(ticket), work));
        drop(old);
        // A full channel already has the only wake-up the worker needs.
        let _ = self.wake.try_send(());
    }
}

fn compute(ticket: Weak<()>, work: Work) -> Option<Job> {
    if ticket.strong_count() == 0 {
        return None;
    }
    let result = work(&ticket)?;
    if ticket.strong_count() == 0 {
        return None;
    }
    Some(Box::new(move |ws| {
        if ticket.strong_count() != 0 {
            result(ws);
        }
    }))
}

#[cfg(test)]
fn spawn_worker(core: Sender<Job>) -> Worker {
    spawn_metered(core, WorkerMeter::default())
}
fn spawn_metered(core: Sender<Job>, meter: WorkerMeter) -> Worker {
    let (wake, rx) = sync_channel(PENDING_LIMIT);
    let pending = meter.pending;
    let tasks = pending.clone();
    std::thread::Builder::new()
        .name("arbeiter".into())
        .spawn(move || {
            while rx.recv().is_ok() {
                let mut slot = tasks.lock().unwrap();
                let next = slot.take();
                if next.is_some() {
                    meter.active.store(1, Ordering::Release);
                }
                drop(slot);
                let Some((ticket, work)) = next else { continue };
                let result = catch_unwind(AssertUnwindSafe(|| compute(ticket, work)));
                meter.active.store(0, Ordering::Release);
                let Ok(Some(result)) = result else { continue };
                if core.send(result).is_err() {
                    break;
                }
            }
        })
        .expect("Arbeiter-Thread");
    Worker { pending, current: None, wake }
}

#[cfg(test)]
mod burst;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_burst_keeps_one_snapshot_and_cancellation_reaches_the_core() {
        let (wake, rx) = sync_channel(PENDING_LIMIT);
        let mut worker = Worker { pending: Arc::default(), current: None, wake };
        let (tx, results) = channel();
        let snapshots = Arc::new(());
        let submit = |worker: &mut Worker, value| {
            let sender = tx.clone();
            let snapshot = snapshots.clone();
            worker.submit(Box::new(move |_| {
                drop(snapshot);
                Some(Box::new(move |_| sender.send(value).unwrap()))
            }));
        };
        for i in 0..100 {
            submit(&mut worker, i);
        }
        assert_eq!(rx.try_iter().count(), 1);
        assert_eq!(Arc::strong_count(&snapshots), 2, "only the latest queued read copy survives");
        let (ticket, work) = worker.pending.lock().unwrap().take().unwrap();
        compute(ticket, work).unwrap()(&mut None);
        assert_eq!(results.try_recv(), Ok(99));
        submit(&mut worker, 100);
        let (ticket, work) = worker.pending.lock().unwrap().take().unwrap();
        let late = compute(ticket, work).unwrap();
        submit(&mut worker, 101);
        late(&mut None);
        assert!(results.try_recv().is_err());
        let (ticket, work) = worker.pending.lock().unwrap().take().unwrap();
        worker.cancel();
        assert!(compute(ticket, work).is_none());
        submit(&mut worker, 102);
        let (ticket, work) = worker.pending.lock().unwrap().take().unwrap();
        compute(ticket, work).unwrap()(&mut None);
        assert_eq!(results.try_recv(), Ok(102));
    }
}
