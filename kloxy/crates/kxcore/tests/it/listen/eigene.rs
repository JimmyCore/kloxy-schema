//! Own lists of the company and the project: saved from a preset, shown as a table, CSV and Excel, read by the AI,
//! a project list replacing the company's, removing one brings back what it replaced.

use kxagents::agents::Store;
use kxcore::Workspace;
use kxdocs::lists::{self as li, Origin};
use serde_json::json;

#[test]
fn a_company_list_from_a_preset_shows_like_a_shipped_one_and_the_project_can_replace_it() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-own-lists");
    let firma = p.firma();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firma);
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);

    let lib = w.doc.list_library();
    assert!(lib.has_project);
    assert_eq!(lib.entries.len(), li::shipped().len(), "nothing own yet");
    let mut parts = lib.presets.iter().find(|d| d.id == "stueckliste_iec62027").unwrap().clone();
    parts.id = "stueck_firma".into();
    let preview = w.doc.list_preview(&parts).unwrap();
    assert!(!preview.data.rows.is_empty());

    let seen = w.doc.list_def_save(&parts, Origin::Company).unwrap();
    assert!(firma.join("listen").join("stueck_firma.json").is_file());
    assert_eq!(seen.iter().find(|e| e.def.id == "stueck_firma").map(|e| e.origin), Some(Origin::Company));
    let table = w.doc.table_data("stueck_firma").unwrap();
    assert_eq!(table.rows, preview.data.rows, "the grid shows what the preview showed");
    let xlsx = p.dir().join("eigene.xlsx");
    assert_eq!(w.doc.list_export_xlsx(&["stueck_firma".into()], &xlsx).unwrap(), table.rows.len());

    // the company replaces the shipped device list, the project its own list
    let mut devices = li::shipped_def("geraete").unwrap().clone();
    devices.columns.truncate(2);
    w.doc.list_def_save(&devices, Origin::Company).unwrap();
    assert_eq!(w.doc.table_data("geraete").unwrap().headers.len(), 2);
    let mut short = parts.clone();
    short.title = "Stückliste der Baustelle".into();
    short.columns.truncate(3);
    w.doc.list_def_save(&short, Origin::Project).unwrap();
    assert!(p.dir().join("listen").join("stueck_firma.json").is_file(), "next to the schematic");
    let t = w.doc.table_data("stueck_firma").unwrap();
    assert_eq!((t.title.as_str(), t.headers.len()), ("Stückliste der Baustelle", 3));

    // the AI sees the own lists and reads them with their definition
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(p.dir().join("auftraege"));
    let z = w.ai_new_task(1).unwrap();
    let (ov, _) = w.ai_tool(z, "read_list", &json!({})).unwrap();
    assert!(ov["own_lists"].as_array().unwrap().iter().any(|l| l["kind"] == "stueck_firma" && l["of"] == "Projekt"), "{ov}");
    let (read, _) = w.ai_tool(z, "read_list", &json!({ "kind": "stueck_firma", "definition": true })).unwrap();
    assert_eq!(read["definition"]["title"], "Stückliste der Baustelle");
    assert_eq!(read["total"].as_u64().unwrap() as usize, t.rows.len());

    // removing the project's list brings back the company's, removing that one the shipped list
    w.doc.list_def_remove("stueck_firma", Origin::Project).unwrap();
    assert_eq!(w.doc.table_data("stueck_firma").unwrap().headers.len(), parts.columns.len());
    w.doc.list_def_remove("geraete", Origin::Company).unwrap();
    assert_eq!(w.doc.table_data("geraete").unwrap().headers, li::headers("geraete"));
    assert!(w.doc.list_def_remove("geraete", Origin::Company).unwrap_err().contains("gibt es"));
    assert!(w.doc.list_def_save(&parts, Origin::Shipped).unwrap_err().contains("nicht ändern"));
}

#[test]
fn a_company_attribute_of_plants_appears_in_an_own_list() {
    use kxproject::{AttributeDef, AttributeOf, Date, Edit, Holder, Object, ObjectId, ObjectKind, Value, ValueType};
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-own-lists-attr");
    let firma = p.firma();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firma);
    let mut w = Workspace::open(p.path());
    assert!(w.project_create().ok);
    let project = &mut w.doc.project.as_mut().expect("a project").project;
    let plant = project.objects().plants.iter().next().map(|(id, _)| ObjectId::from(id)).expect("the sample has plants");
    let def = AttributeDef { key: "warranty_until".into(), label: "Garantie bis".into(), applies_to: AttributeOf::Objects(ObjectKind::Plant), value_type: ValueType::Date, required: false };
    let Some(ObjectId::AttributeDef(attr)) = project.apply(&Edit::Add(Object::AttributeDef(def))).unwrap().new else { unreachable!() };
    project.apply(&Edit::SetValue { on: Holder::Object(plant), attribute: attr, value: Some(Value::Date(Date::new(2029, 3, 31).unwrap())) }).unwrap();

    let lib = w.doc.list_library();
    let plants = lib.subjects.iter().find(|s| s.key == "plant").expect("plants are a subject");
    assert!(plants.fields.iter().any(|f| f.path == "attr.warranty_until"));
    let def: li::ListDef = serde_json::from_value(json!({
        "id": "garantien", "title": "Garantien", "subject": "plant",
        "filter": [{ "path": "attr.warranty_until", "set": true }],
        "columns": [{ "header": "Anlage", "value": { "field": "code" } }, { "header": "Garantie bis", "value": { "field": "attr.warranty_until" } }]
    }))
    .unwrap();
    w.doc.list_def_save(&def, Origin::Company).unwrap();
    let t = w.doc.table_data("garantien").unwrap();
    assert_eq!(t.rows.len(), 1);
    assert_eq!(t.rows[0][1], "31.03.2029");
}

#[test]
fn lists_over_the_objects_of_the_project_read_on_a_kloxy_project() {
    use kxproject::{AttributeDef, AttributeOf, Date, Edit, Holder, Object, ObjectId, ObjectKind, Value, ValueType};
    let _einst = kxcore::settings::SettingsHere::enter();
    let def: li::ListDef = serde_json::from_value(json!({
        "id": "garantien", "title": "Garantien", "subject": "plant",
        "filter": [{ "path": "attr.warranty_until", "set": true }],
        "columns": [{ "header": "Anlage", "value": { "field": "code" } }, { "header": "Garantie bis", "value": { "field": "attr.warranty_until" } }]
    }))
    .unwrap();
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-own-lists-kloxy");
    let _firma = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = kxcore::Workspace::open(p.path());
    assert!(w.doc.is_open() && w.doc.kloxy.is_some(), "{:?}", w.doc.error);
    assert!(w.project_create().ok);
    let project = &mut w.doc.project.as_mut().expect("a project").project;
    let plant = project.objects().plants.iter().next().map(|(id, _)| ObjectId::from(id)).expect("the sample has plants");
    let attr_def = AttributeDef { key: "warranty_until".into(), label: "Garantie bis".into(), applies_to: AttributeOf::Objects(ObjectKind::Plant), value_type: ValueType::Date, required: false };
    let Some(ObjectId::AttributeDef(attr)) = project.apply(&Edit::Add(Object::AttributeDef(attr_def))).unwrap().new else { unreachable!() };
    project.apply(&Edit::SetValue { on: Holder::Object(plant), attribute: attr, value: Some(Value::Date(Date::new(2029, 3, 31).unwrap())) }).unwrap();
    let preview = w.doc.list_preview(&def).unwrap();
    assert!(preview.problems.is_empty(), "{:?}", preview.problems);
    w.doc.list_def_save(&def, Origin::Company).unwrap();
    let t = w.doc.table_data("garantien").unwrap();
    assert_eq!(t.rows.len(), 1, "{:?}", t.rows);
    assert_eq!(preview.data.rows, t.rows, "the preview shows what the grid shows");
    w.doc.list_def_remove("garantien", Origin::Company).unwrap();
}

#[test]
fn the_preview_runs_a_preset_on_the_sample_and_tells_what_the_project_fills() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-list-preview");
    let firma = p.firma();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firma);
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let parts = li::presets().iter().find(|d| d.id == "stueckliste_iec62027").unwrap().clone();
    let pv = w.doc.list_preview(&parts).unwrap();
    assert!(pv.problems.is_empty(), "{:?}", pv.problems);
    assert!(!pv.data.rows.is_empty(), "the sample has articles");
    let positions: Vec<String> = pv.data.rows.iter().map(|r| r[0].clone()).collect();
    assert_eq!(positions, (1..=positions.len()).map(|n| n.to_string()).collect::<Vec<_>>());
    assert!(pv.records >= pv.data.rows.len());
    assert!(pv.filled.iter().any(|(p, n)| p == "article" && *n > 0), "{:?}", pv.filled);

    let mut broken = parts.clone();
    broken.subject = "pin".into();
    let pv = w.doc.list_preview(&broken).unwrap();
    assert!(pv.data.rows.is_empty() && pv.problems.iter().any(|p| p.contains("Anschluss")), "{:?}", pv.problems);
}
