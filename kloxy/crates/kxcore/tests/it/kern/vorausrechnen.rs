//! Vorausrechnen im Arbeiter: Nach einer Änderung rechnet ein anderer Thread die
//! Berichte für den Nachlauf auf einer Lese-Kopie. Der Nachlauf nimmt sie, wenn der Stand noch derselbe ist, und kommt
//! zum selben Ergebnis wie ohne Arbeiter. Am Beispielprojekt: Kennzeichen nach Pfad, -101Q1 wandert in Pfad 2.

use kxcore::{InputEv, Workspace};

const PAGE: i64 = 101;
/// Gerät -101Q1 auf Blatt 101
const SYM: i64 = 6;
const AT: [f64; 2] = [120.0, 1080.0];

/// The sample project as its kloxy twin; hold the working copy as `_p`.
fn open_twin(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("voraus-{tag}"));
    let mut w = Workspace::open(p.path());
    assert!(w.doc.kloxy.is_some(), "{:?}", w.doc.error);
    w.follow_pending();
    (w, p)
}

fn ev(kind: &str, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// Gerät um `dx` ziehen, wie die Oberfläche: Antworten ohne Nachlauf.
fn drag(w: &mut Workspace, from: f64, dx: f64) {
    w.input_answer(ev("down", from, AT[1]));
    w.input_answer(ev("move", from + dx, AT[1]));
    assert!(w.input_answer(ev("up", from + dx, AT[1])).committed.is_some(), "Loslassen ändert das Blatt");
}

/// The three lists as text (to compare).
fn lists(w: &mut Workspace) -> String {
    serde_json::to_string(&(w.doc.nav_rows(), w.doc.problems(), w.doc.io_rows())).unwrap()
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
    let ((mut w, _p1), (mut plain, _p2)) = (open_twin("arbeiter"), open_twin("ohne"));
    drag(&mut w, AT[0], 200.0);
    drag(&mut plain, AT[0], 200.0);

    let other = plain.follow_ahead_job().expect("another document at the same generation");
    assert_eq!(plain.doc.gen, w.doc.gen);
    w.doc.take_ahead(other.run().unwrap());
    assert!(!w.doc.ahead_ready(), "a matching generation does not identify a document");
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
    let (mut w, _p) = open_twin("veraltet");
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
    let ((mut w, _p1), (mut plain, _p2)) = (open_twin("listen"), open_twin("listen-ohne"));
    lists(&mut w);
    drag(&mut w, AT[0], 200.0);
    drag(&mut plain, AT[0], 200.0);
    assert!(w.lists_job().is_none(), "only after the follow-up");
    w.follow_pending();
    plain.follow_pending();

    let other = plain.lists_job().expect("another document at the same generation");
    assert_eq!(plain.doc.gen, w.doc.gen);
    w.doc.take_lists(other.run());
    assert!(!w.doc.lists_ready(), "reject another document's lists");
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
    let (mut w, _p) = open_twin("listen-alt");
    drag(&mut w, AT[0], 200.0);
    w.follow_pending();
    let job = w.lists_job().expect("a job");
    drag(&mut w, AT[0] + 200.0, 200.0);
    w.follow_pending();
    let l = std::thread::spawn(move || job.run()).join().unwrap();
    w.doc.take_lists(l);
    assert!(!w.doc.lists_ready(), "the old lists do not count");
    let job = w.lists_job().expect("the new ones are missing");
    let checks = std::cell::Cell::new(0);
    let stopped = job.run_while(|| {
        checks.set(checks.get() + 1);
        checks.get() == 1
    });
    assert!(stopped.is_none());
    assert_eq!(checks.get(), 2, "stop before computing findings and I/O");
    assert!(!w.doc.lists_ready());
}

#[test]
fn closing_the_document_cancels_its_queued_lists() {
    let (mut w, _p) = open_twin("lists-closed");
    w.settle_follow();
    let job = w.lists_job().expect("queued lists");
    drop(w);
    assert!(job.run_while(|| true).is_none());
}
