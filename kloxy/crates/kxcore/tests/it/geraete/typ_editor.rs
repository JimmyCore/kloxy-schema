//! The device type editor: part symbols from the company library matched by pin name, the completeness check, saving
//! against the version the editor started from.

use kxcatalog::{Conn, DeviceType, Origin, PartSymbol, PinMap};
use kxcore::devtype_edit as de;
use kxcore::Workspace;
use serde_json::json;

/// A contactor with coil, three main poles, one make and one break contact.
fn contactor() -> DeviceType {
    let mut t = de::new_type("Muster", "K3-11", "Schütz").unwrap();
    t.connections = ["A1", "A2", "1", "2", "3", "4", "5", "6", "13", "14", "21", "22"].iter().map(|n| Conn { name: n.to_string(), ..Default::default() }).collect();
    t
}

#[test]
fn a_contactor_type_gets_coil_main_and_auxiliary_contacts_and_the_check_lists_what_is_not_shown() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("typ-editor");
    let firma = p.firma();
    kxcore::settings::update(&json!({ "paths": { "company_dir": firma.display().to_string() } })).unwrap();
    kxsdk::api::library::electrical::create_electro_library(&firma, kxadapter::ewf::write_library).unwrap();
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let mut t = contactor();
    assert_eq!(t.meta.id, "geraet.muster-k3-11");

    // nothing shown yet: every connection is a finding
    assert_eq!(de::type_view(&mut w, &t, None).unwrap().findings.len(), 12);

    // coil, main contacts and a make contact: pins matched by name, estimated
    for s in ["FEK001", "FE1004", "FE1001"] {
        let part = de::add_part(&mut w, &t, s, None).unwrap();
        t.parts.push(part);
    }
    assert!(t.parts[0].main && !t.parts[1].main && !t.parts[2].main);
    assert_eq!(t.parts[0].pins.iter().map(|m| (m.pin, m.conn.as_str(), m.origin)).collect::<Vec<_>>(), [(0, "A1", Origin::Estimated), (1, "A2", Origin::Estimated)]);
    assert_eq!(t.parts[1].pins.len(), 6);
    let v = de::type_view(&mut w, &t, None).unwrap();
    assert_eq!(v.parts.iter().map(|p| (p.name.as_str(), p.found)).collect::<Vec<_>>(), [("Schütz -10", true), ("Hauptkontakt 3-pol.", true), ("Schliesser", true)]);
    assert_eq!(v.parts[2].pins, ["13", "14"]);
    assert_eq!(v.findings, ["Anschluss 21 zeigt kein Symbol.", "Anschluss 22 zeigt kein Symbol."]);

    // a second make contact finds nothing free; assigned by hand to 13 it shows 13 twice
    assert!(de::add_part(&mut w, &t, "FE1001", None).unwrap().pins.is_empty());
    t.parts.push(PartSymbol { symbol: "FE1001".into(), main: false, pins: vec![PinMap { pin: 0, conn: "13".into(), origin: Origin::Stored }] });
    let v = de::type_view(&mut w, &t, None).unwrap();
    assert!(v.findings.contains(&"Anschluss 13 ist mehrfach gezeigt: Schliesser Pin 1, Schliesser Pin 1.".to_string()), "{:?}", v.findings);
    t.parts.pop();

    // the break contact completes the set
    let part = de::add_part(&mut w, &t, "FE1002", None).unwrap();
    t.parts.push(part);
    assert!(de::type_view(&mut w, &t, None).unwrap().findings.is_empty());
    assert!(de::add_part(&mut w, &t, "FEZ999", None).is_err());
    t.parts.push(PartSymbol { symbol: "FEZ999".into(), ..Default::default() });
    assert_eq!(de::type_view(&mut w, &t, None).unwrap().findings, ["Symbol FEZ999 fehlt in den Bibliotheken."]);
    t.parts.pop();

    // saved new, listed, changed against its version; a stale copy is refused
    let dir = firma.join("Katalog");
    assert_eq!(de::save_type(Some(&dir), t.clone(), true), Ok(1));
    assert!(de::save_type(Some(&dir), t.clone(), true).is_err(), "the id exists");
    let row = de::list_types(Some(&dir)).into_iter().find(|r| r.id == t.meta.id).unwrap();
    assert_eq!((row.connections, row.parts, row.version), (12, 4, 1));
    let mut loaded = de::load_type(Some(&dir), &t.meta.id).unwrap();
    assert_eq!(loaded.parts, t.parts);
    loaded.name = "Leistungsschütz".into();
    assert_eq!(de::save_type(Some(&dir), loaded, false), Ok(2));
    assert!(de::save_type(Some(&dir), t, false).is_err(), "stale version");
}

#[test]
fn a_type_needs_a_designation_and_named_unique_connections() {
    assert!(de::new_type("Muster", " ", "").is_err());
    let temp = kxtest::Temp::new("typ-editor");
    let dir = temp.path();
    assert!(de::new_type("Maker", &"X".repeat(90), "").is_ok());
    let mut t = contactor();
    t.connections.push(Conn { name: "A1".into(), ..Default::default() });
    assert_eq!(de::save_type(Some(dir), t.clone(), true), Err("Anschluss A1 gibt es zweimal.".into()));
    t.connections.pop();
    t.connections.push(Conn::default());
    assert_eq!(de::save_type(Some(dir), t, true), Err("Jeder Anschluss braucht einen Namen.".into()));
}

#[test]
fn an_option_can_replace_a_pin_once_but_not_twice() {
    let dir = kxtest::Temp::new("option-pins");
    let mut t = contactor();
    let pin = t.connections[0].clone();
    t.options.push(kxcatalog::DevOption { key: "variant".into(), connections: vec![pin.clone(), pin], ..Default::default() });
    assert_eq!(de::save_type(Some(dir.path()), t.clone(), true), Err("Anschluss A1 gibt es zweimal.".into()));
    assert!(de::list_types(Some(dir.path())).is_empty());
    t.options[0].connections.pop();
    assert_eq!(de::save_type(Some(dir.path()), t, true), Ok(1));
}

#[test]
fn ambiguous_slots_are_refused_before_writing() {
    let dir = kxtest::Temp::new("ambiguous-slot");
    let mut t = de::new_type("Maker", "CPU", "").unwrap();
    t.slots = ["IO", " io "].map(|name| kxcatalog::SlotDef { name: name.into(), ..Default::default() }).into();
    assert!(de::save_type(Some(dir.path()), t, true).unwrap_err().contains("zweimal"));
    assert!(de::list_types(Some(dir.path())).is_empty());
}
