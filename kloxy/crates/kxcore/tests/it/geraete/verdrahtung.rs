//! The wiring rules in the device check: a device whose type comes from the company catalog through its article.

use kxcatalog::{Author, Catalog, Conn, ConnRole, DeviceType, Meta, Status};
use kxcore::{exec, exec_arg, Workspace};
use serde_json::json;

#[test]
fn the_device_check_lists_a_connection_the_type_does_not_have() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("wiring");
    let firma = p.firma();
    kxcore::settings::update(&json!({ "paths": { "company_dir": firma.display().to_string() } })).unwrap();
    // a released motor type with windings only, no PE
    let c = |n: &str| Conn { name: n.into(), role: ConnRole::Other, ..Default::default() };
    let ty = DeviceType {
        meta: Meta { status: Status::Released, ..Meta::new("geraet.m3") },
        maker: "Muster".into(),
        typ: "M3 ohne PE".into(),
        connections: vec![c("U1"), c("V1"), c("W1")],
        ..Default::default()
    };
    Catalog::open(&firma.join("Katalog")).save_device_type(ty, None, &Author("Test".into()), "neu").unwrap();
    let mut w = Workspace::open_ewf(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let motor = {
        let m = w.doc.session.as_ref().unwrap().model(102).unwrap();
        m.devices.iter().find(|d| d.tag() == "-102M2").expect("motor -102M2").symbol
    };
    assert!(w.doc.device_check().unwrap().items.iter().all(|f| f.rule != "Kontakte"), "no type, no wiring finding");

    w.select_ids(102, [motor]);
    assert!(exec_arg(&mut w, "dev.type", Some("typ=M3 ohne PE")).ok);
    let found = w.doc.device_check().unwrap();
    let f = found.items.iter().find(|f| f.rule == "Kontakte").unwrap_or_else(|| panic!("{:?}", found.items));
    assert_eq!(f.text, "-102M2: Anschluss PE ist gezeichnet, den hat der Typ M3 ohne PE nicht (mehr gezeichnet, als das Gerät hat).");
    assert_eq!((f.severity, f.page, f.objs.len()), ("fehler", 102, 1));
    let r = exec(&mut w, "check.devices");
    assert!(r.ok && !r.message.contains("(0 Fehler"), "{}", r.message);
}
