//! Locking, refusing, copying, undoing and redoing work on a kloxy schematic as on its original.

use kxcore::{exec, exec_arg, Workspace};
use kxmodel::{ElementId, Placement, Sheet};

const PAGE: i64 = 102;

/// A converted sample next to its original, both open.
fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    (super::kxs_of(p.path()), p)
}

/// A device with a tag and a wire at one of its connections.
fn device_with_wire(m: &Sheet) -> (Placement, ElementId) {
    for d in m.devices.iter().filter(|d| !d.tag().is_empty()) {
        if let Some(wire) = m.wires.iter().find(|x| d.pins.iter().any(|p| kxmodel::same(p.at, x.a) || kxmodel::same(p.at, x.b))) {
            return (d.clone(), wire.id);
        }
    }
    panic!("no device with a wire on sheet {PAGE}");
}

fn locked(w: &Workspace) -> Vec<ElementId> {
    let mut v: Vec<ElementId> = w.doc.locked_set(PAGE).iter().copied().collect();
    v.sort();
    v
}

#[test]
fn locking_refusing_copying_and_undoing_work_on_a_kloxy_schematic() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("kxs-lock");
    let (dev, wire) = device_with_wire(&k.doc.model(PAGE).unwrap());
    let both = dev.members.len() + 1;

    // lock a device and a wire; what is locked is deselected
    let w = &mut k;
    w.select_ids(PAGE, dev.members.iter().copied().chain([wire]));
    let r = exec(w, "mod.lock");
    assert!(r.ok, "{}", r.message);
    assert!(w.view.selection().is_empty());
    assert_eq!(locked(&k).len(), both);

    // a move of the locked device is refused with one message, and nothing changes
    let before = k.doc.model(PAGE).unwrap().order.clone();
    let mut refused = Vec::new();
    let w = &mut k;
    w.select_ids(PAGE, dev.members.iter().copied());
    let r = exec_arg(w, "edit.nudge", Some("dx=1;dy=0"));
    assert!(!r.ok && r.message.contains("ist gesperrt und würde verschoben. Erst entsperren."), "{}", r.message);
    refused.push(r.message);
    w.view.clear_selection();
    assert_eq!(k.doc.model(PAGE).unwrap().order, before);
    assert_eq!(k.doc.model(PAGE).unwrap().devices.iter().find(|d| d.id == dev.id).unwrap().at, dev.at);

    // copy and paste: the copy is locked as the original
    let w = &mut k;
    w.select_ids(PAGE, dev.members.iter().copied().chain([wire]));
    assert!(exec(w, "edit.copy").ok);
    let r = exec_arg(w, "edit.paste", Some(&format!("seite={PAGE}")));
    assert!(r.ok, "{}", r.message);
    assert_eq!(k.sel_ids().len(), both);
    assert_eq!(locked(&k).len(), 2 * both);
    assert!(k.sel_ids().iter().all(|i| k.doc.locked_set(PAGE).contains(i)), "the copy carries the lock");

    // undo takes the paste, then the lock; redo brings both back
    let w = &mut k;
    assert!(exec(w, "edit.undo").ok);
    assert_eq!(locked(&k).len(), both, "the paste is gone, the lock stays");
    let w = &mut k;
    assert!(exec(w, "edit.undo").ok);
    assert!(locked(&k).is_empty(), "the lock is gone");
    assert!(!k.doc.has_locks(PAGE));
    let w = &mut k;
    assert!(exec(w, "edit.redo").ok);
    assert_eq!(locked(&k).len(), both, "the lock is back");

    // unlocking with a clicked object and all at once
    let w = &mut k;
    assert!(exec(w, "mod.unlock.page").ok);
    assert!(!exec(w, "mod.unlock.page").ok, "nothing left to unlock");
    assert!(locked(&k).is_empty());
}
