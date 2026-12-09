//! The PLC as the UI shows it: catalog search, demands, overview and the selected symbol.

use kxewf::session::Session;
use kxplant::plc::view::{demands, overview, search, symbol_selection};
use kxplc::{Catalog, ChannelUse, IoClass, Placed, PlcProject, Station};
use kxsdk::plant::aggregates::PlantModel;
use std::collections::HashMap;

fn first_channel() -> String {
    Catalog::bundled().get("PCD3.W340").expect("PCD3.W340 in the catalog").channels[0].name.clone()
}

fn station() -> PlcProject {
    let st = Station {
        id: 1,
        tag: "-A1".into(),
        family: "saia.pcd3".into(),
        head: "PCD3.M5540".into(),
        modules: vec![Placed { slot: 2, typ: "PCD3.W340".into(), ..Default::default() }],
        uses: vec![ChannelUse { slot: 2, channel: first_channel(), dp: "H01.TF01.X01".into(), class: Some(IoClass::Ai), ..Default::default() }],
        ..Default::default()
    };
    PlcProject { stations: vec![st] }
}

#[test]
fn the_catalog_search_filters_by_family_kind_and_text() {
    let cat = Catalog::bundled();
    let hits = search(cat, "8 ai pt1000", Some("saia.pcd3"), Some("ea"), None, None, false);
    assert!(hits.iter().any(|h| h.typ == "PCD3.W340"), "{hits:?}");
    assert!(hits.iter().all(|h| h.family == "saia.pcd3"));
    assert!(search(cat, "8 ai pt1000", Some("saia.pcd3"), Some("cpu"), None, None, false).iter().all(|h| h.typ != "PCD3.W340"));
}

#[test]
fn an_empty_plant_model_needs_no_channel() {
    let t = kxtest::Temp::new("plc-view-demands");
    assert!(demands(&PlantModel::default(), &kxcatalog::Catalog::open(t.path())).is_empty());
}

#[test]
fn the_overview_shows_stations_cards_and_used_channels_without_a_drawing() {
    let cat = Catalog::bundled();
    let o = overview(None, &station(), &[], cat, &HashMap::new(), None);
    assert!(!o.native);
    assert_eq!(o.stations.len(), 1);
    let st = &o.stations[0];
    assert_eq!(st.tag, "-A1");
    assert!(st.drawn.is_empty(), "nothing drawn without a session");
    let card = st.slots.iter().find(|s| s.slot == 2).and_then(|s| s.module.as_ref()).expect("the card in slot 2");
    assert_eq!(card.info.typ, "PCD3.W340");
    let ch = card.channels.iter().find(|c| c.name == first_channel()).expect("the first channel");
    assert_eq!(ch.uses.first().map(|u| u.dp.as_str()), Some("H01.TF01.X01"));
    let (_, used, cap) = st.usage.iter().find(|(c, _, _)| *c == IoClass::Ai).copied().unwrap();
    assert_eq!(used, 1);
    assert!(cap >= 8);
    assert_eq!(o.orphans, 0);
    assert!(o.loose.is_empty());
}

#[test]
fn a_symbol_that_is_no_plc_symbol_is_no_plc_selection() {
    let p = kxtest::Projekt::mehrzweckhalle("plc-view-selection");
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    let plc: Vec<_> = kxplant::plc::drawn::drawn(&s).iter().map(|d| d.sym).collect();
    let devices = s.devices();
    let p = devices.placements().iter().find(|p| !plc.contains(&p.id)).expect("a device that is no PLC symbol");
    let (page, sym) = (p.page, p.id);
    assert!(symbol_selection(&s, Catalog::bundled(), &PlcProject::default(), page, sym).is_none());
}
