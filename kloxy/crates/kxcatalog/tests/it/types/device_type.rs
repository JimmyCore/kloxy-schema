//! Device types: connections with kind, role and limits, options with their extra terminals, found by type
//! designation.

use crate::common::who;
use kxcatalog::{Catalog, Conn, ConnKind, ConnRole, Current, DevOption, DeviceType, Limits, Meta, Origin, Status};

fn conn(name: &str, role: ConnRole) -> Conn {
    Conn { name: name.into(), kind: ConnKind::Screw, role, ..Default::default() }
}

/// A circulation pump: supply always, the fault contact only with the option "Störmeldung".
fn pump() -> DeviceType {
    let supply = Limits { volts: Some(230.0), current: Some(Current::Ac), section: Some([0.5, 2.5]), ..Default::default() };
    DeviceType {
        meta: Meta::new("geraet.wilo-yonos"),
        maker: "Wilo".into(),
        typ: "Yonos PICO 25/1-6".into(),
        name: "Umwälzpumpe".into(),
        connections: vec![Conn { limits: supply.clone(), ..conn("L", ConnRole::L) }, Conn { limits: supply, ..conn("N", ConnRole::N) }, conn("PE", ConnRole::Pe)],
        groups: vec![],
        options: vec![DevOption {
            key: "stoermeldung".into(),
            label: "Störmeldung".into(),
            connections: vec![conn("11", ConnRole::ContactCommon), Conn { origin: Origin::Estimated, ..conn("14", ConnRole::ContactMake) }],
            ..Default::default()
        }],
    }
}

#[test]
fn a_device_type_is_saved_and_read_back() {
    let t = kxtest::Temp::new("devtype-save");
    let mut c = Catalog::open(t.path());
    assert_eq!(c.save_device_type(pump(), None, &who(), "neu").unwrap(), 1);
    let again = Catalog::open(t.path());
    let read = again.device_type("geraet.wilo-yonos").expect("read back");
    assert_eq!(read.connections, pump().connections);
    assert_eq!(read.options, pump().options);
    assert_eq!(read.meta.version, 1);
    assert!(t.path().join("geraetetypen").join("geraet.wilo-yonos.json").is_file());
}

#[test]
fn an_option_brings_its_extra_terminals() {
    let p = pump();
    let names = |chosen: &[String]| p.connections_with(chosen).iter().map(|(c, o)| format!("{}{}", c.name, o.map(|o| format!(" ({})", o.label)).unwrap_or_default())).collect::<Vec<_>>();
    assert_eq!(names(&[]), ["L", "N", "PE"]);
    assert_eq!(names(&["Stoermeldung".into()]), ["L", "N", "PE", "11 (Störmeldung)", "14 (Störmeldung)"], "keys ignore case");
    assert_eq!(p.option("stoermeldung").unwrap().connections[1].origin, Origin::Estimated);
}

#[test]
fn an_option_connection_with_a_known_name_replaces_it() {
    let mut p = pump();
    p.options.push(DevOption { key: "24v".into(), label: "24 V".into(), connections: vec![conn("L", ConnRole::Plus)], choice: "versorgung".into(), ..Default::default() });
    let got = p.connections_with(&["24v".into()]);
    assert_eq!(got.len(), 3);
    assert_eq!((got[0].0.role, got[0].1.map(|o| o.key.as_str())), (ConnRole::Plus, Some("24v")));
}

#[test]
fn the_type_of_an_article_is_found_by_its_designation() {
    let t = kxtest::Temp::new("devtype-find");
    let mut c = Catalog::open(t.path());
    c.save_device_type(pump(), None, &who(), "neu").unwrap();
    let mut old = pump();
    old.meta = Meta { status: Status::Deprecated, ..Meta::new("geraet.wilo-yonos-alt") };
    c.save_device_type(old, None, &who(), "alt").unwrap();
    assert_eq!(c.device_type_for("", " yonos pico 25/1-6 ").map(|t| t.meta.id.as_str()), Some("geraet.wilo-yonos"), "deprecated last, case ignored");
    assert_eq!(c.device_type_for("WILO", "Yonos PICO 25/1-6").map(|t| t.meta.id.as_str()), Some("geraet.wilo-yonos"));
    assert!(c.device_type_for("Grundfos", "Yonos PICO 25/1-6").is_none(), "another maker");
    assert!(c.device_type_for("", "").is_none());
}
