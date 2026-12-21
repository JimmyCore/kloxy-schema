//! Deterministic pressure on the desktop worker with local agent reads and real editor commands.

use super::*;
use kxcore::pages::{new_project_as, ProjectFormat};
use kxcore::{exec, exec_arg, InputEv};
use std::path::Path;

const EDITS: usize = 100;
const START: &str = "Start";

// Each queued closure owns one lease. The running job is held separately at a rendezvous.
#[derive(Default)]
struct QueueProbe {
    leases: Arc<()>,
    peak: usize,
}

impl QueueProbe {
    fn track(&self, task: Work) -> Work {
        let lease = self.leases.clone();
        Box::new(move |ticket| {
            drop(lease);
            task(ticket)
        })
    }

    fn sample(&mut self) -> Result<(), usize> {
        let queued = Arc::strong_count(&self.leases) - 1;
        self.peak = self.peak.max(queued);
        if queued > PENDING_LIMIT {
            Err(queued)
        } else {
            Ok(())
        }
    }
}

#[test]
fn a_second_retained_job_breaks_the_pending_budget() {
    let mut probe = QueueProbe::default();
    let first = probe.track(Box::new(|_| None));
    probe.sample().unwrap();
    let extra = probe.track(Box::new(|_| None));
    assert_eq!(probe.sample(), Err(2));
    drop((first, extra));
    probe.sample().unwrap();
}

fn text(w: &Workspace) -> String {
    w.doc.model(1).unwrap().texts[0].text.clone()
}

fn open(path: &Path) -> Workspace {
    let mut w = Workspace::open_kxs(path, &[]);
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.set_view_page(1);
    w.view.set_sel_page(1);
    w
}

fn prepare(w: &mut Workspace) -> u32 {
    assert!(exec(w, "tool.text").ok);
    let event = InputEv { kind: "down".into(), page: 1, x: 305., y: 405., tol: 3., shift: false, ctrl: false, alt: false };
    assert!(w.input(event).ask_text.is_some());
    assert!(exec_arg(w, "tool.text.commit", Some(&format!("12\n{START}"))).ok);
    assert!(exec(w, "tool.select").ok);
    assert_eq!(text(w), START);
    w.doc.model(1).unwrap().texts[0].id.as_u32()
}

// Run the actual core mailbox on the test thread so each accepted input and each
// publication can be checked independently, without sleeps or a WebView.
fn dispatch<R: Send + 'static>(core: &CoreHandle, jobs: &std::sync::mpsc::Receiver<Job>, ws: &mut Option<Workspace>, action: impl FnOnce(&mut Workspace) -> R + Send + 'static) -> R {
    let (send, receive) = channel();
    core.post(move |w| send.send(action(w)).unwrap());
    loop {
        jobs.recv_timeout(Duration::from_secs(30)).expect("missing core job")(ws);
        match receive.try_recv() {
            Ok(result) => return result,
            Err(std::sync::mpsc::TryRecvError::Empty) => continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => panic!("core command did not finish"),
        }
    }
}

#[test]
fn edit_burst_with_offline_agent_preserves_saves_and_history() {
    let dir = kxtest::Temp::new("desktop-burst");
    let _settings = kxcore::settings::SettingsHere::enter();
    let _company = kxcore::projdata::CompanyDirHere::enter(dir.path().join("Company"));
    let empty = Path::new("");
    let path = new_project_as("Burst", dir.path(), empty, empty, "H01", ProjectFormat::Kloxy).unwrap();
    let mut w = open(&path);
    let id = prepare(&mut w);
    w.ai.agents = kxagents::agents::Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    let session = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == session).unwrap().ctx_page = 1;
    let mut ws = Some(w);
    let (tx, jobs) = channel();
    let core = CoreHandle { tx: tx.clone(), saves: Default::default() };
    let mut worker = spawn_worker(tx);
    let (started, ready) = channel();
    let (release, gate) = channel();
    worker.submit(Box::new(move |_| {
        started.send(()).unwrap();
        gate.recv().ok()?;
        Some(back(|_| panic!("cancelled work reached the core")))
    }));
    ready.recv_timeout(Duration::from_secs(30)).expect("worker did not start");

    let mut probe = QueueProbe::default();
    let mut latencies = Vec::new();
    let mut checkpoint = None;
    let mut revision = ws.as_ref().unwrap().doc.gen;
    let completed = Arc::new(AtomicUsize::new(0));
    let (agent_reply, reads) = channel();
    for i in 1..=EDITS {
        // Queue a real agent read ahead of every tenth edit. Input time includes waiting for it.
        if i % 10 == 0 {
            let reply = agent_reply.clone();
            core.post(move |w| {
                let result = w.ai_tool(session, "get_page", &serde_json::json!({"page":1}));
                reply.send(result.map(|(data, _)| data.is_object())).unwrap();
            });
        }
        let arg = format!("{id}\nStep {i}");
        let start = Instant::now();
        let out = dispatch(&core, &jobs, &mut ws, move |w| exec_arg(w, "text.set", Some(&arg)));
        latencies.push(start.elapsed());
        if i % 10 == 0 {
            assert_eq!(reads.try_recv().unwrap(), Ok(true));
        }
        assert!(out.ok, "{}", out.message);
        let w = ws.as_mut().unwrap();
        assert!(w.doc.gen > revision);
        revision = w.doc.gen;
        assert_eq!(text(w), format!("Step {i}"));
        let picture = w.doc.page_job(1);
        let count = completed.clone();
        let expected = revision;
        worker.submit(probe.track(Box::new(move |_| {
            count.fetch_add(1, Ordering::Relaxed);
            let out = picture.run();
            Some(back(move |w| {
                assert_eq!(w.doc.gen, expected, "stale revision published");
                w.doc.take_page(&out);
            }))
        })));
        probe.sample().unwrap();
        if i == EDITS / 2 {
            worker.cancel();
            assert!(worker.pending.lock().unwrap().is_none());
            let job = dispatch(&core, &jobs, &mut ws, |w| w.begin_desktop_save(None).unwrap());
            checkpoint = Some(std::thread::spawn(move || job.run()));
        }
    }
    release.send(()).unwrap();
    jobs.recv_timeout(Duration::from_secs(30)).expect("missing latest picture")(&mut ws);
    let executed = completed.load(Ordering::Relaxed);
    assert_eq!(Arc::strong_count(&probe.leases), 1);
    assert_eq!(executed, 1);
    assert_eq!(probe.peak, PENDING_LIMIT);
    let done = checkpoint.unwrap().join().unwrap().unwrap();
    let saved = dispatch(&core, &jobs, &mut ws, move |w| w.finish_desktop_save(done));
    assert!(saved.ok, "{}", saved.message);
    assert_eq!(text(ws.as_ref().unwrap()), format!("Step {EDITS}"));
    assert!(ws.as_ref().unwrap().doc.is_dirty());
    assert_eq!(text(&open(&path)), format!("Step {}", EDITS / 2));
    let job = dispatch(&core, &jobs, &mut ws, |w| w.begin_desktop_save(None).unwrap());
    let done = std::thread::spawn(move || job.run()).join().unwrap().unwrap();
    assert!(dispatch(&core, &jobs, &mut ws, move |w| w.finish_desktop_save(done)).ok);
    assert!(!ws.as_ref().unwrap().doc.is_dirty());
    assert_eq!(text(&open(&path)), format!("Step {EDITS}"));
    for n in (0..EDITS).rev() {
        let out = dispatch(&core, &jobs, &mut ws, |w| exec(w, "edit.undo"));
        assert!(out.ok, "{}", out.message);
        let expected = if n == 0 { START.to_owned() } else { format!("Step {n}") };
        assert_eq!(text(ws.as_ref().unwrap()), expected);
    }
    assert_eq!(text(&open(&path)), format!("Step {EDITS}"));
    latencies.sort_unstable();
    println!(
        "edits={EDITS} max_pending={PENDING_LIMIT} peak={} discarded={} input_p50={:?} input_p95={:?} input_max={:?}",
        probe.peak,
        EDITS - executed,
        latencies[EDITS / 2 - 1],
        latencies[EDITS * 95 / 100 - 1],
        latencies.last().unwrap()
    );
}
