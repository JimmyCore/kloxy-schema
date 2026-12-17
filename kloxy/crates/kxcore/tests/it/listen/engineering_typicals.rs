//! The typicals of the company are read from the catalog, the company files and the program, and one is filled for an
//! aggregate of the sample project from the engineering model.

use super::engineering_plants::{new_plant, open};
use kxcatalog::{Author, Bind, Catalog, Meta, PartKind, Typical, TypicalPart};
use kxcore::engineering_typicals::TypicalSource;
use kxproject::ObjectId;
use std::collections::BTreeMap;

fn typical(id: &str, name: &str, kit: &str) -> Typical {
    let mut p = TypicalPart { key: "motor".into(), what: PartKind::Kit { name: kit.into() }, when: None, texts: BTreeMap::new(), article: String::new(), channel: None, signal: String::new() };
    p.texts.insert("tag".into(), "{aggregate.tag}".into());
    p.article = "{aggregate.article}".into();
    Typical {
        meta: Meta::new(id),
        name: name.into(),
        aliases: vec![],
        description: String::new(),
        binds: vec![Bind { aggregate_type: "aggr.pu".into(), variant: String::new() }],
        options: vec![],
        parts: vec![p],
        pipes: vec![],
        notes: vec![],
        note: String::new(),
    }
}

#[test]
fn the_catalog_comes_before_the_company_files_and_the_program() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (p, w, _file, _firm) = open("typicals-offer");
    // the program's own "Pumpe 3~" is replaced by the catalog's, the company file adds one, and a broken file is skipped
    Catalog::open(&p.firma().join("Katalog")).save_typical(typical("pumpe-katalog", "Pumpe 3~", "Heizung 3~"), None, &Author("Test".into()), "").unwrap();
    let dir = p.firma().join("Typicals");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("eigene.json"), r#"{"name":"Hauspumpe","alias":["Pumpe Haus"],"teile":[{"paket":"Motorabgang 3~"}]}"#).unwrap();
    std::fs::write(dir.join("kaputt.json"), "kein json").unwrap();

    let list = w.doc.engineering_typicals();
    let pump = list.iter().find(|t| t.name == "Pumpe 3~").unwrap();
    assert_eq!((pump.source, pump.parts.clone(), pump.aggregate_types.clone()), (TypicalSource::Catalog, vec!["Heizung 3~".to_string()], vec!["aggr.pu".to_string()]));
    assert_eq!(list.iter().find(|t| t.name == "Hauspumpe").unwrap().source, TypicalSource::CompanyFile);
    assert_eq!(list.iter().filter(|t| t.source == TypicalSource::Builtin).count(), 3, "the other three of the program");
    assert_eq!(list.len(), 5);
}

#[test]
fn a_typical_is_filled_for_an_aggregate_of_the_project() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (p, mut w, file, _firm) = open("typicals-fill");
    Catalog::open(&p.firma().join("Katalog")).save_typical(typical("pump-feeder", "Pumpenabgang", "Motorabgang 3~"), None, &Author("Test".into()), "").unwrap();
    let (plant, _) = w.doc.engineering_plant_make(&new_plant("H30", "bus")).unwrap();
    let project = kxproject::Project::read(&file).unwrap();
    let pump = project.objects().aggregates.iter().find(|(_, a)| a.code == "PU" && ObjectId::from(a.plant) == plant).map(|(i, _)| ObjectId::Aggregate(i)).unwrap();

    let f = w.doc.engineering_typical_fill(pump, "Pumpenabgang", &BTreeMap::new()).unwrap();
    assert_eq!(f.parts[0].texts["tag"], "PU001");
    assert_eq!(f.parts[0].article, "PU-MB");
    assert!(f.unfilled.is_empty(), "{:?}", f.unfilled);
    // by id too
    assert_eq!(w.doc.engineering_typical_fill(pump, "pump-feeder", &BTreeMap::new()).unwrap().typical, "pump-feeder");

    let sensor = project.objects().aggregates.iter().find(|(_, a)| a.code == "TF").map(|(i, _)| ObjectId::Aggregate(i)).unwrap();
    assert!(w.doc.engineering_typical_fill(sensor, "Pumpenabgang", &BTreeMap::new()).unwrap_err().contains("nicht für"));
    assert!(w.doc.engineering_typical_fill(pump, "Rolltor", &BTreeMap::new()).unwrap_err().contains("gibt es nicht"));
}
