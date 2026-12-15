//! Nachlauf nach dem Loslassen: die Antwort auf das Loslassen kommt ohne Nachlauf,
//! der Kern holt ihn nach. Steht er noch aus, läuft er vor dem nächsten Klick oder Befehl, nicht vor Bewegungen, und
//! bleibt im Rückgängig-Schritt seiner Änderung. Am Beispielprojekt: Kennzeichen nach Pfad, -101Q1 wandert in Pfad 2.

use kxcore::{exec, InputEv, Workspace};

const PAGE: i64 = 101;
/// Device -101Q1 on sheet 101: its placement and its place on the sheet
const SYM: i64 = 6;
const AT: [f64; 2] = [120.0, 1080.0];

/// The sample project as a working copy, opened on its twin; the follow-up base is laid as the core thread does after
/// opening.
fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("nachlauf-{tag}"));
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.follow_pending();
    (w, p)
}

fn ev(kind: &str, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

fn tag(w: &Workspace) -> String {
    let m = w.doc.model(PAGE).unwrap();
    let d = m.devices.iter().find(|d| d.placement == Some(kxmodel::PlacementId::from_i64(SYM))).expect("the device");
    d.tag()
}

/// Gerät um 200 nach rechts ziehen (Pfad 1 → 2), wie die Oberfläche: Antworten ohne Nachlauf.
fn drag(w: &mut Workspace) -> Option<u64> {
    w.input_answer(ev("down", AT[0], AT[1]));
    w.input_answer(ev("move", AT[0] + 200.0, AT[1]));
    w.input_answer(ev("up", AT[0] + 200.0, AT[1])).committed
}

#[test]
fn release_answers_first_and_the_follow_comes_after() {
    let (mut w, _p) = open("antwort");
    assert_eq!(tag(&w), "-101Q1");
    assert!(!w.follow_due(), "nach dem ersten Lauf steht nichts aus");
    assert!(drag(&mut w).is_some(), "Loslassen ändert das Blatt");
    // the new tag belongs to the step of the move itself; the texts and references that show it follow later
    assert_eq!(tag(&w), "-101Q2");
    assert!(w.follow_due(), "the answer to the release does not wait for the follow-up");
    // Bewegungen holen ihn nicht nach
    w.input_answer(ev("move", 800.0, 300.0));
    assert!(w.follow_due());
    // der Kern-Thread, wenn er frei ist
    assert!(w.follow_pending());
    assert!(!w.follow_due());
    assert_eq!(w.doc.followed_gen(), Some(w.doc.gen));
    let f = w.doc.take_followed().expect("Ergebnis für die Oberfläche");
    assert!(f.changed.contains(&PAGE) && f.message.contains("101Q2"), "{:?}", (f.changed, f.message));
    assert_eq!(w.doc.followed_gen(), None);
}

#[test]
fn a_click_runs_the_pending_follow_first() {
    let (mut w, _p) = open("klick");
    drag(&mut w);
    assert!(w.follow_due());
    w.input_answer(ev("down", 800.0, 300.0));
    assert!(!w.follow_due(), "wer klickt, rechnet mit dem nachgeführten Stand");
    assert!(w.doc.followed_gen().is_some(), "der Kern meldet das Ergebnis");
    w.input_answer(ev("up", 800.0, 300.0));
}

#[test]
fn a_pending_follow_stays_in_the_step_of_its_change() {
    let (mut w, _p) = open("schritt");
    drag(&mut w);
    assert_eq!(tag(&w), "-101Q2");
    // Rückgängig gleich nach dem Loslassen: der Nachlauf läuft vorher und gehört zum Schritt des Ziehens
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(tag(&w), "-101Q1");
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(tag(&w), "-101Q2", "Wiederholen bringt das Kennzeichen mit, das der Nachlauf gesetzt hat");
}
