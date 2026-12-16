//! Cabinet views on the store: overview, planning a move, messages, and where a dragged device would drop.

use kxdocs::cabinet::{self as cab, CabDevBox, CabGeo, MoveReq};
use kxkxp::store::Project;
use kxmodel::edit::History;
use kxmodel::{CabMove, PlacementId};

/// The sample project opened on its twin.
fn open(tag: &str) -> (kxtest::Projekt, Project) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let s = crate::dokumente::lists::twin_store(p.path());
    (p, s)
}

/// A placement number of the cabinet fixtures below.
fn placement_id(n: i64) -> PlacementId {
    PlacementId::from_i64(n)
}

#[test]
fn the_sample_has_no_view_and_offers_its_places() {
    let (_p, mut s) = open("kxdocs-cab-overview");
    let ov = cab::overview(&mut s, true);
    assert!(ov.is_project);
    assert!(ov.form_ok);
    assert!(ov.views.is_empty());
    assert!(!ov.free_orts.is_empty(), "the sheets name places");
    let mut sorted = ov.free_orts.clone();
    sorted.sort();
    assert_eq!(ov.free_orts, sorted);
    assert!(ov.free_orts.iter().all(|o| !o.starts_with('+')));
    assert_eq!(cab::page_of(&mut s, &format!("+{}", ov.free_orts[0])), None);
    assert!(cab::geometry(&mut s, 1, &|_, _| None).is_empty());
}

#[test]
fn planning_a_move_without_a_view_fails_and_changes_nothing() {
    let (_p, mut s) = open("kxdocs-cab-plan");
    let before = s.mark();
    let plan = cab::plan_move(&mut s, &MoveReq { ort: "+GIBTSNICHT".into(), sym: placement_id(1), mode: "left".into(), rail: 0, index: 0 });
    assert!(!plan.ok);
    assert!(!plan.error.is_empty());
    let bad = cab::plan_move(&mut s, &MoveReq { ort: "X".into(), sym: placement_id(1), mode: "quer".into(), rail: 0, index: 0 });
    assert!(!bad.ok);
    assert!(Project::same_state(&before, &s.mark()), "nothing changed");
    assert_eq!(cab::tag_of(&mut s, "GIBTSNICHT", placement_id(1)), "");
    assert_eq!(cab::update(&mut s, &[]).unwrap(), (0, String::new()));
}

#[test]
fn messages_name_device_and_rail() {
    assert_eq!(cab::moved_message("K1", CabMove::Left), "-K1 nach links gesetzt.");
    assert_eq!(cab::moved_message("K1", CabMove::ToRailAt(1, 0)), "-K1 auf Schiene 2 gesetzt.");
    assert_eq!(cab::clean_ort(" +3E2 "), "3E2");
}

fn dev(sym: u32, master: u32, rail: usize, x0: f64, x1: f64) -> CabDevBox {
    let y = if rail == 0 { 100.0 } else { 300.0 };
    CabDevBox { sym: placement_id(sym as i64), master: placement_id(master as i64), tag: format!("Q{sym}"), rail, rect: [x0, y, x1, y + 50.0] }
}

#[test]
fn a_dragged_device_drops_between_the_others_on_the_nearest_rail() {
    let g = CabGeo {
        ort: "3E2".into(),
        bounds: [0.0, 0.0, 1000.0, 500.0],
        rails: vec![[0.0, 100.0, 1000.0, 150.0], [0.0, 300.0, 1000.0, 350.0]],
        // device 2 has a part device 3 beside it
        devices: vec![dev(1, 1, 0, 10.0, 60.0), dev(2, 2, 0, 100.0, 150.0), dev(3, 2, 0, 150.0, 200.0), dev(4, 4, 1, 10.0, 60.0)],
    };
    let geo = vec![g.clone()];
    let hit = cab::device_at(&geo, [170.0, 120.0]).expect("the part device is hit");
    assert_eq!(hit.master, placement_id(2));
    assert_eq!(hit.tag, "Q2");
    assert_eq!(hit.rect, [100.0, 100.0, 200.0, 150.0]);
    assert!(cab::device_at(&geo, [500.0, 120.0]).is_none());
    // between device 1 and device 2 on the upper rail, device 4 excluded from its own rail
    let t = cab::target_at(&g, placement_id(4), [80.0, 130.0]).unwrap();
    assert_eq!((t.rail, t.index, t.x), (0, 1, 100.0));
    let t = cab::target_at(&g, placement_id(4), [900.0, 130.0]).unwrap();
    assert_eq!((t.rail, t.index, t.x), (0, 2, 200.0));
    // the lower rail without device 4 is empty: the mark is at its start
    let t = cab::target_at(&g, placement_id(4), [500.0, 320.0]).unwrap();
    assert_eq!((t.rail, t.index, t.x), (1, 0, 0.0));
    assert!(cab::target_at(&g, placement_id(4), [500.0, 800.0]).is_none());
}
