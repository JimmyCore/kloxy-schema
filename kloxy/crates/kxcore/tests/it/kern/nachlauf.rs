//! Nachlauf nach dem Loslassen: die Antwort auf das Loslassen kommt ohne Nachlauf,
//! der Kern holt ihn nach. Steht er noch aus, läuft er vor dem nächsten Klick oder Befehl, nicht vor Bewegungen, und
//! bleibt im Rückgängig-Schritt seiner Änderung. Am Beispielprojekt: Kennzeichen nach Pfad, -101Q1 wandert in Pfad 2.

use kxcore::{exec, InputEv, Workspace};
use std::path::Path;

const PAGE: i64 = 101;
/// Gerät -101Q1 auf Blatt 101 (Verweis und Lage)
const SYM: i64 = 6;
const AT: [f64; 2] = [120.0, 1080.0];

fn open(tag: &str) -> Option<Workspace> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    if !src.exists() {
        return None;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/nachlauf-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Mehrzweckhalle_Nord.ewf");
    copy_dir(&src, &dst);
    let _ = std::fs::copy(src.with_extension("kx.json"), dst.with_extension("kx.json"));
    let mut w = Workspace::open_ewf(&dst); // needs the EWF session: the deferred follow is EWF-only, kloxy tags in the same step
                                           // Grundlage legen, wie der Kern-Thread nach dem Öffnen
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

/// Gerät um 200 nach rechts ziehen (Pfad 1 → 2), wie die Oberfläche: Antworten ohne Nachlauf.
fn drag(w: &mut Workspace) -> Option<u64> {
    w.input_answer(ev("down", AT[0], AT[1]));
    w.input_answer(ev("move", AT[0] + 200.0, AT[1]));
    w.input_answer(ev("up", AT[0] + 200.0, AT[1])).committed
}

#[test]
fn release_answers_first_and_the_follow_comes_after() {
    let Some(mut w) = open("antwort") else { return };
    assert_eq!(tag(&w), "-101Q1");
    assert!(!w.follow_due(), "nach dem ersten Lauf steht nichts aus");
    assert!(drag(&mut w).is_some(), "Loslassen ändert das Blatt");
    assert_eq!(tag(&w), "-101Q1", "die Antwort auf das Loslassen wartet nicht auf den Nachlauf");
    assert!(w.follow_due());
    // Bewegungen holen ihn nicht nach
    w.input_answer(ev("move", 800.0, 300.0));
    assert!(w.follow_due());
    // der Kern-Thread, wenn er frei ist
    assert!(w.follow_pending());
    assert_eq!(tag(&w), "-101Q2");
    assert!(!w.follow_due());
    assert_eq!(w.doc.followed_gen(), Some(w.doc.gen));
    let f = w.doc.take_followed().expect("Ergebnis für die Oberfläche");
    assert!(f.changed.contains(&PAGE) && f.message.contains("101Q2"), "{:?}", (f.changed, f.message));
    assert_eq!(w.doc.followed_gen(), None);
}

#[test]
fn a_click_runs_the_pending_follow_first() {
    let Some(mut w) = open("klick") else { return };
    drag(&mut w);
    assert_eq!(tag(&w), "-101Q1");
    w.input_answer(ev("down", 800.0, 300.0));
    assert_eq!(tag(&w), "-101Q2", "wer klickt, rechnet mit dem nachgeführten Stand");
    assert!(w.doc.followed_gen().is_some(), "der Kern meldet das Ergebnis");
    w.input_answer(ev("up", 800.0, 300.0));
}

#[test]
fn a_pending_follow_stays_in_the_step_of_its_change() {
    let Some(mut w) = open("schritt") else { return };
    drag(&mut w);
    assert_eq!(tag(&w), "-101Q1");
    // Rückgängig gleich nach dem Loslassen: der Nachlauf läuft vorher und gehört zum Schritt des Ziehens
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(tag(&w), "-101Q1");
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(tag(&w), "-101Q2", "Wiederholen bringt das Kennzeichen mit, das der Nachlauf gesetzt hat");
}
