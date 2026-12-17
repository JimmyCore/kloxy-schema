//! Add-ons on a device and cards in slots on the sample project: an auxiliary contact block brings its contacts under
//! the carrier's tag, a full place refuses, a card in a slot the carrier lacks is said and found.

use kxcatalog::{BusAmount, Conn, ConnRole, DeviceType, Meta, Mount, Place, Plug, SlotDef};
use kxcore::devtype_edit as editor;
use kxcore::inspector::{inspect_full, ViewsDetail};
use kxcore::{exec, exec_arg, Workspace};
use kxmodel::ElementId;
use serde_json::json;

fn conn(name: &str, role: ConnRole) -> Conn {
    Conn { name: name.into(), role, ..Default::default() }
}

/// A main switch with two places at the side.
fn switch() -> DeviceType {
    DeviceType {
        meta: Meta::new("geraet.qs40"),
        maker: "Muster".into(),
        typ: "QS40".into(),
        connections: ["1", "2", "3", "4", "5", "6"].iter().map(|n| conn(n, ConnRole::Other)).collect(),
        places: vec![Place { name: "seitlich".into(), count: 2 }],
        ..Default::default()
    }
}

/// An auxiliary contact block for the side of a QS40.
fn block() -> DeviceType {
    DeviceType {
        meta: Meta::new("geraet.hn11"),
        maker: "Muster".into(),
        typ: "HN11".into(),
        connections: vec![conn("13", ConnRole::ContactCommon), conn("14", ConnRole::ContactMake)],
        mounts_on: Some(Mount { carriers: vec!["QS40".into()], place: "seitlich".into() }),
        ..Default::default()
    }
}

/// An I/O card.
fn card() -> DeviceType {
    DeviceType { meta: Meta::new("geraet.ea8"), maker: "Muster".into(), typ: "EA8".into(), card_kind: "E/A".into(), bus_load: vec![BusAmount { bus: "+5V".into(), ma: 50 }], ..Default::default() }
}

fn symbol(w: &Workspace, page: i64, tag: &str) -> ElementId {
    let m = w.doc.model(page).unwrap();
    m.devices.iter().find(|d| d.tag() == tag).unwrap_or_else(|| panic!("{tag} on sheet {page}")).symbol
}

fn views(w: &mut Workspace, page: i64, sym: ElementId) -> ViewsDetail {
    w.select_ids(page, [sym]);
    inspect_full(w).detail.and_then(|d| d.device).and_then(|d| d.views).expect("a device section with views")
}

fn open(tag: &str) -> (kxtest::Projekt, Workspace) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let firma = p.firma();
    kxcore::settings::update(&json!({ "paths": { "company_dir": firma.display().to_string() } })).unwrap();

    for t in [switch(), block(), card()] {
        let draft = editor::new_type(&t.maker, &t.typ, &t.name).unwrap();
        editor::save_type(None, DeviceType { meta: draft.meta, ..t }, true).unwrap();
    }
    let w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (p, w)
}

#[test]
fn an_auxiliary_block_shows_its_contacts_under_the_switch_and_a_third_is_refused() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (_p, mut w) = open("addon");
    let q1 = symbol(&w, 101, "-101Q1");
    w.select_ids(101, [q1]);
    assert!(exec_arg(&mut w, "dev.type", Some("typ=QS40")).ok);
    assert!(views(&mut w, 101, q1).conns.iter().all(|c| c.name != "13"));

    w.select_ids(101, [q1]);
    let r = exec_arg(&mut w, "dev.addon", Some("HN11"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(r.message, "-101Q1: Anbau HN11 gesetzt (13, 14).");
    let v = views(&mut w, 101, q1);
    let thirteen = v.conns.iter().find(|c| c.name == "13").expect("13 of the block under -101Q1");
    assert_eq!((thirteen.option.as_str(), thirteen.role), ("Anbau HN11", "Kontakt Wurzel"));
    assert!(v.options.is_empty(), "an add-on is no option to choose: {:?}", v.options);

    w.select_ids(101, [q1]);
    assert!(exec_arg(&mut w, "dev.addon", Some("HN11")).ok);
    w.select_ids(101, [q1]);
    let r = exec_arg(&mut w, "dev.addon", Some("HN11"));
    assert!(!r.ok);
    assert_eq!(r.message, "-101Q1: QS40: Platz „seitlich“ ist voll (2 von 2).");

    // each add-on is one undo step
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(views(&mut w, 101, q1).conns.iter().all(|c| c.name != "13"));

    // a device without places takes no add-on
    let m2 = symbol(&w, 102, "-102M2");
    w.select_ids(102, [m2]);
    let r = exec_arg(&mut w, "dev.addon", Some("HN11"));
    assert!(!r.ok && r.message.contains("Gerätetyp"), "{}", r.message);
}

#[test]
fn a_card_in_a_slot_the_carrier_lacks_is_said_and_found() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (_p, mut w) = open("seat");
    let r2 = symbol(&w, 104, "-104R2");
    w.select_ids(104, [r2]);
    assert!(exec_arg(&mut w, "dev.type", Some("typ=EA8")).ok);
    w.select_ids(104, [r2]);
    let r = exec_arg(&mut w, "dev.seat", Some("-103A2 99"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(r.message, "-104R2 steckt in Steckplatz 99 von -103A2. Achtung: -104R2 steckt in Steckplatz 99 von -103A2, den hat PCD2.M4560 nicht.");
    let found = w.doc.device_check().unwrap();
    let f = found.items.iter().find(|f| f.rule == "Steckplatz").unwrap_or_else(|| panic!("{:?}", found.items));
    assert_eq!((f.severity, f.page), ("fehler", 104));

    // slot 0 exists: nothing to find
    w.select_ids(104, [r2]);
    let r = exec_arg(&mut w, "dev.seat", Some("geraet=-103A2;platz=0"));
    assert_eq!(r.message, "-104R2 steckt in Steckplatz 0 von -103A2.");
    assert!(w.doc.device_check().unwrap().items.iter().all(|f| f.rule != "Steckplatz"));
    w.select_ids(104, [r2]);
    assert_eq!(exec_arg(&mut w, "dev.seat", Some("weg")).message, "-104R2 steckt in keinem Steckplatz mehr.");
}

#[test]
fn the_edited_cpu_supplies_the_budget_for_the_wiring_check() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (_p, mut w) = open("cpu-editor");
    let mut cpu = editor::new_type("Muster", "PCD2.M4560", "CPU").unwrap();
    cpu.slots.push(SlotDef { name: "0".into(), takes: vec!["E/A".into()] });
    cpu.budgets.push(BusAmount { bus: "+5V".into(), ma: 40 });
    cpu.plugs.push(Plug { name: "X1".into(), typ: "A".into(), poles: 3, coding: "red".into(), mate: "B".into() });
    let draft: DeviceType = serde_json::from_value(serde_json::to_value(&cpu).unwrap()).unwrap();
    editor::save_type(None, draft, true).unwrap();
    let saved = editor::load_type(None, &cpu.meta.id).unwrap();
    assert_eq!(saved.plugs, cpu.plugs);
    let card = symbol(&w, 104, "-104R2");
    w.select_ids(104, [card]);
    assert!(exec_arg(&mut w, "dev.type", Some("typ=EA8")).ok);
    w.select_ids(104, [card]);
    let seat = exec_arg(&mut w, "dev.seat", Some("-103A2 0"));
    assert!(seat.ok && seat.message.contains("40 mA") && seat.message.contains("50 mA"), "{}", seat.message);
    assert!(w.doc.device_check().unwrap().items.iter().any(|f| f.rule == "Steckplatz"));
}
