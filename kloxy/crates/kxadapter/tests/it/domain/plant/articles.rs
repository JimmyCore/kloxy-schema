//! Article connection on a real sheet (copy of the sample project).

use super::super::{sample, vendor};
use kxcatalog::{Connection, Meta, Product, Terminal};
use kxewf::library::SymbolFile;
use kxewf::session::Session;
use kxmodel::library::Library;
use kxmodel::{ElementId, PlacementId};
use kxsdk::api::plant::article::{apply, as_articles, pin_texts};
use std::collections::BTreeMap;

/// The symbol of a placed device.
fn dev(s: &Session, id: PlacementId) -> ElementId {
    s.device_symbol(102, id).expect("the device is on sheet 102")
}

fn pins_of(s: &Session, id: PlacementId) -> Vec<ElementId> {
    s.device_pins(102, id)
}

fn labels_of(s: &Session, id: PlacementId) -> Vec<String> {
    s.model(102).and_then(|m| m.placement(id).map(pin_texts)).unwrap_or_default()
}

fn product(typ: &str, terminals: &str) -> Product {
    Product {
        meta: Meta::new("prod.x"),
        maker: "Siemens".into(),
        typ: typ.into(),
        aggregate_type: "aggr.tf".into(),
        article_no: String::new(),
        supplier: String::new(),
        price: None,
        etim: String::new(),
        datasheet: String::new(),
        data: BTreeMap::new(),
        connection: Some(Connection { signal: "Pt1000".into(), terminals: Connection::parse_terminals(terminals), ..Default::default() }),
        features: Vec::new(),
        ..Default::default()
    }
}

#[test]
fn the_article_writes_its_type_and_terminal_labels_on_the_device() {
    let (_scratch, dir) = sample("articleconn");
    let elk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/Elektrotechnik.ewl"));
    let sym = SymbolFile::load(&elk.find("ETR016").unwrap()).unwrap();
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(102).unwrap();
    let r = s.place_symbol(102, &sym, [500.0, 500.0], None).unwrap();
    let id = {
        let d = s.doc(102).unwrap();
        d.objs(&r).into_iter().find_map(|o| (o.raw_kind() == "Symb").then(|| o.raw_int("sym")).flatten()).map(kxewf::devices::placement_id).unwrap()
    };
    let pins = pins_of(&s, id);
    assert!(pins.len() >= 2, "{pins:?}");
    let n = pins.len();

    // as many terminals as pins: all labelled, type set
    let names: Vec<String> = (0..n).map(|i| format!("T{}", i + 1)).collect();
    let device = dev(&s, id);
    let a = apply(&mut s, 102, device, &product("QAE2120", &names.join(", ")));
    assert_eq!((a.found, a.pins, a.terminals, a.written), (true, n, n, n));
    assert!(a.fits() && a.text("QAE2120").contains("beschriftet"));
    let d = s.doc(102).unwrap();
    assert_eq!(labels_of(&s, id), names);
    let g = s.device_objects(102, id).unwrap();
    assert!(d.objs(&g).into_iter().filter(|o| o.raw_kind() == "sTyp").all(|o| o.text().unwrap_or_default() == "QAE2120"));

    // Even a direct SDK call cannot overwrite a drawing with a withdrawn
    // product or a sourced variant using legacy positional terminal order.
    use kxcatalog::equipment::evidence::{Fact, Observation, Variant};
    let mut unsafe_choice = product("Other", "A,B");
    unsafe_choice.meta.status = kxcatalog::Status::Deprecated;
    assert!(!apply(&mut s, 102, device, &unsafe_choice).fits());
    unsafe_choice.meta.status = kxcatalog::Status::Released;
    unsafe_choice.order_number = "XX".into();
    unsafe_choice
        .observe(vec![Observation {
            variant: Variant { maker: unsafe_choice.maker.clone(), series: "Series".into(), order: "XX".into(), market: "CH".into(), revision: "A".into() },
            source: "Test".into(),
            page: 1,
            fact: Fact::Protocol { name: "wired".into() },
        }])
        .unwrap();
    let refused = apply(&mut s, 102, device, &unsafe_choice);
    assert!(refused.text("Other").contains("Anschlusszuordnung"));
    assert_eq!(labels_of(&s, id), names);
    assert_eq!(s.model(102).unwrap().placement(id).unwrap().article, "QAE2120");

    // more terminals than pins: the first ones are written and the result says so
    let many: Vec<String> = (0..n + 2).map(|i| format!("M{i}")).collect();
    let device = dev(&s, id);
    let b = apply(&mut s, 102, device, &product("QAE2121", &many.join(",")));
    assert_eq!((b.pins, b.terminals, b.written), (n, n + 2, n));
    assert!(!b.fits() && b.text("QAE2121").contains("Pins"), "{}", b.text("QAE2121"));

    // an article without a picture only sets the type and keeps the labels
    let mut plain = product("QAE2122", "");
    plain.connection = None;
    let before = labels_of(&s, id);
    let device = dev(&s, id);
    let c = apply(&mut s, 102, device, &plain);
    assert_eq!((c.terminals, c.written), (0, 0));
    let after = labels_of(&s, id);
    assert_eq!(before, after);
    // an unknown device
    assert!(!apply(&mut s, 102, ElementId::from_u32(999_999), &plain).found);
    let _ = Terminal::default();
}

#[test]
fn the_product_of_the_aggregate_feeds_the_text_group_of_a_principle_symbol() {
    use kxsdk::api::plant::aggregates::PlantModel;
    let (_scratch, dir) = sample("articlevals");
    let mut s = Session::open(&dir).unwrap();
    let mut plant = PlantModel::default();
    let id = plant.add_numbered("L01", "PU", "001", "Heizgruppenpumpe", "", 0, BTreeMap::new()).unwrap();
    let mut p = product("Magna3 32-100", "1, 2");
    p.maker = "Grundfos".into();
    p.meta = Meta::new("prod.grundfos-magna3");
    p.connection.as_mut().unwrap().supply = "230 V".into();
    p.data.insert("power_kw".into(), "0,25".into());
    let arts = as_articles(&[p.clone()]);
    assert_eq!(arts[0].group, "katalog:prod.grundfos-magna3");
    let pot = s.potentials().unwrap();
    let chan = s.channel_report_with(&pot, &kxmodel::chantext::AksRule::default());
    // without a product the group has no article
    let v = kxsdk::api::principle::label::values_for(&s, &plant, &chan, &arts, "L01.PU01");
    assert!(!v.contains_key("artikel.hersteller") && !v.contains_key("typ"), "{v:?}");
    // with it: maker, name, type and the columns
    plant.get_mut(id).unwrap().product_id = Some("prod.grundfos-magna3".into());
    let v = kxsdk::api::principle::label::values_for(&s, &plant, &chan, &arts, "L01.PU01");
    assert_eq!(v.get("artikel.hersteller").map(String::as_str), Some("Grundfos"));
    assert_eq!(v.get("artikel.bezeichnung").map(String::as_str), Some("Grundfos Magna3 32-100"));
    assert_eq!(v.get("typ").map(String::as_str), Some("Magna3 32-100"));
    assert_eq!(v.get("artikel.speisung").map(String::as_str), Some("230 V"));
    assert_eq!(v.get("artikel.power_kw").map(String::as_str), Some("0,25"));
    // a product that the catalog no longer has: nothing is invented
    plant.get_mut(id).unwrap().product_id = Some("prod.weg".into());
    assert!(!kxsdk::api::principle::label::values_for(&s, &plant, &chan, &arts, "L01.PU01").contains_key("typ"));
}
