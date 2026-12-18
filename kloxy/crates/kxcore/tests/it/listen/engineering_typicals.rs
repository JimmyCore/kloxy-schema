//! The typicals of the company are read from the catalog, the company files and the program, and one is filled for an
//! aggregate of the sample project from the engineering model.

use super::engineering_plants::{new_plant, open, write_catalog};
use kxcatalog::{Author, Bind, Catalog, Meta, PartKind, Typical, TypicalPart};
use kxcore::engineering_tables::CellIn;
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

/// The sample project as a kloxy schematic with a heating plant of the catalog; hold the results.
fn drawn(tag: &str) -> (kxtest::Projekt, kxcore::Workspace, kxcore::projdata::CompanyDirHere, ObjectId) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    write_catalog(&p.firma().join("Katalog"));
    let mut w = crate::projekt::kxs_of(p.path());
    let (plant, _) = w.doc.engineering_plant_make(&new_plant("H30", "wired")).unwrap();
    let pump = pump_of(&w, plant);
    w.doc
        .engineering_cells_set(vec![CellIn { object: pump, key: "name".into(), text: "Umwälzpumpe Nord".into() }, CellIn { object: pump, key: "params".into(), text: "power_kw=0,75".into() }])
        .unwrap();
    (p, w, firm, pump)
}

fn pump_of(w: &kxcore::Workspace, plant: ObjectId) -> ObjectId {
    let t = w.doc.engineering_table("aggregate").unwrap();
    let col = |k: &str| t.columns.iter().position(|c| c.key == k).unwrap();
    let row = t.rows.iter().find(|r| r.cells[col("code")] == "PU" && r.cells[col("plant")].contains("H30")).unwrap_or_else(|| panic!("{plant:?}: {:?}", t.rows));
    row.id
}

#[test]
fn a_hand_drawn_group_becomes_a_typical_and_draws_for_another_pump_with_its_own_data() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _firm, first) = drawn("typicals-drawn");
    // the group: the motor of sheet 102 and a text that says what it is
    let motor = w.doc.model(102).unwrap().devices.iter().find(|d| d.tag() == "-102M2").unwrap().members.clone();
    let note = crate::projekt::apply_edit(&mut w, 102, |sheet| kxmodel::edit::Edit::AddText { sheet, at: [300.0, 40.0], text: "Umwälzpumpe Nord 0,75 kW".into(), size: 8.0 });
    let ids: Vec<_> = motor.iter().copied().chain(note.iter().copied()).collect();

    let preview = w.doc.capture_typical(102, &ids, "Pumpenabgang Hand", Some(first), Some("")).unwrap();
    assert!(w.doc.capture_typical(102, &ids, "Anderer Name", Some(first), Some(&preview.typical)).is_err());
    let _who = kxcore::users::SignedInHere::enter(kxcore::users::SignedIn::named("anna", "Anna Muster", &[kxcore::users::Role::Draw, kxcore::users::Role::Catalog]));
    let saved = w.doc.capture_typical(102, &ids, "Pumpenabgang Hand", Some(first), Some(&preview.typical)).unwrap();
    assert_eq!(saved.typical, "pumpenabgang-hand");
    assert!(std::path::Path::new(&saved.file).is_file());
    assert_eq!(saved.proposals.len(), 1, "{:?}", saved.proposals);
    assert_eq!(saved.proposals[0].template, "{aggregate.name} {param.power_kw} kW");

    // it is in the catalog list, bound to the pump's type, and the coverage names it
    let offered = w.doc.engineering_typicals();
    let mine = offered.iter().find(|t| t.id == "pumpenabgang-hand").unwrap();
    assert_eq!((mine.source, mine.aggregate_types.clone(), mine.parts.clone()), (TypicalSource::Catalog, vec!["aggr.pu".to_string()], vec!["Pumpenabgang Hand".to_string()]));
    let covered = w.doc.engineering_typical_coverage().unwrap();
    assert_eq!(covered.iter().find(|c| c.aggregate == first).unwrap().typical.as_deref(), Some("pumpenabgang-hand"));
    assert!(covered.iter().any(|c| c.typical.is_none()), "the sensor has none: {covered:?}");

    // a second pump with its own data gets the same circuit with its own texts, in one undo step
    let (plant2, _) = w.doc.engineering_plant_make(&new_plant("H31", "wired")).unwrap();
    let t = w.doc.engineering_table("aggregate").unwrap();
    let col = |k: &str| t.columns.iter().position(|c| c.key == k).unwrap();
    let second = t.rows.iter().find(|r| r.cells[col("code")] == "PU" && r.cells[col("plant")].contains("H31")).map(|r| r.id).unwrap_or_else(|| panic!("{plant2:?}"));
    w.doc
        .engineering_cells_set(vec![CellIn { object: second, key: "name".into(), text: "Umwälzpumpe Süd".into() }, CellIn { object: second, key: "params".into(), text: "power_kw=1,5".into() }])
        .unwrap();
    let before = w.doc.model(102).unwrap().devices.len();
    let (placed, filled) = w.doc.engineering_typical_place(102, "pumpenabgang-hand", second, [700.0, 300.0], &BTreeMap::new()).unwrap();
    assert!(filled.unfilled.is_empty(), "{:?}", filled.unfilled);
    assert_eq!(w.doc.model(102).unwrap().devices.len(), before + 1, "the motor is drawn again");
    let texts: Vec<String> = w.doc.model(102).unwrap().texts.iter().map(|t| t.text.clone()).collect();
    assert!(texts.iter().any(|t| t == "Umwälzpumpe Süd 1,5 kW"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Umwälzpumpe Nord 0,75 kW"), "the first one keeps its own: {texts:?}");
    assert!(!placed.is_empty());
    assert!(w.undo());
    assert_eq!(w.doc.model(102).unwrap().devices.len(), before, "one undo takes it back");
}

#[test]
fn a_typical_that_is_no_drawing_is_not_placed_and_a_missing_drawing_is_said() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _firm, pump) = drawn("typicals-parts");
    // a built-in typical is a package: it has no drawing to set here
    let e = w.doc.engineering_typical_place(102, "Pumpe 3~", pump, [0.0, 0.0], &BTreeMap::new()).unwrap_err();
    assert!(e.contains("lässt sich hier noch nicht setzen"), "{e}");
    assert!(w.doc.engineering_typical_save(102, &[], "Leer", None).unwrap_err().contains("Erst die Objekte"));
    assert!(w.doc.engineering_typical_save(102, &[kxmodel::ElementId::from_u32(1)], " ", None).is_err());
}
