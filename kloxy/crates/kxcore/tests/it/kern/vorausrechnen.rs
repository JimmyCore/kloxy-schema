//! Vorausrechnen im Arbeiter: Nach einer Änderung rechnet ein anderer Thread die
//! Berichte für den Nachlauf auf einer Lese-Kopie. Der Nachlauf nimmt sie, wenn der Stand noch derselbe ist, und kommt
//! zum selben Ergebnis wie ohne Arbeiter. Am Beispielprojekt: Kennzeichen nach Pfad, -101Q1 wandert in Pfad 2.

use kxcore::{InputEv, Workspace};
use std::path::Path;

const PAGE: i64 = 101;
/// Gerät -101Q1 auf Blatt 101
const SYM: i64 = 6;
const AT: [f64; 2] = [120.0, 1080.0];

fn open(tag: &str) -> Option<Workspace> {
    open_as(tag, false)
}

/// The same project as its kloxy twin; the sample project must exist.
fn open_twin(tag: &str) -> Workspace {
    open_as(tag, true).expect("the sample project is missing")
}

fn open_as(tag: &str, twin: bool) -> Option<Workspace> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    if !src.exists() {
        return None;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/voraus-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Mehrzweckhalle_Nord.ewf");
    copy_dir(&src, &dst);
    let _ = std::fs::copy(src.with_extension("kx.json"), dst.with_extension("kx.json"));
    let mut w = if twin { Workspace::open(&dst) } else { Workspace::open_ewf(&dst) };
    assert_eq!(w.doc.kloxy.is_some(), twin, "{:?}", w.doc.error);
    w.follow_pending();
    Some(w)
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn ev(kind: &str, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

fn tag(w: &Workspace) -> String {
    let m = w.doc.model(PAGE).unwrap();
    let d = m.devices.iter().find(|d| d.placement == Some(kxmodel::PlacementId::from_i64(SYM))).expect("the device");
    d.tag()
}

/// Gerät um `dx` ziehen, wie die Oberfläche: Antworten ohne Nachlauf.
fn drag(w: &mut Workspace, from: f64, dx: f64) {
    w.input_answer(ev("down", from, AT[1]));
    w.input_answer(ev("move", from + dx, AT[1]));
    assert!(w.input_answer(ev("up", from + dx, AT[1])).committed.is_some(), "Loslassen ändert das Blatt");
}

/// Alle Texte aller Blätter: so sieht man, ob zwei Nachläufe dasselbe geschrieben haben.
fn texts(w: &Workspace) -> Vec<(i64, String)> {
    let mut out = Vec::new();
    for (_, n, m) in w.doc.sheet_models() {
        let device_texts = m.devices.iter().flat_map(|d| d.texts.iter().map(|t| t.text.clone()));
        out.extend(device_texts.chain(m.texts.iter().map(|t| t.text.clone())).chain(m.loose_texts.iter().map(|t| t.text.clone())).map(|t| (n, t)));
    }
    out
}

#[test]
fn the_follow_takes_the_reports_from_the_worker_and_writes_the_same() {
    let (Some(mut w), Some(mut plain)) = (open("arbeiter"), open("ohne")) else { return };
    drag(&mut w, AT[0], 200.0);
    drag(&mut plain, AT[0], 200.0);

    let job = w.follow_ahead_job().expect("ein Auftrag an den Arbeiter");
    assert!(w.follow_ahead_job().is_none(), "für denselben Stand nur einmal");
    assert!(w.doc.ahead_pending());
    let ahead = std::thread::spawn(move || job.run()).join().unwrap().expect("Berichte");
    w.doc.take_ahead(ahead);
    assert!(w.doc.ahead_ready() && !w.doc.ahead_pending());

    assert!(w.follow_pending());
    assert!(plain.follow_pending());
    assert_eq!(w.doc.follow_ahead_hits(), 1, "der Nachlauf hat die Berichte des Arbeiters genommen");
    assert_eq!(plain.doc.follow_ahead_hits(), 0);
    assert_eq!(tag(&w), "-101Q2");
    assert_eq!(texts(&w), texts(&plain), "dasselbe Ergebnis wie ohne Arbeiter");
    assert_eq!(w.doc.take_followed().map(|f| f.message), plain.doc.take_followed().map(|f| f.message));
}

#[test]
fn reports_of_an_old_state_are_not_taken() {
    let Some(mut w) = open("veraltet") else { return };
    drag(&mut w, AT[0], 200.0);
    let job = w.follow_ahead_job().expect("ein Auftrag");
    // noch eine Änderung, bevor der Arbeiter fertig ist
    drag(&mut w, AT[0] + 200.0, 200.0);
    let ahead = std::thread::spawn(move || job.run()).join().unwrap().expect("Berichte");
    w.doc.take_ahead(ahead);
    assert!(!w.doc.ahead_ready(), "der Stand hat sich geändert");
    assert!(w.follow_pending());
    assert_eq!(w.doc.follow_ahead_hits(), 0);
    assert_eq!(tag(&w), "-101Q3", "der Nachlauf rechnet selbst");
}

/// Die drei Listen als Text (zum Vergleichen).
fn lists(w: &mut Workspace) -> String {
    serde_json::to_string(&(w.doc.nav_rows(), w.doc.problems(), w.doc.io_rows())).unwrap()
}

#[test]
fn the_lists_come_from_the_worker_after_the_follow() {
    let (Some(mut w), Some(mut plain)) = (open("listen"), open("listen-ohne")) else { return };
    // die Listen des alten Stands liegen schon da, wie in der Oberfläche
    lists(&mut w);
    drag(&mut w, AT[0], 200.0);
    drag(&mut plain, AT[0], 200.0);
    assert!(w.lists_job().is_none(), "erst nach dem Nachlauf");
    w.follow_pending();
    plain.follow_pending();

    let job = w.lists_job().expect("ein Auftrag für die Listen");
    assert!(w.lists_job().is_none(), "für denselben Stand nur einmal");
    let l = std::thread::spawn(move || job.run()).join().unwrap();
    assert!(!w.doc.lists_ready());
    w.doc.take_lists(l);
    assert!(w.doc.lists_ready(), "die Listen dieses Stands sind da");
    assert_eq!(lists(&mut w), lists(&mut plain), "dieselben Listen wie im Kern-Thread gerechnet");
}

#[test]
fn lists_of_an_old_state_are_not_taken() {
    let Some(mut w) = open("listen-alt") else { return };
    drag(&mut w, AT[0], 200.0);
    w.follow_pending();
    let job = w.lists_job().expect("ein Auftrag");
    drag(&mut w, AT[0] + 200.0, 200.0);
    w.follow_pending();
    let l = std::thread::spawn(move || job.run()).join().unwrap();
    w.doc.take_lists(l);
    assert!(!w.doc.lists_ready(), "die alten Listen gelten nicht");
    assert!(w.lists_job().is_some(), "die neuen fehlen noch");
}

/// Every text of every sheet of a kloxy project: so two runs of the follow-up can be told apart.
fn model_texts(w: &Workspace) -> Vec<(i64, String)> {
    let mut out = Vec::new();
    for (_, n, m) in w.doc.sheet_models() {
        out.extend(m.texts.iter().map(|t| (n, t.text.clone())));
        out.extend(m.devices.iter().flat_map(|d| d.texts.iter().map(move |t| (n, t.text.clone()))));
        out.extend(m.loose_texts.iter().map(|t| (n, t.text.clone())));
    }
    out
}

fn twin_tag(w: &Workspace) -> String {
    w.doc.tag_of(kxmodel::PlacementId::from_i64(SYM), PAGE)
}

#[test]
fn the_follow_takes_the_reports_from_the_worker_on_a_kloxy_project_too() {
    let (mut w, mut plain) = (open_twin("t-arbeiter"), open_twin("t-ohne"));
    drag(&mut w, AT[0], 200.0);
    drag(&mut plain, AT[0], 200.0);

    let job = w.follow_ahead_job().expect("a job for the worker");
    assert!(w.follow_ahead_job().is_none(), "only once for the same state");
    assert!(w.doc.ahead_pending());
    let ahead = std::thread::spawn(move || job.run()).join().unwrap().expect("reports");
    w.doc.take_ahead(ahead);
    assert!(w.doc.ahead_ready() && !w.doc.ahead_pending());

    assert!(w.follow_pending());
    assert!(plain.follow_pending());
    assert_eq!(w.doc.follow_ahead_hits(), 1, "the follow-up took the reports of the worker");
    assert_eq!(plain.doc.follow_ahead_hits(), 0);
    assert_eq!(twin_tag(&w), twin_tag(&plain));
    assert_eq!(model_texts(&w), model_texts(&plain), "the same result as without the worker");
    assert_eq!(w.doc.take_followed().map(|f| f.message), plain.doc.take_followed().map(|f| f.message));
}

#[test]
fn reports_of_an_old_state_are_not_taken_on_a_kloxy_project() {
    let mut w = open_twin("t-veraltet");
    drag(&mut w, AT[0], 200.0);
    let job = w.follow_ahead_job().expect("a job");
    drag(&mut w, AT[0] + 200.0, 200.0);
    let ahead = std::thread::spawn(move || job.run()).join().unwrap().expect("reports");
    w.doc.take_ahead(ahead);
    assert!(!w.doc.ahead_ready(), "the state changed");
    assert!(w.follow_pending());
    assert_eq!(w.doc.follow_ahead_hits(), 0);
}

#[test]
fn the_lists_come_from_the_worker_on_a_kloxy_project_and_are_the_ones_the_core_computes() {
    let (mut w, mut plain) = (open_twin("t-listen"), open_twin("t-listen-ohne"));
    lists(&mut w);
    drag(&mut w, AT[0], 200.0);
    drag(&mut plain, AT[0], 200.0);
    assert!(w.lists_job().is_none(), "only after the follow-up");
    w.follow_pending();
    plain.follow_pending();

    let job = w.lists_job().expect("a job for the lists");
    assert!(w.lists_job().is_none(), "only once for the same state");
    let l = std::thread::spawn(move || job.run()).join().unwrap();
    assert!(!w.doc.lists_ready());
    w.doc.take_lists(l);
    assert!(w.doc.lists_ready(), "the lists of this state are there");
    assert_eq!(lists(&mut w), lists(&mut plain), "the same lists as computed in the core thread");
}

#[test]
fn lists_of_an_old_state_are_not_taken_on_a_kloxy_project() {
    let mut w = open_twin("t-listen-alt");
    drag(&mut w, AT[0], 200.0);
    w.follow_pending();
    let job = w.lists_job().expect("a job");
    drag(&mut w, AT[0] + 200.0, 200.0);
    w.follow_pending();
    let l = std::thread::spawn(move || job.run()).join().unwrap();
    w.doc.take_lists(l);
    assert!(!w.doc.lists_ready(), "the old lists do not count");
    assert!(w.lists_job().is_some(), "the new ones are missing");
}
