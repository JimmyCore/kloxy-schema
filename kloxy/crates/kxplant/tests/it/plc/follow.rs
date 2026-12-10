//! The extras kept beside the drawing follow the symbols when they are renumbered on save.

use kxewf::session::Session;
use kxmodel::PlacementId;
use kxplant::plc::follow::renumber;
use kxplc::{Placed, PlcProject, Station};
use std::collections::HashMap;

fn open(tag: &str) -> (kxtest::Projekt, Session) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    (p, s)
}

/// Two symbols of the sample.
fn other_symbols(s: &Session) -> (PlacementId, PlacementId) {
    let devices = s.devices();
    let mut it = devices.placements().iter().map(|p| p.id);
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
fn renumbering_points_stations_and_cards_to_their_new_symbol() {
    let (_p, s) = open("plc-follow-renumber");
    let (a, b) = other_symbols(&s);
    let mut proj = station(Some(a), Some(b));
    assert!(!renumber(&mut proj, &HashMap::from([(a, a), (b, b)])), "the same numbers change nothing");
    assert!(renumber(&mut proj, &HashMap::from([(a, b)])));
    assert_eq!(proj.stations[0].sym, Some(b));
    assert_eq!(proj.stations[0].modules[0].sym, None, "a symbol that is gone releases the card");
}
