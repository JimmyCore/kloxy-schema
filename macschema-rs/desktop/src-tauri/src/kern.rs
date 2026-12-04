//! Kern-Thread: ein Thread besitzt den `mscore::Workspace`. Tauri-Befehle schicken Aufträge und warten auf die Antwort
//! (Entscheid E2). Das Dokument ist nicht `Send` (Rc-Zwischenspeicher), deshalb lebt es nur in diesem Thread.
//! Läuft eine KI-Anfrage, fragt der Thread alle 40 ms nach Ergebnissen und meldet Änderungen als Ereignis „ai“.
//!
//! Ein Fehler (Panik) in einem Auftrag beendet weder den Thread noch lässt er die Oberfläche warten: der Auftrag meldet
//! einen Fehlertext, ein angefangener Rückgängig-Schritt wird zurückgenommen (`Workspace::run_guarded`).

use mscore::Workspace;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

type Job = Box<dyn FnOnce(&mut Option<Workspace>) + Send>;

/// Griff der Oberfläche auf den Kern-Thread.
#[derive(Clone)]
pub struct CoreHandle {
    tx: Sender<Job>,
}

impl CoreHandle {
    /// Führt `f` im Kern-Thread aus. Fehler (nicht `Result` des Auftrags, sondern: Panik im Auftrag oder Kern-Thread weg)
    /// kommen als Text zurück, nie als Absturz.
    pub async fn call<R: Send + 'static>(&self, f: impl FnOnce(&mut Workspace) -> R + Send + 'static) -> Result<R, String> {
        let (tx, rx) = tokio::sync::oneshot::channel::<Result<R, String>>();
        let sent = self.tx.send(Box::new(move |w: &mut Option<Workspace>| {
            let ws = w.get_or_insert_with(Workspace::default);
            // Ein Fehler in einem Auftrag darf den Kern-Thread nicht beenden und die Oberfläche nicht warten lassen.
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

    /// Wie [`call`](Self::call) für Aufträge, die selbst ein `Result<T, String>` liefern: beide Fehlerarten werden zu einem.
    pub async fn call_r<T: Send + 'static>(&self, f: impl FnOnce(&mut Workspace) -> Result<T, String> + Send + 'static) -> Result<T, String> {
        self.call(f).await.and_then(|r| r)
    }
}

/// `emit("ai")` wird aufgerufen, wenn sich der KI-Zustand geändert hat.
pub fn spawn(project: Option<PathBuf>, emit: impl Fn(&'static str) + Send + 'static) -> CoreHandle {
    let (tx, rx) = channel::<Job>();
    std::thread::Builder::new()
        .name("kern".into())
        .spawn(move || {
            // auch das erste Öffnen darf den Thread nicht beenden: dann startet kloxy.ai ohne Schema
            let mut ws: Option<Workspace> = project.and_then(|p| catch_unwind(AssertUnwindSafe(|| Workspace::open(&p))).ok());
            let mut seen = 0u64;
            loop {
                let busy = ws.as_ref().and_then(|w| catch_unwind(AssertUnwindSafe(|| w.ai_busy())).ok()).unwrap_or(false);
                match rx.recv_timeout(if busy { Duration::from_millis(40) } else { Duration::from_secs(3600) }) {
                    Ok(job) => {
                        job(&mut ws);
                        // Nachlauf (verknüpfte Texte, Verweise) auch nach Aufträgen, die nicht über das Befehlsregister liefen
                        if let Some(w) = ws.as_mut() {
                            if catch_unwind(AssertUnwindSafe(|| w.follow_pending())).unwrap_or(false) {
                                emit("follow");
                            }
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                if let Some(w) = ws.as_mut() {
                    let rev = catch_unwind(AssertUnwindSafe(|| {
                        if w.ai_busy() {
                            w.poll_ai();
                        }
                        // Aufträge bleiben (K1): was sich geändert hat, kommt in die Ablage
                        if w.ai.rev != seen {
                            for e in w.ai_persist() {
                                eprintln!("{e}");
                            }
                        }
                        w.ai.rev
                    }));
                    if let Ok(rev) = rev {
                        if rev != seen {
                            seen = rev;
                            emit("ai");
                        }
                    } else {
                        // die KI-Abfrage ist abgestürzt: Zustand der Blätter neu zeichnen, weiterlaufen
                        w.recover_after_panic(w.step_mark());
                    }
                }
            }
        })
        .expect("Kern-Thread");
    CoreHandle { tx }
}
