//! Undo covers project data beside the sheet; held arrow keys are one step within the time window.

use kxcore::exec;
use kxcore::exec_arg;
use kxcore::InputEv;
use kxcore::Workspace;

fn ev(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// A point on a selectable device (closed path with object) of page `page`.
fn device_point(w: &mut Workspace, page: i64) -> [f64; 2] {
    use kxewf::draw::Prim;
    let items = w.doc.page_items(page);
    let ok = w.doc.selectable(page);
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
    assert!(!w.view.selection().is_empty());
    p
}

/// Working copy of Mehrzweckhalle Nord; hold it as `proj`, it is deleted on drop.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("review-fixes2-{tag}"))
}

fn bytes(w: &mut Workspace, page: i64) -> Vec<u8> {
    w.doc.page_bytes(page).0
}

#[test]
fn locks_sheet_kinds_and_plant_names_follow_undo_and_redo() {
    let proj = work_copy("side");
    let orig = proj.path().to_path_buf();
    let mut w = Workspace::open_ewf(&orig); // needs the project file (`kp`) of an EWF project: sheet kinds and plant names
    select_device(&mut w, 102);
    assert!(exec(&mut w, "mod.protect").ok);
    let n = w.doc.locked_set(102).len();
    assert!(n > 0);
    let locks_file = kxsdk::editing::locks::locks_path(&orig);
    assert!(!locks_file.exists(), "the file is written with the schematic");
    w.save().unwrap();
    assert!(locks_file.is_file());
    // moving a page with locks: the locks move along, undo brings them back
    w.page_move(102, 90).unwrap();
    assert_eq!(w.doc.locked_set(90).len(), n);
    assert!(w.doc.locked_set(102).is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(w.doc.locked_set(102).len(), n, "die Sperren stehen wieder am alten Blatt");
    assert!(w.doc.locked_set(90).is_empty());
    w.save().unwrap();
    let on_disk = std::fs::read_to_string(&locks_file).unwrap();
    assert!(on_disk.contains("\"102\"") && !on_disk.contains("\"90\""), "{on_disk}");
    // redo: at the new page again
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(w.doc.locked_set(90).len(), n);
    assert!(w.doc.locked_set(102).is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    // removing a page: the locks are dropped, undo brings them back
    w.page_remove(102).unwrap();
    assert!(w.doc.locked_set(102).is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(w.doc.locked_set(102).len(), n);
    w.save().unwrap();
    assert!(locks_file.is_file(), "die Datei der Sperren ist wieder da");
    // the chosen page kind moves with the page and comes back with undo
    w.sheet_kind_set(102, "prinzip").unwrap();
    assert_eq!(w.doc.kp.as_ref().unwrap().sheet_kinds.get(&102).map(|k| format!("{k:?}")), Some("Principle".into()));
    w.page_move(102, 91).unwrap();
    assert!(!w.doc.kp.as_ref().unwrap().sheet_kinds.contains_key(&102));
    assert!(w.doc.kp.as_ref().unwrap().sheet_kinds.contains_key(&91));
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(w.doc.kp.as_ref().unwrap().sheet_kinds.contains_key(&102), "Blattart wieder am alten Blatt");
    assert!(!w.doc.kp.as_ref().unwrap().sheet_kinds.contains_key(&91));
    // plant name of a new plant: undo takes it away too
    let form = kxcore::pages::forms().first().expect("ein Formular").path.clone();
    let r = w.plant_new(kxplant::structure::PlantNew { anl: "ZZ9".into(), ort: String::new(), name: "Testanlage".into(), first: 700, titles: vec!["Blatt A".into()], form }).unwrap();
    assert!(!r.pages.is_empty());
    assert_eq!(w.doc.kp.as_ref().unwrap().anlagen.get("ZZ9").map(String::as_str), Some("Testanlage"));
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(!w.doc.kp.as_ref().unwrap().anlagen.contains_key("ZZ9"), "die Bezeichnung ist mit der Anlage weg");
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(w.doc.kp.as_ref().unwrap().anlagen.get("ZZ9").map(String::as_str), Some("Testanlage"));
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
    // quickly one after the other: one step
    // after a pause: a new step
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
