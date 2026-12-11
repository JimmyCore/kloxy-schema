//! Device types: connections with kind, role and limits, options with their extra terminals, found by type
//! designation.

use crate::common::who;
use kxcatalog::{BusAmount, Mount, Place, Plug, SlotDef};
use kxcatalog::{Catalog, Conn, ConnKind, ConnRole, Current, DevOption, DeviceType, Limits, Meta, Origin, PartFinding, PartSymbol, PinMap, Status};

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
        options: vec![DevOption {
            key: "stoermeldung".into(),
            label: "Störmeldung".into(),
            connections: vec![conn("11", ConnRole::ContactCommon), Conn { origin: Origin::Estimated, ..conn("14", ConnRole::ContactMake) }],
            ..Default::default()
        }],
        ..Default::default()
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

/// A contactor: coil, three main contacts, one make and one break auxiliary contact.
fn contactor() -> DeviceType {
    let c = |n: &str, role| Conn { name: n.into(), role, ..Default::default() };
    let mut connections = vec![c("A1", ConnRole::CoilA1), c("A2", ConnRole::CoilA2)];
    for (a, b) in [("1", "2"), ("3", "4"), ("5", "6")] {
        connections.extend([c(a, ConnRole::ContactCommon), c(b, ConnRole::ContactMake)]);
    }
    connections.extend([c("13", ConnRole::ContactCommon), c("14", ConnRole::ContactMake), c("21", ConnRole::ContactCommon), c("22", ConnRole::ContactBreak)]);
    DeviceType { meta: Meta::new("geraet.schuetz"), typ: "LS 9".into(), name: "Leistungsschütz".into(), connections, ..Default::default() }
}

/// Pins of the library symbols the tests use.
fn pins_of(id: &str) -> Option<Vec<String>> {
    let v: &[&str] = match id {
        "SPULE" => &["A1", "A2"],
        "HAUPT" => &["1", "2", "3", "4", "5", "6"],
        "SCHLIESSER" => &["", ""],
        "OEFFNER" => &["21", "22"],
        _ => return None,
    };
    Some(v.iter().map(|s| s.to_string()).collect())
}

#[test]
fn a_contactor_shows_coil_main_and_auxiliary_contacts_as_part_symbols() {
    let mut t = contactor();
    // existing symbols are matched by their pin names, estimated
    for id in ["SPULE", "HAUPT"] {
        let part = t.match_by_name(id, &pins_of(id).unwrap());
        t.parts.push(part);
    }
    assert!(t.parts[0].main && !t.parts[1].main, "the first is the main symbol");
    assert_eq!(t.parts[1].pins.iter().map(|m| (m.pin, m.conn.as_str(), m.origin)).collect::<Vec<_>>()[..2], [(0, "1", Origin::Estimated), (1, "2", Origin::Estimated)]);
    // a make contact symbol without names: its pins are assigned by hand
    t.parts.push(PartSymbol {
        symbol: "SCHLIESSER".into(),
        pins: vec![PinMap { pin: 0, conn: "13".into(), origin: Origin::Stored }, PinMap { pin: 1, conn: "14".into(), origin: Origin::Stored }],
        ..Default::default()
    });
    let name = |i: usize| t.parts[i].symbol.clone();
    let texts: Vec<String> = t.check_parts(pins_of).iter().map(|f| f.text(name)).collect();
    assert_eq!(texts, ["Anschluss 21 zeigt kein Symbol.", "Anschluss 22 zeigt kein Symbol."], "the break contact is missing");
    let part = t.match_by_name("OEFFNER", &pins_of("OEFFNER").unwrap());
    assert!(!part.main, "the set has its main symbol");
    t.parts.push(part);
    assert!(t.check_parts(pins_of).is_empty());
}

#[test]
fn the_check_finds_twice_shown_unknown_and_missing() {
    let mut t = contactor();
    t.connections.truncate(4);
    t.options.push(DevOption { key: "hilfs".into(), label: "Hilfsschalter".into(), connections: vec![conn("53", ConnRole::ContactCommon)], ..Default::default() });
    let pin = |pin, conn: &str| PinMap { pin, conn: conn.into(), origin: Origin::Stored };
    t.parts = vec![
        PartSymbol { symbol: "SPULE".into(), main: true, pins: vec![pin(0, "A1"), pin(1, "A2")] },
        PartSymbol { symbol: "HAUPT".into(), main: true, pins: vec![pin(0, "1"), pin(1, "A1"), pin(2, "99"), pin(7, "2")] },
        PartSymbol { symbol: "WEG".into(), main: false, pins: vec![] },
    ];
    let found = t.check_parts(pins_of);
    assert_eq!(
        found,
        [
            PartFinding::Mains(2),
            PartFinding::UnknownConn { part: 1, pin: 2, conn: "99".into() },
            PartFinding::NoSuchPin { part: 1, pin: 7 },
            PartFinding::NoSuchSymbol { part: 2, symbol: "WEG".into() },
            PartFinding::ShownTwice { conn: "A1".into(), at: vec![(0, 0), (1, 1)] },
            PartFinding::NotShown { conn: "2".into(), option: None },
            PartFinding::NotShown { conn: "53".into(), option: Some("Hilfsschalter".into()) },
        ]
    );
    let name = |i: usize| t.parts[i].symbol.clone();
    assert_eq!(found[4].text(name), "Anschluss A1 ist mehrfach gezeigt: SPULE Pin 1, HAUPT Pin 2.");
    assert_eq!(PartFinding::Mains(0).text(name), "Kein Hauptsymbol im Satz.");
}

#[test]
fn a_part_set_is_saved_with_the_type() {
    let tmp = kxtest::Temp::new("devtype-parts");
    let mut t = contactor();
    t.parts.push(t.match_by_name("SPULE", &pins_of("SPULE").unwrap()));
    let mut c = Catalog::open(tmp.path());
    c.save_device_type(t.clone(), None, &who(), "neu").unwrap();
    assert_eq!(Catalog::open(tmp.path()).device_type("geraet.schuetz").unwrap().parts, t.parts);
}

#[test]
fn places_mounts_plugs_slots_and_buses_are_saved_with_the_type() {
    let tmp = kxtest::Temp::new("devtype-mounting");
    let mut t = contactor();
    t.places = vec![Place { name: "seitlich".into(), count: 2 }];
    t.mounts_on = Some(Mount { carriers: vec!["QS40".into()], place: "Front".into() });
    t.plugs = vec![Plug { name: "X1".into(), typ: "GST18i3 Stecker".into(), poles: 3, coding: "A".into(), mate: "GST18i3 Buchse".into() }];
    t.slots = vec![SlotDef { name: "0".into(), takes: vec!["E/A".into()] }];
    t.budgets = vec![BusAmount { bus: "+5V".into(), ma: 600 }];
    t.bus_load = vec![BusAmount { bus: "V+".into(), ma: 20 }];
    t.card_kind = "E/A".into();
    let mut c = Catalog::open(tmp.path());
    c.save_device_type(t.clone(), None, &who(), "neu").unwrap();
    let back = Catalog::open(tmp.path()).device_type("geraet.schuetz").unwrap().clone();
    assert_eq!(DeviceType { meta: t.meta.clone(), ..back }, t, "all but the stamp read back");
}

#[test]
fn a_plug_fits_its_counterpart_with_the_same_poles_and_coding() {
    let plug = |typ: &str, poles: u16, coding: &str, mate: &str| Plug { name: "X1".into(), typ: typ.into(), poles, coding: coding.into(), mate: mate.into() };
    let male = plug("GST18i3 Stecker", 3, "A", "GST18i3 Buchse");
    assert_eq!(male.fits(&plug("GST18i3 Buchse", 3, "A", "")), Ok(()));
    assert_eq!(plug("GST18i3 Buchse", 3, "A", "").fits(&male), Ok(()), "either side may name the counterpart");
    assert_eq!(male.fits(&plug("RJ45", 8, "", "")), Err("RJ45 ist nicht das Gegenstück zu GST18i3 Stecker".into()));
    assert_eq!(male.fits(&plug("GST18i3 Buchse", 5, "A", "")), Err("3 gegen 5 Pole".into()));
    assert_eq!(male.fits(&plug("GST18i3 Buchse", 3, "", "")), Err("Kodierung A gegen keine".into()));
}
