//! The extras kept beside the drawing follow the symbols when they are renumbered on save.

use kxcore::Workspace;
use kxmodel::{CardRec, PlacementId, PlcRecord, StationRec, UseRec};
use kxplant::plc::follow::renumber;
use std::collections::HashMap;

/// The sample project opened on its twin.
fn open(tag: &str) -> (kxtest::Projekt, Workspace) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let w = Workspace::open(p.path());
    assert!(w.doc.kloxy.is_some(), "the sample opens: {:?}", w.info().error);
    (p, w)
}

/// Two symbols of the sample.
fn other_symbols(w: &Workspace) -> (PlacementId, PlacementId) {
    let devices = w.doc.devices();
    let mut it = devices.placements().iter().map(|p| p.id);
    (it.next().unwrap(), it.next().unwrap())
}

fn record(cpu: Option<PlacementId>, card: Option<PlacementId>) -> PlcRecord {
    PlcRecord {
        stations: vec![StationRec { id: 1, cpu, ..Default::default() }],
        cards: card.map(|c| CardRec { card: c, config: [("E3".to_string(), "T".to_string())].into(), settings: Default::default() }).into_iter().collect(),
        uses: vec![UseRec { card, station: 1, slot: 2, channel: "E3".into(), device: "-B1".into(), signal: None }],
        controllers: vec![],
    }
}

#[test]
fn renumbering_points_stations_and_cards_to_their_new_symbol() {
    let (_p, w) = open("plc-follow-renumber");
    let (a, b) = other_symbols(&w);
    let mut rec = record(Some(a), Some(b));
    assert!(!renumber(&mut rec, &HashMap::from([(a, a), (b, b)])), "the same numbers change nothing");
    assert!(renumber(&mut rec, &HashMap::from([(a, b), (b, a)])));
    assert_eq!((rec.stations[0].cpu, rec.cards[0].card, rec.uses[0].card), (Some(b), a, Some(a)));
    assert!(renumber(&mut rec, &HashMap::from([(b, b)])));
    assert_eq!(rec.stations[0].cpu, Some(b));
    assert!(rec.cards.is_empty() && rec.uses.is_empty(), "a symbol that is gone releases the card with its settings and channels");
}
