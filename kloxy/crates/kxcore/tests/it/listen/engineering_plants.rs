//! A plant is made from a plant type of the company catalog in the sample project: its data points follow from the
//! aggregate types and the connection, what is missing is listed, and each change is one undo step.

use kxcatalog::{AggregateType, Author, Catalog, Channel, DatapointTemplate, DeviceProfile, Function, Meta, ParamDef, PlantType, Product, ProfileValue, TypeAggregate};
use kxcore::engineering_plants::NewPlantIn;
use kxcore::{exec, Workspace};
use kxproject::derive::MissingKind;
use kxproject::{IoKind, Project};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn point(function: Function, channel: Channel, text: &str, key: &str) -> DatapointTemplate {
    DatapointTemplate { function, channel, text: text.into(), required: true, when: None, key: key.into(), signal: String::new() }
}

pub(crate) fn write_catalog(dir: &std::path::Path) {
    write_pump_catalog(dir, false);
}
pub(super) fn write_pump_catalog(dir: &std::path::Path, rated: bool) {
    let who = Author("Test".into());
    let mut c = Catalog::open(dir);
    let option = |key: &str, default: &str, choices: &[&str]| ParamDef {
        key: key.into(),
        label: key.into(),
        unit: String::new(),
        default: Some(default.into()),
        choices: choices.iter().map(|c| c.to_string()).collect(),
    };
    let ty = |code: &str, name: &str, params: Vec<ParamDef>, datapoints| AggregateType {
        meta: Meta::new(&format!("aggr.{}", code.to_lowercase())),
        code: code.into(),
        name: name.into(),
        trades: vec![],
        category: String::new(),
        symbol: None,
        electrical: None,
        params,
        datapoints,
        note: String::new(),
    };
    c.save_type(
        ty("PU", "Umwälzpumpe", {
 let mut params=vec![option("power_kw", "1", &[])];
 if rated {
 params.push(option("voltage_v","400",&[]));
 params.push(option("equipment_table",r#"[{"min_kw":0,"max_kw":1,"voltage_v":400,"start":"direct","protection":"F1","switching":"K1","cable":"W1"},{"min_kw":1,"max_kw":3,"voltage_v":400,"start":"direct","protection":"F2","switching":"K2","cable":"W2"}]"#,&[]));
 }
 params
}, vec![point(Function::S, Channel::Do, "Pumpe ein", "start"), point(Function::R, Channel::Di, "Pumpe läuft", "run")]),
        None,
        &who,
        "",
    )
    .unwrap();
    c.save_type(ty("TF", "Vorlauffühler", vec![], vec![point(Function::X, Channel::Ai, "Vorlauftemperatur", "")]), None, &who, "").unwrap();
    c.save_product(
        Product {
            meta: Meta::new("prod.pump-modbus"),
            maker: "Wilo".into(),
            typ: "Stratos Modbus".into(),
            aggregate_type: "aggr.pu".into(),
            article_no: "PU-MB".into(),
            profile: "prof.pump".into(),
            ..Default::default()
        },
        None,
        &who,
        "",
    )
    .unwrap();
    c.save_device_profile(
        DeviceProfile {
            meta: Meta::new("prof.pump"),
            name: "Pumpe Modbus".into(),
            bus: "modbus-rtu".into(),
            values: vec![
                ProfileValue { key: "start".into(), function: Function::S, text: "Ein".into(), address: "40001".into(), data_type: String::new(), scale: String::new() },
                ProfileValue { key: "run".into(), function: Function::R, text: "Läuft".into(), address: "30001".into(), data_type: String::new(), scale: String::new() },
            ],
            supply_ma: 0,
            note: String::new(),
        },
        None,
        &who,
        "",
    )
    .unwrap();
    let agg = |code: &str, ty: &str, bus_article: &str| TypeAggregate {
        interface: None,
        code: code.into(),
        name: String::new(),
        aggregate_type: ty.into(),
        count: 1,
        params: BTreeMap::new(),
        from_options: BTreeMap::new(),
        article: String::new(),
        bus_article: bus_article.into(),
        connection_option: (code == "PU").then(|| "pump".to_string()),
        when: None,
    };
    c.save_plant_type(
        PlantType {
            meta: Meta::new("plant.heating"),
            name: "Heizgruppe gemischt".into(),
            trades: vec![],
            options: vec![option("pump", "wired", &["wired", "bus"])],
            aggregates: vec![agg("PU", "aggr.pu", "PU-MB"), agg("TF", "aggr.tf", "")],
            note: String::new(),
        },
        None,
        &who,
        "",
    )
    .unwrap();
}

/// A working copy of the sample in a project with the plant type of `write_catalog`; hold all four.
pub(crate) fn open(tag: &str) -> (kxtest::Projekt, Workspace, PathBuf, kxcore::projdata::CompanyDirHere) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    write_catalog(&p.firma().join("Katalog"));
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    assert!(w.project_create().ok);
    assert!(exec(&mut w, "proj.aggregates.take").ok);
    let file = p.path().with_extension("kxp");
    (p, w, file, firm)
}

pub(super) fn new_plant(code: &str, pump: &str) -> NewPlantIn {
    NewPlantIn { plant_type: "plant.heating".into(), code: code.into(), name: String::new(), options: [("pump".to_string(), pump.to_string())].into() }
}

fn points(file: &std::path::Path, plant: &str) -> Vec<String> {
    let p = Project::read(file).unwrap();
    let id = p.plant_of(plant, None).unwrap();
    let mut v: Vec<String> =
        p.objects().data_points.iter().filter(|(_, d)| d.plant == id).map(|(_, d)| format!("{}.{} {} {}", d.aggregate, d.code(), d.io.code(), d.address).trim().to_string()).collect();
    v.sort();
    v
}

#[test]
fn the_plant_types_of_the_catalog_are_offered_with_their_options() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, w, _file, _firm) = open("plants-types");
    let types = w.doc.engineering_plant_types();
    assert_eq!(types.len(), 1);
    assert_eq!(types[0].name, "Heizgruppe gemischt");
    assert_eq!((types[0].options[0].key.as_str(), types[0].options[0].choices.clone(), types[0].options[0].default.as_str()), ("pump", vec!["wired".to_string(), "bus".to_string()], "wired"));
    assert_eq!(types[0].aggregates, ["PU Umwälzpumpe", "TF Vorlauffühler"]);
}

#[test]
fn a_plant_is_made_once_wired_and_once_on_a_bus_each_in_one_undo_step() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, file, _firm) = open("plants-make");
    let before = std::fs::read(&file).unwrap();

    let (wired, message) = w.doc.engineering_plant_make(&new_plant("H20", "wired")).unwrap();
    assert!(message.contains("Heizgruppe gemischt") && message.contains("2 Aggregate") && message.contains("3 Datenpunkte"), "{message}");
    assert_eq!(points(&file, "H20"), ["PU001.R01 DI", "PU001.S01 DO", "TF001.X01 AI"]);
    let (bus, _) = w.doc.engineering_plant_make(&new_plant("H21", "bus")).unwrap();
    assert_eq!(points(&file, "H21"), ["PU001.R01 BUS 30001", "PU001.S01 BUS 40001", "TF001.X01 AI"]);
    assert_ne!(wired, bus);
    let held = Project::read(&file).unwrap();
    assert_eq!(held.objects().bus_devices.iter().count(), 1, "only the bus pump has a device");
    assert!(held.objects().data_points.iter().filter(|(_, d)| d.io == IoKind::Bus).all(|(_, d)| d.device.is_some()));

    assert!(w.undo());
    assert!(held.plant_of("H21", None).is_some() && Project::read(&file).unwrap().plant_of("H21", None).is_none(), "one undo takes the whole plant back");
    assert!(w.undo());
    assert_eq!(Project::read(&file).unwrap().objects().plants.iter().count(), held.objects().plants.iter().count() - 2);
    assert!(Project::read(&file).unwrap().plant_of("H20", None).is_none());
    let _ = before;
}

#[test]
fn what_is_missing_is_listed_and_deriving_again_changes_nothing() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, file, _firm) = open("plants-missing");
    let (plant, _) = w.doc.engineering_plant_make(&new_plant("H22", "bus")).unwrap();
    let missing = w.doc.engineering_missing(plant).unwrap();
    assert!(missing.iter().any(|m| m.kind == MissingKind::Station), "{missing:#?}");
    assert!(missing.iter().any(|m| m.kind == MissingKind::Address && m.text.contains("Busadresse")));
    assert!(missing.iter().any(|m| m.kind == MissingKind::Bus && m.text.contains("Bussegment")));
    assert!(missing.iter().any(|m| m.kind == MissingKind::Article && m.text.starts_with("TF001")), "the sensor has no article");

    let bytes = std::fs::read(&file).unwrap();
    assert_eq!(w.doc.engineering_plant_derive(plant).unwrap(), "Nichts abzuleiten: alles ist schon da.");
    assert_eq!(std::fs::read(&file).unwrap(), bytes, "nothing derived, nothing written");
    assert!(w.doc.engineering_missing(kxproject::ObjectId::from_code("space:1").unwrap()).is_err());

    // a plant that exists, a type that does not
    let e = w.doc.engineering_plant_make(&NewPlantIn { plant_type: "plant.nope".into(), code: "H23".into(), name: String::new(), options: BTreeMap::new() }).unwrap_err();
    assert!(e.contains("gibt es im Katalog nicht"), "{e}");
    assert!(w.doc.engineering_plant_make(&new_plant("H22", "wired")).is_err(), "the code is taken");
}

#[test]
fn the_company_can_have_bacnet_objects_derived_from_a_first_instance() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, file, _firm) = open("plants-bacnet");
    let r = w.setting_set("generation.bacnet_first", kxcore::settings::Scope::Project, Some(serde_json::json!(1000)), "");
    assert!(r.ok, "{}", r.message);
    w.doc.engineering_plant_make(&new_plant("H24", "wired")).unwrap();
    let p = Project::read(&file).unwrap();
    let mut seen: Vec<(String, u32)> = p.objects().data_points.iter().map(|(_, d)| (d.bacnet.code().to_string(), d.bacnet_instance)).filter(|(o, _)| o != "none").collect();
    seen.sort();
    assert_eq!(seen, [("AI".to_string(), 1000), ("BI".to_string(), 1000), ("BO".to_string(), 1000)]);
}

#[test]
fn delivery_field_correction_requires_retest_and_preserves_both_issues() {
    use kxcore::engineering_tables::CellIn;
    use kxproject::commissioning::{Protocol, ResultRow, State};
    let _settings = kxcore::settings::SettingsHere::enter();
    let (_project, mut w, file, _firm) = open("ga-retest");
    let (plant, _) = w.doc.engineering_plant_make(&new_plant("H30", "wired")).unwrap();
    let kxproject::ObjectId::Plant(id) = plant else { panic!("expected plant") };
    let point = w.doc.project.as_ref().unwrap().project.objects().data_points.iter().find(|(_, p)| p.plant == id).unwrap().0;
    let key = format!("dp-{}", point.as_u32());
    let pass = |w: &mut Workspace, current: Protocol, actual: &str| {
        let mut returned = current.clone();
        for t in &mut returned.tests {
            if t.result.state == State::Open {
                t.result = ResultRow { state: State::Passed, actual: actual.into(), tester: "Review".into(), date: "2026-12-18".into(), note: String::new() };
            }
        }
        let saved = w.ga_save(current, returned);
        assert!(saved.ok, "{}", saved.message);
    };
    let initial = w.ga_board(id).unwrap().protocol;
    pass(&mut w, initial, "Messung A");
    let first = w.ga_board(id).unwrap().protocol;
    let temp = kxtest::Temp::new("ga-retest");
    let path = temp.path().join("issue.zip");
    let root = file.with_extension("as-built").join(id.as_u32().to_string());
    let archived = |bytes: &[u8]| root.join(kxdocs::versions::digest(bytes)).join("As-built.zip");
    w.ga_export(id, "built", &path).unwrap();
    let a = std::fs::read(&path).unwrap();
    assert_eq!(std::fs::read(archived(&a)).unwrap(), a);
    w.ga_export(id, "built", &path).unwrap();
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
    assert!(w.ga_export(id, "hmi", &archived(&a)).is_err());
    w.doc.engineering_cells_set(vec![CellIn { object: point.into(), key: "text".into(), text: "Messstelle korrigiert".into() }]).unwrap();
    let changed = w.ga_board(id).unwrap().protocol;
    let pending = changed.tests.iter().find(|t| t.id == key).unwrap();
    assert!(pending.outdated);
    assert_eq!(pending.result, ResultRow::default());
    assert!(!w.ga_save(changed.clone(), first).ok);
    assert!(w.ga_export(id, "built", &path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), a);
    pass(&mut w, changed, "Messung B");
    w.ga_export(id, "built", &path).unwrap();
    let b = std::fs::read(&path).unwrap();
    assert_ne!(a, b);
    assert_eq!(std::fs::read(archived(&a)).unwrap(), a);
    assert_eq!(std::fs::read(archived(&b)).unwrap(), b);
    let zip = kxcatalog::zip::Archive::open(&b, "zip").unwrap();
    let protocol = zip.text("pruefprotokoll.json").unwrap().unwrap();
    assert!(protocol.contains("Messung B"));
    let issue: serde_json::Value = serde_json::from_str(&zip.text("Ausgabe.json").unwrap().unwrap()).unwrap();
    assert_eq!(issue["protocol_digest"], kxdocs::versions::digest(protocol.as_bytes()));
    std::fs::write(archived(&b), b"damaged").unwrap();
    assert!(w.ga_export(id, "built", &path).is_err());
    assert_eq!(std::fs::read(archived(&b)).unwrap(), b"damaged");
}

#[test]
fn commissioning_returns_by_id_rejects_stale_results_and_exports_the_accepted_model() {
    let (_project, mut w, _file, _firm) = open("ga-protocol");
    let (plant, _) = w.doc.engineering_plant_make(&new_plant("H30", "wired")).unwrap();
    let kxproject::ObjectId::Plant(id) = plant else { panic!("expected plant") };
    let original = w.ga_board(id).unwrap().protocol;
    assert!(!original.tests.is_empty());
    let temp = kxtest::Temp::new("ga-export");
    let zip = temp.path().join("anlage.zip");
    assert!(w.ga_export(id, "built", &zip).is_err());
    let mut returned = original.clone();
    returned.tests.reverse();
    for t in &mut returned.tests {
        t.result = kxproject::commissioning::ResultRow { state: kxproject::commissioning::State::Passed, actual: "OK".into(), tester: "Test".into(), date: "2026-12-18".into(), note: String::new() };
    }
    let mut wrong = returned.clone();
    wrong.tests[0].expected.push('?');
    assert!(!w.ga_save(original.clone(), wrong).ok);
    let saved = w.ga_save(original.clone(), returned.clone());
    assert!(saved.ok, "{}", saved.message);
    let now = w.ga_board(id).unwrap().protocol;
    assert!(now.ready());
    assert!(!w.ga_save(now, returned).ok);
    w.ga_export(id, "built", &zip).unwrap();
    let bytes = std::fs::read(zip).unwrap();
    let archive = kxcatalog::zip::Archive::open(&bytes, "zip").unwrap();
    let bindings = archive.text("bindings.json").unwrap().unwrap();
    assert!(bindings.contains(&original.tests[0].id));
    assert!(bindings.contains("connections"));
    assert!(archive.text("Datenpunkte.csv").unwrap().unwrap().contains(&original.tests[0].id));
    assert!(archive.text("EDE.csv").unwrap().unwrap().contains("object-instance"));
    assert!(archive.text("EDE-offen.csv").unwrap().is_some());
    assert!(archive.text("anlage-1.svg").unwrap().unwrap().contains("<svg"));
    assert!(archive.text("pruefprotokoll.json").unwrap().unwrap().contains("passed"));
    assert!(w.undo());
    assert_eq!(w.ga_board(id).unwrap().protocol, original);
}

#[test]
fn engineering_catalog_editor_saves_checked_versions_and_drives_a_bus_plant() {
    use kxcore::catalog_edit::engineering::{check, entries};
    use kxcore::users::{Role, SignedIn, SignedInHere};
    use serde_json::json;
    let _s = kxcore::settings::SettingsHere::enter();
    let _user = SignedInHere::enter(SignedIn::named("anna", "Anna", &[Role::Draw, Role::Catalog]));
    let (_p, mut w, _file, _firm) = open("editor-bus");
    let data = entries();
    let mut profile = data["profiles"].as_array().unwrap().iter().find(|p| p["id"] == "prof.pump").unwrap().clone();
    profile["values"][0]["address"] = json!("41123");
    let entry = json!({"kind":"profile","data":profile});
    let saved = check(serde_json::from_value(entry.clone()).unwrap(), true).unwrap();
    assert_eq!(saved["errors"], false, "{saved}");
    assert!(check(serde_json::from_value(entry).unwrap(), true).is_err());
    let plant = json!({"kind":"plant","data":{"id":"plant.editor","version":0,"name":"Heizung",
        "options":[{"key":"pump","label":"Anschluss","choices":["wired","bus"],"default":"wired"}],
        "aggregates":[{"code":"PU","aggregate_type":"aggr.pu","count":1,"bus_article":"PU-MB","connection_option":"pump"}]}});
    let saved = check(serde_json::from_value(plant).unwrap(), true).unwrap();
    assert_eq!(saved["errors"], false, "{saved}");
    let mut input = new_plant("H91", "bus");
    input.plant_type = "plant.editor".into();
    w.doc.engineering_plant_make(&input).unwrap();
    assert!(w.doc.engineering_value_list(None).unwrap().iter().any(|v| v.register == "41123"));
}
