//! Undo, redo and discarding the AI proposal next to the user's work give the same model on an EWF project and on its
//! kloxy copy: both stores keep their steps by id and merge the same way.

use super::parity::{both, compare, spot, step, PAGE};
use kxmodel::edit::{Edit, History, Store, Undo, Wires};
use kxmodel::op;

#[test]
fn undo_and_redo_of_a_step_give_the_same_model_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("undo");
    let before = (Store::sheet(&s, sheet).unwrap(), Store::sheet(&k, sheet).unwrap());
    let o = spot(&s, 0.0, 0.0);
    let dev = s.model(PAGE).unwrap().devices.iter().find(|d| d.placement.is_some()).expect("a device").id;
    let (ms, mk) = (s.mark(), k.mark());
    step(&mut s, &mut k, sheet, &Edit::AddWire { sheet, from: o, to: [o[0] + 40.0, o[1]], stroke: None });
    step(&mut s, &mut k, sheet, &Edit::Move { sheet, ids: vec![dev], by: [100.0, 0.0], wires: Wires::Stay });
    step(&mut s, &mut k, sheet, &Edit::Delete { sheet, ids: vec![dev] });
    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert!(!ds.is_empty() && !dk.is_empty());
    assert_eq!(op::count(&ds.changes()), op::count(&dk.changes()), "the same operations on both");
    let after = (Store::sheet(&s, sheet).unwrap(), Store::sheet(&k, sheet).unwrap());

    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    compare(&s, &k, sheet, "undo");
    // back as it was, except that ids once given stay given
    let back = |a: &kxmodel::Sheet, b: &kxmodel::Sheet| {
        assert!(b.next_id.as_u32() >= a.next_id.as_u32());
        let mut b = b.clone();
        b.next_id = a.next_id;
        super::differences(a, &b).join(
            "
",
        )
    };
    assert_eq!(back(&before.0, &Store::sheet(&s, sheet).unwrap()), "", "EWF back as it was");
    assert_eq!(back(&before.1, &Store::sheet(&k, sheet).unwrap()), "", "kloxy back as it was");

    assert_eq!((ds.apply(&mut s), dk.apply(&mut k)), (0, 0));
    compare(&s, &k, sheet, "redo");
    assert!(super::differences(&after.1, &Store::sheet(&k, sheet).unwrap()).is_empty(), "kloxy as after the step");

    // a new element after redo gets an id no step used
    let new = step(&mut s, &mut k, sheet, &Edit::AddJunction { sheet, at: [o[0] + 80.0, o[1]] });
    assert!(new.iter().all(|id| !after.1.has(*id)));
}

/// The AI draws and deletes, then the user works on the same sheet; discarding the AI's change keeps the user's work on
/// both stores, and bringing it back again too.
#[test]
fn discarding_the_ai_change_keeps_the_users_work_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("proposal");
    let o = spot(&s, 0.0, 40.0);
    let m0 = s.model(PAGE).unwrap();
    let mut devs = m0.devices.iter().filter(|d| d.placement.is_some());
    let (moved, removed) = (devs.next().expect("a device").clone(), devs.next().expect("a second device").clone());

    // the AI
    let (ms, mk) = (s.mark(), k.mark());
    let ai_wire = step(&mut s, &mut k, sheet, &Edit::AddWire { sheet, from: o, to: [o[0] + 40.0, o[1]], stroke: None })[0];
    let ai_text = step(&mut s, &mut k, sheet, &Edit::AddText { sheet, at: [o[0], o[1] + 20.0], text: "von der KI".into(), size: 3.5 })[0];
    step(&mut s, &mut k, sheet, &Edit::Move { sheet, ids: vec![moved.id], by: [100.0, 0.0], wires: Wires::Stay });
    step(&mut s, &mut k, sheet, &Edit::Delete { sheet, ids: vec![removed.id] });
    let (ai_s, ai_k) = (s.since(&ms), k.since(&mk));

    // then the user: a junction of their own, and the AI's text changed
    let user = step(&mut s, &mut k, sheet, &Edit::AddJunction { sheet, at: [o[0] + 80.0, o[1]] })[0];
    step(&mut s, &mut k, sheet, &Edit::SetFreeText { sheet, text: ai_text, to: "vom Nutzer".into() });

    assert_eq!(ai_s.revert(&mut s), ai_k.revert(&mut k), "the same count of pieces both changed");
    compare(&s, &k, sheet, "discarding the AI change");
    let m = Store::sheet(&k, sheet).unwrap();
    assert!(m.has(user), "the user's junction stays");
    assert!(!m.has(ai_wire) && !m.has(ai_text), "what the AI brought goes with it");
    assert_eq!(m.devices.iter().find(|d| d.id == moved.id).map(|d| d.at), Some(moved.at), "moved back");
    assert!(m.devices.iter().any(|d| d.id == removed.id), "deleted device back");

    assert_eq!(ai_s.apply(&mut s), ai_k.apply(&mut k));
    compare(&s, &k, sheet, "bringing the AI change back");
    let m = Store::sheet(&k, sheet).unwrap();
    assert!(m.has(user) && m.has(ai_wire) && !m.has(removed.id));
}

/// What a device is besides its drawing (supplied by others, options, a seat) and the tags marked as fixed are part of
/// a step: undo and redo bring them back and forth.
#[test]
fn undo_and_redo_cover_device_attributes_and_fixed_tags_of_a_kloxy_project() {
    let (_s, mut k, _sheet, _p) = both("attrs");
    k.folder.data.project.path_tags = Some(kxkxp::file::PathTags::default());
    let dev = kxmodel::DeviceId::from_i64(k.folder.data.devices[0].id);
    let was = k.device_attrs(dev);
    assert!(was.is_empty() && k.folder.data.project.path_tags.as_ref().unwrap().fixed.is_empty());

    let mark = k.mark();
    let attrs = kxmodel::DeviceAttrs { foreign: true, options: vec!["stoermeldung".into()], ..Default::default() };
    assert_eq!(k.set_device_attrs(dev, &attrs), Ok(true));
    assert!(k.set_tag_fixed(dev, true));
    let step = k.since(&mark);
    assert!(!step.is_empty(), "the change is a step");

    assert_eq!(step.revert(&mut k), 0);
    assert_eq!(k.device_attrs(dev), was, "attributes back");
    assert!(k.folder.data.project.path_tags.as_ref().unwrap().fixed.is_empty(), "tag free again");
    assert_eq!(step.apply(&mut k), 0);
    assert_eq!(k.device_attrs(dev), attrs, "attributes again");
    assert_eq!(k.folder.data.project.path_tags.as_ref().unwrap().fixed, vec![dev.as_i64()], "tag fixed again");
}
