//! PLC data and PLC symbols follow each other: dropping, binding, adopting, renumbering and texts.

use kxewf::session::Session;
use kxmodel::PlacementId;
use kxplant::plc::drawn::drawn;
use kxplant::plc::follow::{adopt, auto_tag, bind_identity, boxes_follow_cards, drop_deleted, renumber, sync};
use kxplc::{Catalog, Placed, PlcProject, Station};
use std::collections::HashMap;

fn open(tag: &str) -> (kxtest::Projekt, Session) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    (p, s)
}

/// Two symbols of the sample that are no PLC symbols.
fn other_symbols(s: &Session) -> (PlacementId, PlacementId) {
    let plc: Vec<_> = drawn(s).iter().map(|d| d.sym).collect();
    let devices = s.devices();
    let mut it = devices.placements().iter().map(|p| p.id).filter(|id| !plc.contains(id));
    (it.next().unwrap(), it.next().unwrap())
}

fn station(sym: Option<PlacementId>, card: Option<PlacementId>) -> PlcProject {
    let st = Station {
        id: 1,
        tag: "-A1".into(),
        family: "saia.pcd3".into(),
        head: "PCD3.M5540".into(),
        sym,
        modules: vec![Placed { slot: 2, typ: "PCD3.W340".into(), sym: card, ..Default::default() }],
        ..Default::default()
    };
    PlcProject { stations: vec![st] }
}

#[test]
fn tags_an_earlier_version_gave_are_recognised() {
    assert!(auto_tag("A1"));
    assert!(auto_tag("A12.3"));
    assert!(!auto_tag("A1.2.3"));
    assert!(!auto_tag("K1"));
    assert!(!auto_tag("A"));
    assert!(!auto_tag("A1."));
}

#[test]
fn renumbering_points_stations_and_cards_to_their_new_symbol() {
    let (_p, s) = open("plc-follow-renumber");
    let (a, b) = other_symbols(&s);
    let mut proj = station(Some(a), Some(b));
    assert!(!renumber(&mut proj, &HashMap::from([(a, a), (b, b)])), "the same numbers change nothing");
    assert!(renumber(&mut proj, &HashMap::from([(a, b)])));
    assert_eq!(proj.stations[0].sym, Some(b));
    assert_eq!(proj.stations[0].modules[0].sym, None, "a symbol that is gone releases the card");
}

#[test]
fn a_card_whose_symbol_is_gone_is_dropped_and_its_plc_with_it() {
    let (_p, s) = open("plc-follow-drop");
    let (a, _) = other_symbols(&s);
    let cat = Catalog::bundled();
    let proj = station(None, Some(a));
    let after = drop_deleted(&s, &proj, cat, &HashMap::new(), false).expect("the card is no PLC symbol");
    assert!(after.stations.is_empty(), "the PLC had only this drawn card: {after:?}");
    let never_drawn = station(None, None);
    assert!(drop_deleted(&s, &never_drawn, cat, &HashMap::new(), false).is_none(), "data that was never drawn stays");
}

#[test]
fn binding_releases_a_symbol_that_is_no_plc_symbol() {
    let (_p, s) = open("plc-follow-bind");
    let (a, _) = other_symbols(&s);
    let cat = Catalog::bundled();
    let (after, _) = bind_identity(&s, &station(Some(a), None), &[], cat, &HashMap::new()).expect("the binding changes");
    assert_eq!(after.stations[0].sym, None);
    assert!(bind_identity(&s, &station(None, None), &[], cat, &HashMap::new()).is_none());
}

#[test]
fn without_plc_data_nothing_follows_and_only_drawn_symbols_are_adopted() {
    let (_p, mut s) = open("plc-follow-sync");
    let cat = Catalog::bundled();
    let empty = PlcProject::default();
    assert!(boxes_follow_cards(&mut s, &empty, cat).is_empty());
    assert_eq!(sync(&mut s, &empty, cat), (0, false));
    let a = adopt(&s, &empty, cat, &HashMap::new());
    assert!(a.took.is_empty(), "without known symbol types nothing is adopted: {:?}", a.took);
    assert_eq!(a.proj, empty);
}
