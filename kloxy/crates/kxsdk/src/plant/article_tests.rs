//! Article connection on a real sheet (copy of the sample project).

use super::*;
use crate::testutil::{sample, vendor};
use kxcatalog::{Meta, Terminal};
use kxewf::library::{Library, SymbolFile};
use kxewf::session::Session;
use std::collections::BTreeMap;

/// The symbol of a placed device.
fn dev(s: &Session, id: PlacementId) -> ElementId {
    s.device_symbol(102, id).expect("the device is on sheet 102")
}

fn pins_of(s: &Session, id: PlacementId) -> Vec<ElementId> {
    s.device_pins(102, id)
}

fn sign_of(s: &Session, id: PlacementId) -> String {
    s.devices().placement(id).map(|p| p.symbol.clone()).unwrap_or_default()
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
fn products_are_found_by_type_and_filtered() {
    let d = std::env::temp_dir().join(format!("sgpt_aconn_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let who = kxcatalog::Author("test".into());
    kxcatalog::Catalog::init_with_seed(&d, &who).unwrap();
    let mut cat = kxcatalog::Catalog::open(&d);
    let ty = cat.types.first().map(|t| t.meta.id.clone()).unwrap();
    let mk = |maker: &str, typ: &str, ty: &str, id: &str| {
        let mut p = product(typ, "1, 2");
        p.maker = maker.into();
        p.aggregate_type = ty.into();
        p.meta = Meta::new(id);
        p
    };
    cat.save_product(mk("Siemens", "QAE2120", &ty, "prod.siemens-qae2120"), None, &who, "t").unwrap();
    cat.save_product(mk("Belimo", "01DT-1BH", &ty, "prod.belimo-01dt"), None, &who, "t").unwrap();
    assert_eq!(find_product(&cat, "qae2120").map(|p| p.maker.as_str()), Some("Siemens"));
    assert!(find_product(&cat, "nix").is_none() && find_product(&cat, " ").is_none());
    let all = products_for(&cat, Some(&ty), "");
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].maker, "Belimo", "sorted by maker");
    assert_eq!(products_for(&cat, Some(&ty), "sie 2120").len(), 1, "words in any order, any part");
    assert!(products_for(&cat, Some(&ty), "gibtsnicht").is_empty());
    assert_eq!(summary(find_product(&cat, "QAE2120").unwrap().connection.as_ref().unwrap()), "Pt1000, 2 Anschlüsse");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_plan_shows_before_and_after() {
    let mut old = product("QAE2120", "1:Messung, 2:Messung");
    old.price = Some(41.5);
    let mut new = product("01DT-1BH", "G, G0, Y");
    new.maker = "Belimo".into();
    {
        let c = new.connection.as_mut().unwrap();
        c.signal = "0–10 V".into();
        c.supply = "24 V AC/DC".into();
        c.symbol = "ETR020".into();
    }
    new.price = Some(88.0);
    let p = plan(Some(&old), "QAE2120", &new, &["1".into(), "2".into()], "ETR016", 1);
    let r = |what: &str| p.rows.iter().find(|r| r.what == what).cloned().unwrap_or_else(|| panic!("no row {what}: {:?}", p.rows));
    assert_eq!((r("Artikel").from.as_str(), r("Artikel").to.as_str()), ("Siemens QAE2120", "Belimo 01DT-1BH"));
    assert_eq!((r("Signal").from.as_str(), r("Signal").to.as_str()), ("Pt1000", "0–10 V"));
    assert_eq!((r("Speisung").from.as_str(), r("Speisung").to.as_str()), ("–", "24 V AC/DC"));
    assert_eq!((r("Preis").from.as_str(), r("Preis").to.as_str()), ("41.50", "88.00"));
    assert!(p.rows.iter().all(|r| r.what != "Leistung"), "no line where both sides are empty");
    assert_eq!(p.pins, vec![(1, "1".to_string(), "G".to_string()), (2, "2".to_string(), "G0".to_string())]);
    assert_eq!(p.symbol, Some(("ETR016".to_string(), "ETR020".to_string())));
    // 2 pins, 3 terminals; signal and supply change with a wired channel
    assert!(p.warnings.iter().any(|w| w.contains("2 Pins") && w.contains("3 Anschlüsse")), "{:?}", p.warnings);
    assert!(p.warnings.iter().any(|w| w.contains("Pt1000 → 0–10 V")));
    assert!(p.warnings.iter().any(|w| w.contains("Speisung")));
    // without a wired channel no channel warning; an unknown old article still shows the type
    let q = plan(None, "ALT-1", &new, &["1".into(), "2".into(), "3".into()], "ETR020", 0);
    assert!(q.warnings.is_empty(), "{:?}", q.warnings);
    assert_eq!(q.rows[0], Row { what: "Artikel", from: "ALT-1".into(), to: "Belimo 01DT-1BH".into() });
    assert!(q.symbol.is_none(), "same symbol: nothing to swap");
    assert!(q.rows.iter().any(|r| r.what == "Signal" && r.from == "–"));
}

#[test]
fn swapping_the_article_can_swap_the_symbol_and_writes_the_new_labels() {
    let (_scratch, dir) = sample("articleswap");
    let elk = Library::open(&vendor().join("MacSchema_Data/Bibliotheken/Elektrotechnik.ewl"));
    let first = SymbolFile::load(&elk.find("ETR016").unwrap()).unwrap();
    // another symbol of the same group with other pins, if the library has one
    let other = (1..60)
        .map(|i| format!("ETR{i:03}"))
        .filter(|id| id != "ETR016")
        .filter_map(|id| elk.find(&id).and_then(|p| SymbolFile::load(&p).ok()))
        .find(|f| kxewf::session::swap::compatible(&first.kind(), &f.kind()) && f.id() != first.id());
    let Some(other) = other else { return };
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(102).unwrap();
    let r = s.place_symbol(102, &first, [500.0, 500.0], None).unwrap();
    let id = {
        let d = s.doc(102).unwrap();
        d.objs(&r).into_iter().find_map(|o| (o.raw_kind() == "Symb").then(|| o.raw_int("sym")).flatten()).map(kxewf::devices::placement_id).unwrap()
    };
    assert_eq!(sign_of(&s, id), first.id());
    let device = dev(&s, id);
    let a = apply(&mut s, 102, device, &product("QAE2120", "1, 2"));
    assert!(a.found);
    // swap to the other symbol with the labels of the new article
    let n = pins_of(&s, id).len();
    let names: Vec<String> = (0..n + 1).map(|i| format!("Z{i}")).collect();
    let b = swap(&mut s, 102, id, &product("QAE9999", &names.join(", ")), Some(&other)).unwrap();
    assert!(b.found && b.terminals == n + 1);
    assert_eq!(sign_of(&s, id), other.id(), "the device now has the other symbol");
    let d = s.doc(102).unwrap();
    let g = s.device_objects(102, id).unwrap();
    assert!(d.objs(&g).into_iter().filter(|o| o.raw_kind() == "sTyp").all(|o| o.text().unwrap_or_default() == "QAE9999"));
    let labels = labels_of(&s, id);
    assert!(!labels.is_empty() && labels.iter().enumerate().all(|(i, l)| *l == names[i]), "{labels:?} / {names:?}");
}

#[test]
fn the_product_of_the_aggregate_feeds_the_text_group_of_a_principle_symbol() {
    use crate::plant::aggregates::PlantModel;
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
    let chan = s.channel_report_with(&pot, &kxewf::session::chantext::AksRule::default());
    // without a product the group has no article
    let v = crate::principle::label::values_for(&s, &plant, &chan, &arts, "L01.PU01");
    assert!(!v.contains_key("artikel.hersteller") && !v.contains_key("typ"), "{v:?}");
    // with it: maker, name, type and the columns
    plant.get_mut(id).unwrap().product_id = Some("prod.grundfos-magna3".into());
    let v = crate::principle::label::values_for(&s, &plant, &chan, &arts, "L01.PU01");
    assert_eq!(v.get("artikel.hersteller").map(String::as_str), Some("Grundfos"));
    assert_eq!(v.get("artikel.bezeichnung").map(String::as_str), Some("Grundfos Magna3 32-100"));
    assert_eq!(v.get("typ").map(String::as_str), Some("Magna3 32-100"));
    assert_eq!(v.get("artikel.speisung").map(String::as_str), Some("230 V"));
    assert_eq!(v.get("artikel.power_kw").map(String::as_str), Some("0,25"));
    // a product that the catalog no longer has: nothing is invented
    plant.get_mut(id).unwrap().product_id = Some("prod.weg".into());
    assert!(!crate::principle::label::values_for(&s, &plant, &chan, &arts, "L01.PU01").contains_key("typ"));
}
