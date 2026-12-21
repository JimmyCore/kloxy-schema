//! Plant types and device profiles: saved with the catalog, read again, planned with options, checked.

use crate::common::{params, seeded, who};
use kxcatalog::{Catalog, Condition, DeviceProfile, Function, Meta, ParamDef, PlantType, ProfileValue, Severity, TypeAggregate};

fn option(key: &str, default: &str, choices: &[&str]) -> ParamDef {
    ParamDef { key: key.into(), label: key.into(), unit: String::new(), default: Some(default.into()), choices: choices.iter().map(|c| c.to_string()).collect() }
}

fn aggregate(code: &str, ty: &str) -> TypeAggregate {
    TypeAggregate {
        interface: None,
        code: code.into(),
        name: String::new(),
        aggregate_type: ty.into(),
        count: 1,
        params: Default::default(),
        from_options: Default::default(),
        article: String::new(),
        bus_article: String::new(),
        connection_option: None,
        when: None,
    }
}

fn heating() -> PlantType {
    let mut pump = aggregate("PU", "aggr.pu");
    pump.count = 2;
    pump.from_options.insert("drive".into(), "drive".into());
    pump.connection_option = Some("pump".into());
    let mut mixer = aggregate("MV", "aggr.mv");
    mixer.when = Some(Condition { param: "mixer".into(), equals: vec!["yes".into()] });
    PlantType {
        meta: Meta::new("plant.heating"),
        name: "Heizgruppe".into(),
        trades: vec!["H".into()],
        options: vec![option("pump", "wired", &["wired", "bus"]), option("drive", "direkt", &["direkt", "fu"]), option("mixer", "yes", &["yes", "no"])],
        aggregates: vec![pump, mixer],
        note: String::new(),
    }
}

#[test]
fn plant_types_and_profiles_are_saved_and_read_again() {
    let (t, mut c) = seeded("plant-types");
    c.save_plant_type(heating(), None, &who(), "neu").unwrap();
    let profile = DeviceProfile {
        meta: Meta::new("prof.pump"),
        name: "Pumpe Modbus".into(),
        bus: "modbus-rtu".into(),
        values: vec![ProfileValue { key: "run".into(), function: Function::R, text: "Läuft".into(), address: "30001".into(), data_type: "uint16".into(), scale: String::new() }],
        supply_ma: 0,
        note: String::new(),
    };
    c.save_device_profile(profile.clone(), None, &who(), "neu").unwrap();
    let again = Catalog::open(t.path());
    assert_eq!(again.plant_type("plant.heating"), Some(&heating_saved(&c)));
    assert_eq!(again.device_profile("prof.pump").unwrap().values, profile.values);
    assert_eq!(again.offered_plant_types().len(), 1);
    // a second save needs the version the editor started from
    assert!(c.save_plant_type(heating(), None, &who(), "doppelt").is_err());
}

fn heating_saved(c: &Catalog) -> PlantType {
    c.plant_type("plant.heating").unwrap().clone()
}

#[test]
fn a_plan_follows_the_options() {
    let t = heating();
    let default = t.plan(&params(&[])).unwrap();
    let tags: Vec<String> = default.iter().map(|a| format!("{}{}", a.code, a.number)).collect();
    assert_eq!(tags, ["PU001", "PU002", "MV001"], "two pumps, then the mixer; numbered per code");
    assert!(default.iter().all(|a| a.connection == "wired"));
    assert_eq!(default[0].params.get("drive").map(String::as_str), Some("direkt"));

    let bus = t.plan(&params(&[("pump", "bus"), ("drive", "fu"), ("mixer", "no")])).unwrap();
    assert_eq!(bus.len(), 2, "no mixer");
    assert!(bus.iter().all(|a| a.connection == "bus" && a.params.get("drive").map(String::as_str) == Some("fu")));

    assert!(t.plan(&params(&[("pump", "profibus")])).unwrap_err().contains("nicht möglich"));
    assert!(t.plan(&params(&[("colour", "red")])).unwrap_err().contains("keine Option"));
}

#[test]
fn the_check_finds_a_plant_type_that_cannot_work() {
    let (_t, mut c) = seeded("plant-type-check");
    let mut bad = heating();
    bad.meta.id = "plant.bad".into();
    bad.aggregates[0].aggregate_type = "aggr.gibtsnicht".into();
    bad.aggregates[1].aggregate_type = "aggr.pu".into();
    bad.aggregates[1].from_options.insert("gibtsnicht".into(), "mixer".into());
    bad.aggregates[1].connection_option = Some("drive".into());
    bad.aggregates[1].when = Some(Condition { param: "keine-option".into(), equals: vec![] });
    bad.aggregates[1].count = 0;
    bad.options.push(option("pump", "wired", &["wired"]));
    c.save_plant_type(bad, None, &who(), "").unwrap();
    let issues = c.check();
    let texts: Vec<&str> = issues.iter().filter(|i| i.id == "plant.bad" && i.severity == Severity::Error).map(|i| i.text.as_str()).collect();
    for part in [
        "Aggregattyp „aggr.gibtsnicht“ gibt es nicht",
        "ist kein Parameter von",
        "die Option «keine-option» gibt es nicht",
        "darf nur wired und bus anbieten",
        "Anzahl 0",
        "Schlüssel leer oder doppelt",
    ] {
        assert!(texts.iter().any(|t| t.contains(part)), "{part}: {texts:#?}");
    }
    assert!(issues.iter().all(|i| i.id != "plant.heating"), "a good type has no findings");
}

#[test]
fn the_check_finds_a_device_profile_that_cannot_work() {
    let (_t, mut c) = seeded("profile-check");
    let value = |key: &str, address: &str| ProfileValue { key: key.into(), function: Function::S, text: "x".into(), address: address.into(), data_type: String::new(), scale: String::new() };
    c.save_device_profile(
        DeviceProfile { meta: Meta::new("prof.bad"), name: String::new(), bus: String::new(), values: vec![value("run", ""), value("run", "1")], supply_ma: 0, note: String::new() },
        None,
        &who(),
        "",
    )
    .unwrap();
    let texts: Vec<String> = c.check().into_iter().filter(|i| i.id == "prof.bad").map(|i| i.text).collect();
    for part in ["Bezeichnung fehlt", "Busart fehlt", "Schlüssel leer oder doppelt", "Adresse im Gerät fehlt"] {
        assert!(texts.iter().any(|t| t.contains(part)), "{part}: {texts:#?}");
    }
}
