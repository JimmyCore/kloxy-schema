//! The three-way comparison: generator only, planner only, both, deleted by hand.

use super::*;
use std::collections::BTreeMap;

fn agg(n: u32) -> ObjectId {
    ObjectId::Aggregate(kxproject::Id::from_u32(n))
}

fn rec(n: u32, part: &str, script: &str, drawn: &str) -> Recorded {
    Recorded { aggregate: agg(n), typical: "pump".into(), part: part.into(), script: script.into(), drawn: drawn.into() }
}

fn want(n: u32, part: &str, script: &str) -> Wanted {
    Wanted { aggregate: agg(n), typical: "pump".into(), part: part.into(), script: script.into() }
}

fn run(recorded: &[Recorded], wanted: &[Wanted], now: &[(u32, &str, Now)]) -> Vec<(u32, String, Do)> {
    let table: BTreeMap<(ObjectId, String), Now> = now.iter().map(|(n, p, v)| ((agg(*n), p.to_string()), v.clone())).collect();
    let lookup = |r: &Recorded| table.get(&(r.aggregate, r.part.clone())).cloned().unwrap_or(Now::Gone);
    decide(recorded, wanted, &lookup)
        .into_iter()
        .map(|a| {
            let ObjectId::Aggregate(id) = a.aggregate else { panic!() };
            (id.as_u32(), a.part, a.what)
        })
        .collect()
}

fn there(look: &str) -> Now {
    Now::There(look.into())
}

#[test]
fn every_combination_of_generator_and_planner_changes_has_its_own_outcome() {
    let recorded = [rec(1, "kit", "v1", "d1"), rec(2, "kit", "v1", "d2"), rec(3, "kit", "v1", "d3"), rec(4, "kit", "v1", "d4"), rec(5, "kit", "v1", "d5")];
    let wanted = [want(1, "kit", "v1"), want(2, "kit", "v2"), want(3, "kit", "v1"), want(4, "kit", "v2"), want(5, "kit", "v1"), want(6, "kit", "v1")];
    let now = [(1, "kit", there("d1")), (2, "kit", there("d2")), (3, "kit", there("moved")), (4, "kit", there("moved")), (5, "kit", Now::Gone)];
    let got = run(&recorded, &wanted, &now);
    let outcome = |n: u32| got.iter().find(|g| g.0 == n).unwrap().2;
    assert_eq!(outcome(1), Do::Keep, "nobody changed anything");
    assert_eq!(outcome(2), Do::Redraw, "only the generator changed it");
    assert_eq!(outcome(3), Do::KeepHandChange, "only the planner moved it");
    assert_eq!(outcome(4), Do::Conflict, "both changed it");
    assert_eq!(outcome(5), Do::StaysDeleted, "deleted by hand stays deleted");
    assert_eq!(outcome(6), Do::Draw, "a new aggregate is drawn");
}

#[test]
fn a_part_the_model_no_longer_asks_for_goes_unless_the_planner_changed_it() {
    let recorded = [rec(1, "kit", "v1", "d1"), rec(2, "kit", "v1", "d2"), rec(3, "kit", "v1", "d3")];
    let got = run(&recorded, &[], &[(1, "kit", there("d1")), (2, "kit", there("moved")), (3, "kit", Now::Gone)]);
    assert_eq!(got, [(1, "kit".to_string(), Do::Remove), (2, "kit".to_string(), Do::KeepAskedAway)], "what is gone and not asked for needs nothing");
}

#[test]
fn the_order_follows_the_wanted_parts_and_then_the_removed_ones() {
    let recorded = [rec(9, "kit", "v1", "d9"), rec(1, "kit", "v1", "d1")];
    let wanted = [want(1, "kit", "v1"), want(2, "kit", "v1")];
    let got = run(&recorded, &wanted, &[(1, "kit", there("d1")), (9, "kit", there("d9"))]);
    assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), [1, 2, 9]);
}

#[test]
fn parts_of_one_aggregate_are_decided_apart() {
    let recorded = [rec(1, "kit", "v1", "d1"), rec(1, "field", "v1", "f1")];
    let wanted = [want(1, "kit", "v1"), want(1, "field", "v2")];
    let got = run(&recorded, &wanted, &[(1, "kit", there("d1")), (1, "field", there("f1"))]);
    assert_eq!(got.iter().map(|g| (g.1.as_str(), g.2)).collect::<Vec<_>>(), [("kit", Do::Keep), ("field", Do::Redraw)]);
}

#[test]
fn replacing_a_typical_does_not_duplicate_a_hand_edited_or_deleted_role() {
    let old = rec(1, "field", "a", "first");
    let mut replacement = want(1, "field", "b");
    replacement.typical = "alternative".into();
    let plan = |state| run(std::slice::from_ref(&old), std::slice::from_ref(&replacement), &[(1, "field", state)]);
    assert_eq!(plan(Now::Gone)[0].2, Do::StaysDeleted);
    assert_eq!(plan(there("moved"))[0].2, Do::Conflict);
    assert_eq!(plan(there("first")).iter().map(|a| a.2).collect::<Vec<_>>(), vec![Do::Draw, Do::Remove]);
}
