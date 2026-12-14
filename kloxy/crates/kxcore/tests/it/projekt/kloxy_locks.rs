//! Locking, refusing, copying, undoing and redoing work on a kloxy schematic as on its original.

use kxcore::{exec, exec_arg, Workspace};
use kxmodel::{ElementId, Placement, Sheet};

const PAGE: i64 = 102;

/// A converted sample next to its original, both open.
fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    (ewf, k, p)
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
fn locking_refusing_copying_and_undoing_work_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p) = pair("kxs-lock");
    let (dev, wire) = device_with_wire(&ewf.doc.model(PAGE).unwrap());
    let both = dev.members.len() + 1;

    // lock a device and a wire; what is locked is deselected
    let mut said = Vec::new();
    for w in [&mut ewf, &mut k] {
        w.select_ids(PAGE, dev.members.iter().copied().chain([wire]));
        let r = exec(w, "mod.lock");
        assert!(r.ok, "{}", r.message);
        assert!(w.view.selection().is_empty());
        said.push(r.message);
    }
    assert_eq!(said[0], said[1], "the same answer");
    assert_eq!(locked(&k), locked(&ewf));
    assert_eq!(locked(&k).len(), both);

    // a move of the locked device is refused with one message, and nothing changes
    let before = k.doc.model(PAGE).unwrap().order.clone();
    let mut refused = Vec::new();
    for w in [&mut ewf, &mut k] {
        w.select_ids(PAGE, dev.members.iter().copied());
        let r = exec_arg(w, "edit.nudge", Some("dx=1;dy=0"));
        assert!(!r.ok && r.message.contains("ist gesperrt und würde verschoben. Erst entsperren."), "{}", r.message);
        refused.push(r.message);
        w.view.clear_selection();
    }
    assert_eq!(refused[0], refused[1], "the same refusal");
    assert_eq!(k.doc.model(PAGE).unwrap().order, before);
    assert_eq!(k.doc.model(PAGE).unwrap().devices.iter().find(|d| d.id == dev.id).unwrap().at, dev.at);

    // copy and paste: the copy is locked as the original
    for w in [&mut ewf, &mut k] {
        w.select_ids(PAGE, dev.members.iter().copied().chain([wire]));
        assert!(exec(w, "edit.copy").ok);
        let r = exec_arg(w, "edit.paste", Some(&format!("seite={PAGE}")));
        assert!(r.ok, "{}", r.message);
    }
    let named = |w: &Workspace| {
        let m = w.doc.model(PAGE).unwrap();
        w.sel_ids().iter().map(|i| format!("{:?}", m.what(*i))).collect::<Vec<_>>()
    };
    assert_eq!(named(&k), named(&ewf), "the same copy is selected");
    assert_eq!(k.sel_ids().len(), both);
    assert_eq!(locked(&k).len(), locked(&ewf).len());
    assert_eq!(locked(&k).len(), 2 * both);
    assert!(k.sel_ids().iter().all(|i| k.doc.locked_set(PAGE).contains(i)), "the copy carries the lock");

    // undo takes the paste, then the lock; redo brings both back
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
    }
    assert_eq!((locked(&k), locked(&k).len()), (locked(&ewf), both), "the paste is gone, the lock stays");
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.undo").ok);
    }
    assert!(locked(&k).is_empty() && locked(&ewf).is_empty(), "the lock is gone");
    assert!(!k.doc.has_locks(PAGE));
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "edit.redo").ok);
    }
    assert_eq!((locked(&k), locked(&k).len()), (locked(&ewf), both), "the lock is back");

    // unlocking with a clicked object and all at once
    for w in [&mut ewf, &mut k] {
        assert!(exec(w, "mod.unlock.page").ok);
        assert!(!exec(w, "mod.unlock.page").ok, "nothing left to unlock");
    }
    assert!(locked(&k).is_empty() && locked(&ewf).is_empty());
}
