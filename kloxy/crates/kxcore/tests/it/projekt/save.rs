//! Saving: save keeps the change and leaves the sample untouched; save as writes a copy with the unsaved changes.

use kxcore::{exec, exec_arg, InputEv, Workspace};

const PAGE: i64 = 102;

fn ev(kind: &str, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

fn count(w: &Workspace) -> usize {
    w.doc.model(PAGE).unwrap().order.len()
}

/// Selects the first device of the sheet.
fn select_first_device(w: &mut Workspace) {
    let m = w.doc.model(PAGE).unwrap();
    let d = m.devices.first().expect("a device on sheet 102");
    w.select_ids(PAGE, d.members.iter().copied());
}

#[test]
fn save_roundtrip_keeps_the_change_and_original_is_untouched() {
    let proj = kxtest::Projekt::mehrzweckhalle("save-roundtrip");
    let path = proj.path().to_path_buf();
    let mut w = Workspace::open(&path);
    let n0 = count(&w);
    exec(&mut w, "tool.point");
    w.input(ev("down", 150.0, 100.0));
    let r = exec(&mut w, "file.save");
    assert!(r.ok, "{}", r.message);
    assert!(!w.info().dirty);
    let w2 = Workspace::open(&path);
    assert_eq!(count(&w2), n0 + 1, "the saved change is missing after reopening");
    // the sample project itself was never touched: same sheet size as in a fresh copy
    let fresh_proj = kxtest::Projekt::mehrzweckhalle("save-fresh");
    let fresh = Workspace::open(fresh_proj.path());
    assert_eq!(count(&fresh), n0);
}

#[test]
fn save_as_writes_a_copy_with_the_unsaved_changes_and_leaves_the_original_alone() {
    let proj = kxtest::Projekt::mehrzweckhalle("save-as");
    let orig = proj.path().to_path_buf();
    // save as of an EWF project: the copy is a KXS project of its own
    let mut w = Workspace::open(&orig);
    let page_file = orig.join("0102.ewd");
    let before = std::fs::read(&page_file).unwrap();
    let n0 = count(&w);
    // a change in memory, lock a device (locks move along)
    exec(&mut w, "tool.point");
    w.input(ev("down", 150.0, 100.0));
    assert!(count(&w) > n0);
    exec(&mut w, "tool.select");
    select_first_device(&mut w);
    assert!(exec(&mut w, "mod.protect").ok);
    let locked = w.doc.locked_set(PAGE).len();
    assert!(locked > 0);
    let target = orig.parent().unwrap().join("Kopie_saveas.kxs");
    // without a target and with an existing target: error
    assert!(!exec_arg(&mut w, "file.saveas", None).ok);
    assert!(!exec_arg(&mut w, "file.saveas", Some(kxadapter::ewf::twin_path(&orig).to_str().unwrap())).ok, "an existing target is not overwritten");
    let r = exec_arg(&mut w, "file.saveas", Some(target.to_str().unwrap()));
    assert!(r.ok, "{}", r.message);
    assert_eq!(std::fs::read(&page_file).unwrap(), before, "the original stays unchanged");
    assert_eq!(w.doc.path.as_deref(), Some(target.as_path()));
    assert!(!w.flags().dirty, "nothing is unsaved after save as");
    assert!(!target.join(".backup").exists());
    // the copy holds the change and the locks
    let w2 = Workspace::open(&target);
    assert_eq!(count(&w2), count(&w));
    assert_eq!(w2.doc.locked_set(PAGE).len(), locked);
    // working on and saving goes into the copy
    exec(&mut w, "mod.unlock.page");
    // unlocking, locking and the point are three steps
    for _ in 0..3 {
        assert!(exec(&mut w, "edit.undo").ok);
    }
    assert!(exec(&mut w, "file.save").ok);
    assert_eq!(std::fs::read(&page_file).unwrap(), before);
    assert_eq!(count(&Workspace::open(&target)), n0);
}
