//! The lock of the user is an attribute of the element on both stores: set by an operation, taken back with the step,
//! carried by copy and paste, refused for changes with one message, and kept by the files of the kloxy format.

use super::parity::{both, compare, step, PAGE};
use kxmodel::edit::{Edit, History, Store, Undo, Wires};
use kxmodel::{ElementId, Placement, Sheet};

/// A device with a tag and a wire not attached to it.
fn picked(m: &Sheet) -> (Placement, ElementId) {
    let dev = m.devices.iter().find(|d| !d.tag().is_empty() && !d.pins.is_empty()).expect("a device").clone();
    let wire = m.wires.iter().find(|w| !dev.pins.iter().any(|p| kxmodel::same(p.at, w.a) || kxmodel::same(p.at, w.b))).expect("a wire").id;
    (dev, wire)
}

#[test]
fn locking_gives_the_same_model_on_both_stores_and_undo_and_redo_take_it_along() {
    let (mut s, mut k, sheet, _p) = both("lock-undo");
    let (dev, wire) = picked(&s.model(PAGE).unwrap());
    let (ms, mk) = (s.mark(), k.mark());
    // one part of a device locks the whole device
    step(&mut s, &mut k, sheet, &Edit::SetLock { sheet, ids: vec![dev.members[1], wire], on: true });
    let now = Store::sheet(&k, sheet).unwrap();
    assert!(dev.members.iter().all(|i| now.user_locked.contains(i)) && now.user_locked.contains(&wire));
    assert_eq!(now.user_locked.len(), dev.members.len() + 1);
    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert!(!ds.is_empty() && !dk.is_empty(), "a lock is a step");

    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    compare(&s, &k, sheet, "undo");
    assert!(Store::sheet(&k, sheet).unwrap().user_locked.is_empty() && Store::sheet(&s, sheet).unwrap().user_locked.is_empty());
    assert_eq!((ds.apply(&mut s), dk.apply(&mut k)), (0, 0));
    compare(&s, &k, sheet, "redo");
    assert_eq!(Store::sheet(&k, sheet).unwrap().user_locked, now.user_locked);

    // locking what is locked changes nothing; unlocking frees it again
    let (ms, mk) = (s.mark(), k.mark());
    step(&mut s, &mut k, sheet, &Edit::SetLock { sheet, ids: vec![dev.id, wire], on: true });
    assert!(s.since(&ms).is_empty() && k.since(&mk).is_empty(), "no step for what is locked already");
    step(&mut s, &mut k, sheet, &Edit::SetLock { sheet, ids: vec![dev.id, wire], on: false });
    assert!(Store::sheet(&k, sheet).unwrap().user_locked.is_empty());
}

#[test]
fn a_change_to_a_locked_element_is_refused_with_the_same_message_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("lock-refused");
    let (dev, wire) = picked(&s.model(PAGE).unwrap());
    step(&mut s, &mut k, sheet, &Edit::SetLock { sheet, ids: vec![dev.id, wire], on: true });
    for edit in [Edit::Move { sheet, ids: vec![dev.id], by: [20.0, 0.0], wires: Wires::Stay }, Edit::Delete { sheet, ids: vec![wire] }] {
        let (before, was) = (s.before(), Store::sheet(&k, sheet).unwrap());
        step(&mut s, &mut k, sheet, &edit);
        let (was_ewf, now_ewf) = (before.model(&s, PAGE), s.model(PAGE).unwrap());
        let on_ewf = kxsdk::api::rules::check_sheet(PAGE, was_ewf.as_deref(), &now_ewf, &|_| None).unwrap_err();
        let on_kloxy = kxsdk::api::rules::check_sheet(PAGE, Some(&was), &Store::sheet(&k, sheet).unwrap(), &|_| None).unwrap_err();
        assert_eq!((on_ewf.rule, on_ewf.page, &on_ewf.ids), (kxsdk::api::rules::Rule::Locked, PAGE, &on_kloxy.ids), "{edit:?}");
        assert_eq!(on_ewf.text, on_kloxy.text);
        assert!(on_ewf.text.contains("ist gesperrt und würde"), "{}", on_ewf.text);
    }
}

#[test]
fn copy_and_paste_carry_the_lock_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("lock-paste");
    let (dev, wire) = picked(&s.model(PAGE).unwrap());
    let ids: Vec<ElementId> = dev.members.iter().copied().chain([wire]).collect();
    step(&mut s, &mut k, sheet, &Edit::SetLock { sheet, ids: vec![dev.id, wire], on: true });
    let clip = s.copy(PAGE, &ids).expect("an EWF clip");
    let a = s.paste(PAGE, &clip, 20.0, -20.0).expect("pasted on EWF");
    s.retag_pasted(PAGE, &a);
    s.number_pasted_terminals(PAGE, &a);
    let c = k.copy(sheet, &ids).expect("a kloxy clip");
    let b = k.paste(sheet, &c, [20.0, -20.0], true).expect("pasted on kloxy");
    compare(&s, &k, sheet, "pasting");
    assert_eq!(a, b.new);
    for m in [Store::sheet(&s, sheet).unwrap(), Store::sheet(&k, sheet).unwrap()] {
        assert!(a.iter().all(|i| m.user_locked.contains(i)), "the copy is locked as the original");
        assert_eq!(m.user_locked.len(), 2 * (dev.members.len() + 1));
    }
}

#[test]
fn the_lock_is_written_with_the_sheet_and_a_project_of_version_3_opens_unlocked() {
    let (s, mut k, sheet, _p) = both("lock-file");
    let (dev, wire) = picked(&s.model(PAGE).unwrap());
    k.apply(&Edit::SetLock { sheet, ids: vec![dev.id, wire], on: true }).unwrap();
    k.folder.save().unwrap();
    let dir = k.folder.dir().to_path_buf();
    let file = std::fs::read_to_string(dir.join(kxkxp::io::sheet_file(PAGE))).unwrap();
    assert_eq!(file.matches("\"user_lock\":true").count(), 2, "the device and the wire carry it");
    let again = kxadapter::ewf::open_kxs(&dir, None).unwrap();
    assert_eq!(Store::sheet(&again, sheet).unwrap().user_locked, Store::sheet(&k, sheet).unwrap().user_locked);

    // a project saved before the flag existed: version 3, no flag anywhere
    k.apply(&Edit::SetLock { sheet, ids: vec![dev.id, wire], on: false }).unwrap();
    k.folder.save().unwrap();
    let project = dir.join(kxkxp::io::PROJECT);
    let text = std::fs::read_to_string(&project).unwrap();
    assert!(text.contains(&format!("\"version\":{}", kxkxp::file::VERSION)));
    std::fs::write(&project, text.replace(&format!("\"version\":{}", kxkxp::file::VERSION), "\"version\":3")).unwrap();
    let mut old = kxadapter::ewf::open_kxs(&dir, None).unwrap();
    assert_eq!(old.folder.data.project.version, kxkxp::file::VERSION, "brought up to the current version");
    assert!(Store::sheet(&old, sheet).unwrap().user_locked.is_empty(), "nothing is locked");
    old.folder.save().unwrap();
    assert!(std::fs::read_to_string(&project).unwrap().contains(&format!("\"version\":{}", kxkxp::file::VERSION)), "the next save writes the new version");
}
