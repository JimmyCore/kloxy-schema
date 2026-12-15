//! Locked objects: they cannot be selected or moved, the file remembers them.

use super::hilfe::*;

#[test]
fn locked_objects_cannot_be_selected_or_moved_and_are_remembered_in_the_file() {
    let (mut w, proj) = open("locks");
    let path = proj.path().to_path_buf();
    // a point on a stroke of a device, away from every wire
    let p = devices(&mut w, 1)[0].1;
    w.input(ev("down", p[0], p[1]));
    w.input(ev("up", p[0], p[1]));
    assert!(!w.view.selection().is_empty());
    let sel = w.sel_ids();
    let r = exec(&mut w, "mod.protect");
    assert!(r.ok, "{}", r.message);
    assert!(w.view.selection().is_empty(), "what is locked is deselected");
    assert!(w.doc.locked_set(PAGE).len() >= sel.len());
    // a click no longer selects, but remembers the object
    let out = w.input(ev("down", p[0], p[1]));
    w.input(ev("up", p[0], p[1]));
    assert!(w.view.selection().is_empty() && out.selection.is_empty());
    assert!(out.message.contains("Gesperrt"), "{}", out.message);
    // a selection frame over the whole sheet does not take it
    exec(&mut w, "edit.selectall");
    assert!(sel.iter().all(|i| !w.sel_ids().contains(i)), "select all leaves out what is locked");
    w.view.clear_selection();
    // locks are stored in the file with the schematic and hold after reopening
    w.save().unwrap();
    let w2 = Workspace::open_ewf(&path); // needs the EWF session: the locks file is read next to the EWF folder
    assert_eq!(w2.doc.locked_set(PAGE).len(), w.doc.locked_set(PAGE).len());
    // unlock without a selection: the object clicked last
    w.input(ev("down", p[0], p[1]));
    w.input(ev("up", p[0], p[1]));
    let r = exec(&mut w, "mod.protect");
    assert!(r.ok, "{}", r.message);
    assert!(w.doc.locked_set(PAGE).is_empty());
    assert!(!w.doc.has_locks(PAGE));
    w.save().unwrap();
    assert!(Workspace::open_ewf(&path).doc.locked_set(PAGE).is_empty(), "the file is empty again");
    w.input(ev("down", p[0], p[1]));
    w.input(ev("up", p[0], p[1]));
    assert!(!w.view.selection().is_empty(), "selectable again");
    // all locks of the sheet
    exec(&mut w, "mod.lock");
    assert!(exec(&mut w, "mod.unlock.page").ok);
    assert!(!w.doc.has_locks(PAGE));
    assert!(!exec(&mut w, "mod.unlock.page").ok);
}
