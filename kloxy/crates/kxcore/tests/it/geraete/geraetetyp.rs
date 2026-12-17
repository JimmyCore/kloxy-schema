//! The device type of a device: its connections by type, options that bring extra terminals under the device's tag,
//! chosen in one undo step.

use super::hilfe::{ev, free_spot};
use kxcatalog::{Author, Catalog, Conn, ConnRole, DevOption, DeviceType, Meta};
use kxcore::inspector::{inspect_full, ViewsDetail};
use kxcore::{exec, exec_arg, Tool, Workspace};
use kxmodel::ElementId;
use serde_json::json;

/// A circulation pump: supply always, the fault contact 11/14 only with the option "Störmeldung".
fn pump_type() -> DeviceType {
    let c = |n: &str, role| Conn { name: n.into(), role, ..Default::default() };
    DeviceType {
        meta: Meta::new("geraet.up25"),
        maker: "Muster".into(),
        typ: "UP 25-60".into(),
        name: "Umwälzpumpe".into(),
        connections: vec![c("L", ConnRole::L), c("N", ConnRole::N), c("PE", ConnRole::Pe)],
        options: vec![DevOption {
            key: "stoermeldung".into(), label: "Störmeldung".into(), connections: vec![c("11", ConnRole::ContactCommon), c("14", ConnRole::ContactMake)], ..Default::default()
        }],
        ..Default::default()
    }
}

fn views(w: &mut Workspace, page: i64, sym: ElementId) -> ViewsDetail {
    w.select_ids(page, [sym]);
    inspect_full(w).detail.and_then(|d| d.device).and_then(|d| d.views).expect("a device section with views")
}

fn conn<'a>(v: &'a ViewsDetail, name: &str) -> Option<&'a kxcore::inspector::ConnRow> {
    v.conns.iter().find(|c| c.name == name)
}

#[test]
fn a_pump_type_offers_its_fault_contact_under_the_pumps_tag() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("devtype");
    let firma = p.firma();
    kxcore::settings::update(&json!({ "paths": { "company_dir": firma.display().to_string() } })).unwrap();
    kxsdk::api::library::electrical::create_electro_library(&firma, kxadapter::ewf::write_library).unwrap();
    Catalog::open(&firma.join("Katalog")).save_device_type(pump_type(), None, &Author("Test".into()), "neu").unwrap();
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let (motor, tag) = {
        let m = w.doc.model(102).unwrap();
        let d = m.devices.iter().find(|d| d.tag().starts_with("-102M")).expect("a motor on sheet 102");
        (d.symbol, d.tag())
    };

    // without an article the device has no type: what is drawn
    let v = views(&mut w, 102, motor);
    assert!(v.device_type.is_empty() && v.options.is_empty(), "{v:?}");
    assert!(v.conns.iter().all(|c| !c.drawn_only), "no type, nothing to tell apart");

    // the article names the pump type: its connections and its option
    assert!(exec_arg(&mut w, "dev.type", Some("typ=UP 25-60")).ok);
    let v = views(&mut w, 102, motor);
    assert_eq!(v.device_type, "UP 25-60 Umwälzpumpe");
    assert_eq!(v.options.iter().map(|o| (o.label.as_str(), o.on)).collect::<Vec<_>>(), [("Störmeldung", false)]);
    assert_eq!(conn(&v, "L").map(|c| c.role), Some("L"));
    assert!(conn(&v, "14").is_none(), "without the option no fault contact");

    // the option brings 11 and 14, not drawn yet, under the pump's tag
    w.select_ids(102, [motor]);
    let r = exec_arg(&mut w, "dev.option", Some("stoermeldung"));
    assert!(r.ok && r.message.contains("Störmeldung (11, 14)"), "{}", r.message);
    let v = views(&mut w, 102, motor);
    assert_eq!(v.tag, tag);
    assert!(v.options[0].on);
    let fourteen = conn(&v, "14").expect("14 offered");
    assert_eq!((fourteen.option.as_str(), fourteen.role, fourteen.at.len()), ("Störmeldung", "Schliesser", 0));

    // placed from there on another sheet, it is a view of the pump
    let o = free_spot(&mut w, 103);
    w.select_ids(102, [motor]);
    assert!(exec_arg(&mut w, "dev.view", Some("anschluss=14")).ok);
    w.input(ev("down", 103, o[0] + 40.0, o[1] + 100.0));
    assert_eq!(w.tool(), Tool::Select);
    let v = views(&mut w, 102, motor);
    assert_eq!(conn(&v, "14").map(|c| c.at.iter().map(|a| a.page).collect::<Vec<_>>()), Some(vec![103]));

    // the choice is one undo step and stays with the project
    assert!(exec(&mut w, "edit.undo").ok, "the terminal");
    assert!(exec(&mut w, "edit.undo").ok, "the option");
    let v = views(&mut w, 102, motor);
    assert!(!v.options[0].on && conn(&v, "14").is_none(), "{:?}", v.options);
    w.select_ids(102, [motor]);
    assert!(exec_arg(&mut w, "dev.option", Some("stoermeldung an")).ok);
    w.save().unwrap();
    let again = Workspace::open(p.path());
    let dev = w.doc.devices().device_of(w.doc.model(102).unwrap().device_of(motor).and_then(|d| d.placement).unwrap()).unwrap().id;
    assert_eq!(again.doc.device_attrs(dev).options.len(), 1, "the option is kept in the project");

    // an option the type does not have
    let r = exec_arg(&mut w, "dev.option", Some("frostschutz"));
    assert!(!r.ok && r.message.contains("Optionen: stoermeldung"), "{}", r.message);
}
