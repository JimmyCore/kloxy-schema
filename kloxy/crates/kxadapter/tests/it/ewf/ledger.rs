//! The record of an AI proposal (`kxmodel::ledger::Ledger`) counts, names, discards and takes back the same on an EWF
//! project and on its kloxy copy.

use super::parity::{both, compare, spot, step, PAGE};
use kxmodel::edit::{Edit, History, Store, Undo, Wires};
use kxmodel::ledger::Ledger;
use kxmodel::op;

#[test]
fn the_record_counts_names_and_discards_only_the_ai_work_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("ledger");
    let o = spot(&s, 0.0, 40.0);
    let m0 = s.model(PAGE).unwrap();
    let mut devs = m0.devices.iter().filter(|d| d.placement.is_some());
    let (moved, removed) = (devs.next().expect("a device").clone(), devs.next().expect("a second device").clone());
    let (mut ls, mut lk) = (Ledger::new(&s), Ledger::new(&k));
    assert!(!ls.user_worked(&s) && !lk.user_worked(&k));
    assert_eq!((ls.base_pages(), ls.had_page(PAGE), ls.had_page(9999)), (lk.base_pages(), true, false));

    // two AI tools, one change each
    let (ms, mk) = (s.mark(), k.mark());
    let wire = step(&mut s, &mut k, sheet, &Edit::AddWire { sheet, from: o, to: [o[0] + 40.0, o[1]], stroke: None })[0];
    step(&mut s, &mut k, sheet, &Edit::Move { sheet, ids: vec![moved.id], by: [100.0, 0.0], wires: Wires::Stay });
    ls.record(&ms, &s);
    lk.record(&mk, &k);
    let (ms, mk) = (s.mark(), k.mark());
    step(&mut s, &mut k, sheet, &Edit::Delete { sheet, ids: vec![removed.id] });
    ls.record(&ms, &s);
    lk.record(&mk, &k);
    assert_eq!((ls.steps().len(), lk.steps().len()), (2, 2), "one change per tool");

    // the user works on the same sheet: a junction and a text of their own
    let user = step(&mut s, &mut k, sheet, &Edit::AddJunction { sheet, at: [o[0] + 80.0, o[1]] })[0];
    assert!(ls.user_worked(&s) && lk.user_worked(&k), "the user worked next to the AI");

    // only the AI's changes count; the user's junction is not green
    let (cs, ck) = (ls.count(&s), lk.count(&k));
    assert_eq!(cs, ck, "the same count on both");
    assert_eq!((cs.added, cs.removed), (1, 1), "a wire is new, a device is gone; the move is a change: {cs:?}");
    assert_eq!(ls.changes(&s), lk.changes(&k), "the same operations");
    let (green_s, green_k) = (ls.new_ids(&s, PAGE), lk.new_ids(&k, PAGE));
    assert_eq!(green_s, green_k);
    assert_eq!(green_k, vec![wire], "only the AI's wire is new");
    assert!(!green_k.contains(&user));
    assert_eq!(ls.new_from(&s, PAGE), lk.new_from(&k, PAGE));
    assert!(ls.touched()[&PAGE].contains(&wire) && lk.touched()[&PAGE].contains(&wire));

    // a look at the state without the AI, then exactly the state as it was
    let (before_s, before_k) = (Store::sheet(&s, sheet).unwrap(), Store::sheet(&k, sheet).unwrap());
    let (back_s, back_k) = (ls.take_back(&mut s), lk.take_back(&mut k));
    compare(&s, &k, sheet, "the state without the AI");
    assert!(!Store::sheet(&k, sheet).unwrap().has(wire) && Store::sheet(&k, sheet).unwrap().has(user));
    s.rewind(back_s);
    k.rewind(back_k);
    compare(&s, &k, sheet, "the state as it was");
    assert_eq!(Store::sheet(&s, sheet).unwrap(), before_s);
    assert_eq!(Store::sheet(&k, sheet).unwrap(), before_k);

    // discarding leaves the user's junction
    assert_eq!(ls.discard(&mut s), lk.discard(&mut k));
    compare(&s, &k, sheet, "discarding");
    let m = Store::sheet(&k, sheet).unwrap();
    assert!(m.has(user) && !m.has(wire));
    assert!(m.devices.iter().any(|d| d.id == removed.id), "the deleted device is back");
    assert_eq!(m.devices.iter().find(|d| d.id == moved.id).map(|d| d.at), Some(moved.at));
}

#[test]
fn a_fresh_record_goes_back_to_the_start_and_the_marks_tell_the_changed_sheets_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("ledger-fresh");
    let o = spot(&s, 0.0, 40.0);
    let (ms, mk) = (s.mark(), k.mark());
    assert!(<kxewf::session::Session as History>::same_state(&ms, &s.mark()) && <kxkxp::store::Project as History>::same_state(&mk, &k.mark()));
    assert_eq!((s.changed_pages(&ms), k.changed_pages(&mk)), (vec![], vec![]));
    assert_eq!(<kxewf::session::Session as History>::sheets_at(&ms).len(), <kxkxp::store::Project as History>::sheets_at(&mk).len());

    let (ls, lk) = (Ledger::new(&s), Ledger::new(&k));
    let base_s = Store::sheet(&s, sheet).unwrap();
    step(&mut s, &mut k, sheet, &Edit::AddText { sheet, at: o, text: "KI".into(), size: 3.5 });
    assert_eq!((s.changed_pages(&ms), k.changed_pages(&mk)), (vec![PAGE], vec![PAGE]));
    assert!(!<kxewf::session::Session as History>::same_state(&ms, &s.mark()) && !<kxkxp::store::Project as History>::same_state(&mk, &k.mark()));
    // the sheet as it was, and what changed since, from either store
    let (was_s, was_k) = (s.model_at(&ms, PAGE).unwrap(), k.model_at(&mk, PAGE).unwrap());
    assert_eq!(was_s.texts.len() + 1, Store::sheet(&s, sheet).unwrap().texts.len());
    assert_eq!(was_s.texts, was_k.texts);
    assert_eq!(op::count(&s.changes_since(&ms)), op::count(&k.changes_since(&mk)));

    ls.rollback(&mut s);
    lk.rollback(&mut k);
    // as it was, except that ids once given stay given
    let (was_s, was_k) = (Store::sheet(&s, sheet).unwrap(), Store::sheet(&k, sheet).unwrap());
    assert_eq!(kxmodel::Sheet { next_id: was_k.next_id, ..(*was_s).clone() }, *was_k);
    assert_eq!(was_s.texts, base_s.texts);
    assert!(s.changed_pages(&ms).is_empty() && k.changed_pages(&mk).is_empty());
}

/// Two steps of the kloxy project undo and redo as one.
#[test]
fn a_chain_of_kloxy_steps_goes_back_and_forth_as_one() {
    let (mut s, mut k, sheet, _p) = both("ledger-chain");
    let o = spot(&s, 0.0, 40.0);
    let before = Store::sheet(&k, sheet).unwrap();
    let m1 = k.mark();
    step(&mut s, &mut k, sheet, &Edit::AddText { sheet, at: o, text: "eins".into(), size: 3.5 });
    let first = k.since(&m1);
    let m2 = k.mark();
    step(&mut s, &mut k, sheet, &Edit::AddJunction { sheet, at: [o[0] + 40.0, o[1]] });
    let second = k.since(&m2);
    let chain = kxkxp::history::Chain(vec![first, second]);
    let after = Store::sheet(&k, sheet).unwrap();
    assert!(!chain.is_empty());
    assert_eq!(op::count(&chain.changes()).added, 2);
    assert_eq!(chain.touched().len(), 2);

    chain.revert(&mut k);
    let gone = Store::sheet(&k, sheet).unwrap();
    assert_eq!((gone.texts.len(), gone.junctions.len()), (before.texts.len(), before.junctions.len()), "both parts are back");
    chain.apply(&mut k);
    let again = Store::sheet(&k, sheet).unwrap();
    assert_eq!((again.texts.len(), again.junctions.len()), (after.texts.len(), after.junctions.len()));
    assert!(kxkxp::history::Chain::default().is_empty());
}
