//! Undo covers project data beside the sheet; held arrow keys are one step within the time window.

use kxcore::exec;
use kxcore::exec_arg;
use kxcore::InputEv;
use kxcore::Workspace;

fn ev(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// Ein Punkt auf einem wählbaren Gerät (geschlossener Pfad mit Objekt) von Blatt `page`.
fn device_point(w: &mut Workspace, page: i64) -> [f64; 2] {
    use kxewf::draw::Prim;
    let items = w.page_items(page);
    let ok = w.selectable(page);
    for it in items.iter() {
        if let (Some(o), Prim::Path { pts, closed: true, .. }) = (it.obj, &it.prim) {
            if ok(o) && pts.len() >= 4 {
                return pts[0];
            }
        }
    }
    panic!("kein Gerät auf Blatt {page}");
}

fn select_device(w: &mut Workspace, page: i64) -> [f64; 2] {
    let p = device_point(w, page);
    w.input(ev("down", page, p[0], p[1]));
    w.input(ev("up", page, p[0], p[1]));
    assert!(!w.selection.is_empty());
    p
}

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("review-fixes2-{tag}"))
}

fn bytes(w: &mut Workspace, page: i64) -> Vec<u8> {
    w.page_bytes(page).0
}

#[test]
fn locks_sheet_kinds_and_plant_names_follow_undo_and_redo() {
    let proj = work_copy("side");
    let orig = proj.path().to_path_buf();
    let mut w = Workspace::open(&orig);
    select_device(&mut w, 102);
    assert!(exec(&mut w, "mod.protect").ok);
    let n = w.locked_set(102).len();
    assert!(n > 0);
    let locks_file = kxsdk::editing::locks::locks_path(&orig);
    assert!(locks_file.is_file());
    // Blatt mit Sperren verschieben: die Sperren wandern mit, Rückgängig bringt sie zurück
    w.page_move(102, 90).unwrap();
    assert_eq!(w.locked_set(90).len(), n);
    assert!(w.locked_set(102).is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(w.locked_set(102).len(), n, "die Sperren stehen wieder am alten Blatt");
    assert!(w.locked_set(90).is_empty());
    let on_disk = std::fs::read_to_string(&locks_file).unwrap();
    assert!(on_disk.contains("\"102\"") && !on_disk.contains("\"90\""), "{on_disk}");
    // Wiederholen: wieder am neuen Blatt
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(w.locked_set(90).len(), n);
    assert!(w.locked_set(102).is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    // Blatt entfernen: die Sperren fallen weg, Rückgängig bringt sie zurück
    w.page_remove(102).unwrap();
    assert!(w.locked_set(102).is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(w.locked_set(102).len(), n);
    assert!(locks_file.is_file(), "die Datei der Sperren ist wieder da");
    // gewählte Blattart wandert mit dem Blatt und kommt mit Rückgängig zurück
    w.sheet_kind_set(102, "prinzip").unwrap();
    assert_eq!(w.kp.as_ref().unwrap().sheet_kinds.get(&102).map(|k| format!("{k:?}")), Some("Principle".into()));
    w.page_move(102, 91).unwrap();
    assert!(!w.kp.as_ref().unwrap().sheet_kinds.contains_key(&102));
    assert!(w.kp.as_ref().unwrap().sheet_kinds.contains_key(&91));
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(w.kp.as_ref().unwrap().sheet_kinds.contains_key(&102), "Blattart wieder am alten Blatt");
    assert!(!w.kp.as_ref().unwrap().sheet_kinds.contains_key(&91));
    // Anlagenbezeichnung einer neuen Anlage: Rückgängig nimmt sie mit weg
    let form = w.forms().first().expect("ein Formular").path.clone();
    let r = w.plant_new(kxcore::structure::PlantNew { anl: "ZZ9".into(), ort: String::new(), name: "Testanlage".into(), first: 700, titles: vec!["Blatt A".into()], form }).unwrap();
    assert!(!r.pages.is_empty());
    assert_eq!(w.kp.as_ref().unwrap().anlagen.get("ZZ9").map(String::as_str), Some("Testanlage"));
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(!w.kp.as_ref().unwrap().anlagen.contains_key("ZZ9"), "die Bezeichnung ist mit der Anlage weg");
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(w.kp.as_ref().unwrap().anlagen.get("ZZ9").map(String::as_str), Some("Testanlage"));
}

#[test]
fn held_arrow_keys_are_one_undo_step_only_within_the_time_window() {
    let proj = work_copy("nudge");
    let mut w = Workspace::open(proj.path());
    let before = bytes(&mut w, 102);
    select_device(&mut w, 102);
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0")).ok);
    let one = bytes(&mut w, 102);
    w.set_nudge_age(std::time::Duration::ZERO);
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0")).ok);
    let two = bytes(&mut w, 102);
    assert_ne!(one, two);
    // rasch hintereinander: ein Schritt
    // nach einer Pause: ein neuer Schritt
    w.set_nudge_age(std::time::Duration::from_millis(900));
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0")).ok);
    let three = bytes(&mut w, 102);
    assert_ne!(two, three);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 102), two, "nach der Pause ist es ein eigener Schritt");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 102), before, "die beiden raschen Schritte sind einer");
    assert!(!w.flags().can_undo);
}
