//! A plant is made from a plant type, and its data points follow from the aggregate types and the connection.

use kxcatalog::{AggregateType, Catalog, Channel, Condition, DatapointTemplate, DeviceProfile, Function, Meta, ParamDef, PlantType, Product, ProfileValue, TypeAggregate};
use kxproject::derive::{DeriveRules, MissingKind, NewPlant};
use kxproject::*;
use std::collections::BTreeMap;
use std::path::Path;

fn param(key: &str, label: &str, default: Option<&str>, choices: &[&str]) -> ParamDef {
    ParamDef { key: key.into(), label: label.into(), unit: String::new(), default: default.map(String::from), choices: choices.iter().map(|c| c.to_string()).collect() }
}

fn point(function: Function, channel: Channel, text: &str, key: &str) -> DatapointTemplate {
    DatapointTemplate { function, channel, text: text.into(), required: true, when: None, key: key.into(), signal: String::new() }
}

fn aggregate_type(code: &str, name: &str, params: Vec<ParamDef>, datapoints: Vec<DatapointTemplate>) -> AggregateType {
    AggregateType {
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
    }
}

/// A catalog with a mixed heating circuit: a pump that is wired or a Modbus drive, a mixing valve, two sensors.
pub(super) fn catalog() -> Catalog {
    let mut c = Catalog::open(Path::new("no such catalog folder"));
    let mut speed = point(Function::Y, Channel::Ao, "Drehzahl", "speed");
    speed.when = Some(Condition { param: "drive".into(), equals: vec!["fu".into()] });
    c.types = vec![
        aggregate_type(
            "PU",
            "Umwälzpumpe",
            vec![param("drive", "Antrieb", Some("direkt"), &["direkt", "fu"]), param("power_kw", "Leistung", None, &[]), param("voltage_v", "Spannung", Some("400"), &["230", "400"])],
            vec![point(Function::S, Channel::Do, "Pumpe ein", "start"), point(Function::R, Channel::Di, "Pumpe läuft", "run"), point(Function::A, Channel::Di, "Pumpe Störung", "fault"), speed],
        ),
        aggregate_type("MV", "Mischventil", vec![], vec![point(Function::Y, Channel::Ao, "Ventil Stellsignal", ""), point(Function::X, Channel::Ai, "Ventil Stellung", "")]),
        aggregate_type("TF", "Vorlauffühler", vec![], vec![DatapointTemplate { signal: "Pt1000".into(), ..point(Function::X, Channel::Ai, "Vorlauftemperatur", "") }]),
    ];
    c.products = vec![
        Product {
            meta: Meta::new("prod.pump-modbus"),
            maker: "Wilo".into(),
            typ: "Stratos Modbus".into(),
            aggregate_type: "aggr.pu".into(),
            article_no: "PU-MB".into(),
            profile: "prof.pump".into(),
            ..Default::default()
        },
        Product { meta: Meta::new("prod.pump"), maker: "Wilo".into(), typ: "Stratos".into(), aggregate_type: "aggr.pu".into(), article_no: "PU-STD".into(), ..Default::default() },
    ];
    c.profiles = vec![DeviceProfile {
        meta: Meta::new("prof.pump"),
        name: "Pumpe Modbus".into(),
        bus: "modbus-rtu".into(),
        values: vec![
            ProfileValue { key: "start".into(), function: Function::S, text: "Ein/Aus".into(), address: "40001".into(), data_type: "uint16".into(), scale: String::new() },
            ProfileValue { key: "run".into(), function: Function::R, text: "Läuft".into(), address: "30001".into(), data_type: "uint16".into(), scale: String::new() },
            ProfileValue { key: "fault".into(), function: Function::A, text: "Störung".into(), address: "30002".into(), data_type: "uint16".into(), scale: String::new() },
        ],
        supply_ma: 0,
        note: String::new(),
    }];
    c.plant_types = vec![PlantType {
        meta: Meta::new("plant.heating-mixed"),
        name: "Heizgruppe gemischt".into(),
        trades: vec!["H".into()],
        options: vec![param("pump", "Pumpenanbindung", Some("wired"), &["wired", "bus"]), param("drive", "Antrieb der Pumpe", Some("direkt"), &["direkt", "fu"])],
        aggregates: vec![
            TypeAggregate {
                interface: None,
                code: "PU".into(),
                name: "Umwälzpumpe".into(),
                aggregate_type: "aggr.pu".into(),
                count: 1,
                params: BTreeMap::new(),
                from_options: [("drive".to_string(), "drive".to_string())].into(),
                article: "PU-STD".into(),
                bus_article: "PU-MB".into(),
                connection_option: Some("pump".into()),
                when: None,
            },
            TypeAggregate {
                interface: None,
                code: "MV".into(),
                name: String::new(),
                aggregate_type: "aggr.mv".into(),
                count: 1,
                params: BTreeMap::new(),
                from_options: BTreeMap::new(),
                article: String::new(),
                bus_article: String::new(),
                connection_option: None,
                when: None,
            },
            TypeAggregate {
                interface: None,
                code: "TF".into(),
                name: String::new(),
                aggregate_type: "aggr.tf".into(),
                count: 1,
                params: BTreeMap::new(),
                from_options: BTreeMap::new(),
                article: String::new(),
                bus_article: String::new(),
                connection_option: None,
                when: None,
            },
        ],
        note: String::new(),
    }];
    c
}

pub(super) fn options(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
    kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn points_of(p: &Project, code: &str) -> Vec<DataPoint> {
    let plant = p.plant_of(code, None).unwrap();
    let mut v: Vec<DataPoint> = p.objects().data_points.iter().filter(|(_, d)| d.plant == plant).map(|(_, d)| d.clone()).collect();
    v.sort_by(|a, b| (a.aggregate.as_str(), a.code()).cmp(&(b.aggregate.as_str(), b.code())));
    v
}

#[test]
fn a_plant_with_a_wired_pump_gets_every_point_on_its_own_channel() {
    let mut p = Project::new();
    let (made, deltas) = p.make_plant(&catalog(), &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H20", name: "", options: &BTreeMap::new() }, &DeriveRules::default()).unwrap();
    assert_eq!(made.aggregates, 3);
    assert!(!deltas.is_empty());
    invariants::check(&p).unwrap();
    let plant = p.objects().plants.get(made.plant).unwrap();
    assert_eq!((plant.name.as_str(), plant.plant_type.as_str()), ("Heizgruppe gemischt", "plant.heating-mixed"));
    assert_eq!(plant.options.get("pump").map(String::as_str), Some("wired"));

    let points = points_of(&p, "H20");
    let names: Vec<String> = points.iter().map(|d| format!("{}.{} {}", d.aggregate, d.code(), d.io.code())).collect();
    assert_eq!(names, ["MV001.X01 AI", "MV001.Y01 AO", "PU001.A01 DI", "PU001.R01 DI", "PU001.S01 DO", "TF001.X01 AI"]);
    assert!(points.iter().all(|d| d.device.is_none()), "nothing is on a bus");
    assert_eq!(points.iter().find(|d| d.aggregate == "TF001").unwrap().signal, "Pt1000");
    assert!(p.objects().bus_devices.iter().next().is_none());
}

#[test]
fn a_plant_with_a_modbus_pump_takes_the_pump_points_from_the_device_profile() {
    let mut p = Project::new();
    let (made, _) = p
        .make_plant(
            &catalog(),
            &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H21", name: "", options: &options(&[("pump", "bus"), ("drive", "fu")]) },
            &DeriveRules::default(),
        )
        .unwrap();
    invariants::check(&p).unwrap();

    let points = points_of(&p, "H21");
    let pump: Vec<String> = points.iter().filter(|d| d.aggregate == "PU001").map(|d| format!("{} {} {}", d.code(), d.io.code(), d.address)).collect();
    // the speed has no value in the profile, so it stays on its analog output
    assert_eq!(pump, ["A01 BUS 30002", "R01 BUS 30001", "S01 BUS 40001", "Y01 AO "]);
    let device = p.objects().bus_devices.iter().next().unwrap().1.clone();
    assert_eq!((device.profile.as_str(), device.article.as_str()), ("prof.pump", "PU-MB"));
    assert!(points.iter().filter(|d| d.io == IoKind::Bus).all(|d| d.device.is_some()));
    // the valve and the sensor are wired as before
    assert!(points.iter().filter(|d| d.aggregate != "PU001").all(|d| d.io != IoKind::Bus));
    assert_eq!(p.objects().aggregates.iter().find(|(_, a)| a.plant == made.plant && a.code == "PU").unwrap().1.connection, Connection::Bus);
}

#[test]
fn every_missing_value_is_listed_and_nothing_is_guessed() {
    let mut p = Project::new();
    let (made, _) =
        p.make_plant(&catalog(), &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H21", name: "", options: &options(&[("pump", "bus")]) }, &DeriveRules::default()).unwrap();
    let missing = p.missing(&catalog(), made.plant);
    let kinds = |k: MissingKind| missing.iter().filter(|m| m.kind == k).count();
    // no station; the pump has no power; the valve and the sensor have no article; the device has no segment and no address
    assert_eq!(kinds(MissingKind::Station), 1, "{missing:#?}");
    assert!(missing.iter().any(|m| m.kind == MissingKind::Parameter && m.text.contains("PU001") && m.text.contains("Leistung")));
    assert_eq!(kinds(MissingKind::Article), 2, "the valve and the sensor: {missing:#?}");
    assert!(missing.iter().any(|m| m.kind == MissingKind::Bus && m.text.contains("Bussegment")));
    assert!(missing.iter().any(|m| m.kind == MissingKind::Address && m.text.contains("Busadresse")));
    assert_eq!(kinds(MissingKind::Point), 0, "every expected point is derived");
    assert_eq!(kinds(MissingKind::Profile), 0, "the article names its profile");

    // a point the project lost is listed, deriving brings it back
    let lost = p.objects().data_points.iter().find(|(_, d)| d.aggregate == "TF001").map(|(i, _)| i).unwrap();
    p.apply(&Edit::Remove(ObjectId::DataPoint(lost))).unwrap();
    assert!(p.missing(&catalog(), made.plant).iter().any(|m| m.kind == MissingKind::Point && m.text.contains("TF001") && m.text.contains("Vorlauftemperatur")));
    let again = p.derive_plant(&catalog(), made.plant, &DeriveRules::default()).unwrap();
    assert_eq!(again.points, 1);
    assert_eq!(p.derive_plant(&catalog(), made.plant, &DeriveRules::default()).unwrap().message(), "Nichts abzuleiten: alles ist schon da.");
}

#[test]
fn the_consumer_follows_from_power_voltage_and_drive() {
    let mut p = Project::new();
    let (made, _) =
        p.make_plant(&catalog(), &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H22", name: "", options: &options(&[("drive", "fu")]) }, &DeriveRules::default()).unwrap();
    assert!(p.objects().consumers.iter().next().is_none(), "no power, no consumer");
    let (id, mut a) = p.objects().aggregates.iter().find(|(_, a)| a.plant == made.plant && a.code == "PU").map(|(i, a)| (i, a.clone())).unwrap();
    a.params.insert("power_kw".into(), "0,75".into());
    p.apply(&Edit::Set(ObjectId::Aggregate(id), Object::Aggregate(a))).unwrap();
    let derived = p.derive_plant(&catalog(), made.plant, &DeriveRules::default()).unwrap();
    assert_eq!(derived.consumers, 1);
    let c = p.objects().consumers.iter().next().unwrap().1.clone();
    assert_eq!((c.power_kw, c.start, c.voltage.map(|v| v.volts)), (Some(0.75), StartKind::Converter, Some(400.0)));
    assert!(p.missing(&catalog(), made.plant).iter().any(|m| m.kind == MissingKind::Consumer && m.text.contains("Schutz")));
}

#[test]
fn bacnet_instances_count_up_per_object_type_when_the_company_wants_them() {
    let mut p = Project::new();
    let rules = DeriveRules { bacnet_first: Some(100) };
    p.make_plant(&catalog(), &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H23", name: "", options: &BTreeMap::new() }, &rules).unwrap();
    p.make_plant(&catalog(), &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H24", name: "", options: &BTreeMap::new() }, &rules).unwrap();
    let mut seen: Vec<(String, u32)> = p.objects().data_points.iter().map(|(_, d)| (d.bacnet.code().to_string(), d.bacnet_instance)).collect();
    seen.sort();
    let bi: Vec<u32> = seen.iter().filter(|(o, _)| o == "BI").map(|(_, n)| *n).collect();
    assert_eq!(bi, (100..104).collect::<Vec<_>>(), "two plants with two binary inputs each: {seen:?}");
    assert!(seen.iter().all(|(_, n)| *n >= 100));
    // without the rule nothing is given
    let mut q = Project::new();
    q.make_plant(&catalog(), &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H25", name: "", options: &BTreeMap::new() }, &DeriveRules::default()).unwrap();
    assert!(q.objects().data_points.iter().all(|(_, d)| d.bacnet == BacnetObject::None && d.bacnet_instance == 0));
}

#[test]
fn a_plant_that_cannot_be_made_leaves_the_project_as_it_was() {
    let mut p = Project::new();
    p.make_plant(&catalog(), &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H20", name: "", options: &BTreeMap::new() }, &DeriveRules::default()).unwrap();
    let before = p.clone();
    assert!(
        p.make_plant(&catalog(), &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H20", name: "", options: &BTreeMap::new() }, &DeriveRules::default()).is_err(),
        "the code is taken"
    );
    assert!(p
        .make_plant(&catalog(), &NewPlant { schematic: None, plant_type: "plant.nothing", code: "H30", name: "", options: &BTreeMap::new() }, &DeriveRules::default())
        .unwrap_err()
        .contains("gibt es im Katalog nicht"));
    assert!(p
        .make_plant(&catalog(), &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H31", name: "", options: &options(&[("pump", "mp-bus")]) }, &DeriveRules::default())
        .unwrap_err()
        .contains("nicht möglich"));
    assert_eq!(p, before);
}

#[test]
fn a_new_supplier_keeps_the_pump_and_suggests_a_released_successor() {
    let mut source = catalog();
    let pump = source.products.iter_mut().find(|p| p.article_no == "PU-MB").unwrap();
    pump.gtin = "00123456789012".into();
    let mut project = Project::new();
    let (made, _) =
        project.make_plant(&source, &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H21", name: "", options: &options(&[("pump", "bus")]) }, &DeriveRules::default()).unwrap();
    let pump = source.products.iter_mut().find(|p| p.article_no == "PU-MB").unwrap();
    pump.meta.id = "replacement-source".into();
    pump.article_no = "OTHER".into();
    pump.meta.status = kxcatalog::Status::Deprecated;
    pump.meta.successor = Some("prod.pump".into());
    source.products.iter_mut().find(|p| p.meta.id == "prod.pump").unwrap().meta.status = kxcatalog::Status::Released;
    let findings = project.missing(&source, made.plant);
    assert!(findings.iter().any(|m| m.kind == MissingKind::Article && m.text.contains("PU-STD") && m.text.contains("PU-MB")), "{findings:#?}");
}

#[test]
fn editing_and_importing_a_pump_rebinds_the_article_before_commit() {
    let mut source = catalog();
    for p in &mut source.products {
        p.order_number = p.article_no.clone();
        p.maker = "Maker".into();
    }
    let mut project = Project::new();
    project.make_plant(&source, &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H21", name: "", options: &options(&[("pump", "bus")]) }, &DeriveRules::default()).unwrap();
    let id = project.objects().aggregates.iter().find(|(_, a)| a.article == "PU-MB").unwrap().0;
    let cell = table::Cell { object: id.into(), key: "article".into(), text: "PU-STD".into() };
    project.set_cells_with_articles(None, &[cell], Some(&source)).unwrap();
    assert_eq!(project.objects().aggregates.get(id).unwrap().article_key.order_number, "PU-STD");
    let row = table::Input { id: Some(id.into()), cells: vec![("article".into(), "PU-MB".into())] };
    project.upsert_rows_with_articles(None, ObjectKind::Aggregate, &[row], Some(&source)).unwrap();
    assert_eq!(project.objects().aggregates.get(id).unwrap().article_key.order_number, "PU-MB");
}

#[test]
fn function_text_tracks_the_pump_and_preserves_authored_paragraphs() {
    use kxproject::functions::{Block, Function, Kind, Override};
    let cat = catalog();
    let mut p = Project::new();
    let (made, _) = p.make_plant(&cat, &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H20", name: "", options: &BTreeMap::new() }, &DeriveRules::default()).unwrap();
    let mut plant = p.objects().plants.get(made.plant).unwrap().clone();
    let point = p.objects().data_points.iter().next().unwrap().0;
    plant.description.functions.push(Function { kind: Kind::Setpoint, key: "supply".into(), value: "45".into(), point: Some(point), ..Default::default() });
    let set = |p: &mut Project, x: &Plant| p.apply(&Edit::Set(made.plant.into(), Object::Plant(x.clone()))).unwrap();
    set(&mut p, &plant);
    let blocks = [Block {
        key: "heat".into(),
        title: "Heizgruppe Pumpe".into(),
        role: "pump".into(),
        text: "{{plant.name}} {{aggregate.tag}} {{function.supply.value}}".into(),
        version: 1,
        ..Default::default()
    }];
    let first = p.chapters(&cat, &[], &blocks).remove(0);
    let para = &first.paragraphs[0];
    assert!(para.text.contains("Heizgruppe gemischt PU") && para.text.ends_with("45"), "{}", para.text);
    plant.description.edits.insert(para.key.clone(), Override { text: "Handtext".into(), original: para.generated.clone(), version: 1 });
    plant.description.functions[0].value = "50".into();
    plant.description.functions.push(Function { key: "frost".into(), kind: Kind::Alarm, ..Default::default() });
    plant.description.chapter = "{{plant.unknown}}".into();
    set(&mut p, &plant);
    let changed = p.chapters(&cat, &[], &blocks).remove(0);
    let own = &changed.paragraphs[0];
    assert!(own.stale && own.generated.ends_with("50"));
    assert_eq!(own.text, "Handtext");
    for fault in ["Priorität", "gültigen Datenpunkt", "plant.unknown", "ohne Funktion"] {
        assert!(changed.findings.iter().any(|s| s.contains(fault)), "{fault}: {:?}", changed.findings);
    }
    let (copy, _) = p.copy_plant(made.plant, "H21", "").unwrap();
    let copied = &p.objects().plants.get(copy).unwrap().description;
    let new_point = copied.functions[0].point.unwrap();
    assert_eq!(p.objects().data_points.get(new_point).unwrap().plant, copy);
    assert_eq!(p.chapters(&cat, &[], &blocks)[1].paragraphs[0].text, "Handtext");
}

#[test]
fn explicit_pump_replaces_automatic_pump_and_copy_requires_rebinding() {
    use kxproject::functions::{Block, DeviceRole};
    let cat = catalog();
    let mut p = Project::new();
    let (made, _) = p.make_plant(&cat, &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H20", name: "", options: &BTreeMap::new() }, &DeriveRules::default()).unwrap();
    let mut plant = p.objects().plants.get(made.plant).unwrap().clone();
    plant.description.devices.push(DeviceRole { role: "pump".into(), tag: "-M1".into() });
    p.apply(&Edit::Set(made.plant.into(), Object::Plant(plant))).unwrap();
    let block = Block { key: "p".into(), role: "pump".into(), text: "{{aggregate.tag}} {{role.pump.tag}}".into(), ..Default::default() };
    let (copy, _) = p.copy_plant(made.plant, "H21", "").unwrap();
    assert!(p.objects().plants.get(copy).unwrap().description.devices[0].tag.is_empty());
    let chapters = p.chapters(&cat, &[], &[block]);
    assert_eq!(chapters[0].paragraphs.len(), 1);
    assert_eq!(chapters[0].paragraphs[0].text, "-M1 -M1");
    assert_eq!(chapters[0].paragraphs[0].tags, ["-M1"]);
    assert!(!chapters[1].findings.is_empty());
}
