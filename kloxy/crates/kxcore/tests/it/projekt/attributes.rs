//! The attributes the company defines: the open project follows them at once and every project when it opens, a value
//! typed on a plant is one undo step, an attribute the company removes stays in the project.

use kxcore::Workspace;
use kxproject::{AttributeDef, AttributeOf, Holder, ObjectKind, Project, ValueType};

fn open(path: &std::path::Path) -> Workspace {
    let w = Workspace::open(path);
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w
}

fn warranty() -> AttributeDef {
    AttributeDef { key: "warranty_until".into(), label: "Garantie bis".into(), applies_to: ObjectKind::Plant.into(), value_type: ValueType::Date, required: false }
}

#[test]
fn a_company_attribute_reaches_every_project_and_takes_a_value_on_a_plant() {
    let a = kxtest::Projekt::mehrzweckhalle("kxcore-attributes-a");
    let b = kxtest::Projekt::mehrzweckhalle("kxcore-attributes-b");
    let _here = kxcore::projdata::CompanyDirHere::enter(a.firma());

    let mut w = open(a.path());
    assert!(w.project_create().ok);
    let out = w.company_attribute_set(None, warranty()).unwrap();
    assert!(out.message.contains("1 neu"), "{}", out.message);
    assert_eq!(out.attributes.len(), 1);
    assert_eq!((out.attributes[0].of_label, out.attributes[0].type_label.as_str()), ("Anlage", "Datum"));
    assert!(out.kinds.iter().any(|(k, _)| *k == AttributeOf::Project));
    assert!(w.company_attribute_set(None, AttributeDef { key: "Garantie".into(), ..warranty() }).is_err());

    // a value on a plant, typed the Swiss way: one undo step
    let plant = w.project_structure().plants[0].id;
    let rows = w.attribute_values(Holder::Object(plant));
    assert_eq!(rows.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["Garantie bis"]);
    let r = w.attribute_value_set(Holder::Object(plant), rows[0].attribute, "30.6.28");
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.attribute_values(Holder::Object(plant))[0].text, "30.06.2028");
    assert_eq!(w.company_attributes().unwrap().attributes[0].used, 1);
    let bad = w.attribute_value_set(Holder::Object(plant), rows[0].attribute, "bald");
    assert!(!bad.ok && bad.message.contains("Datum"), "{}", bad.message);
    assert!(w.undo());
    assert_eq!(w.attribute_values(Holder::Object(plant))[0].text, "");
    assert!(w.redo());
    assert!(w.attribute_values(Holder::Project).iter().all(|r| r.key != "warranty_until"), "the attribute is set on plants only");

    // another project takes the attribute when it opens
    let mut other = open(b.path());
    assert!(other.project_create().ok);
    drop(other);
    let other = open(b.path());
    assert_eq!(other.attribute_values(Holder::Object(other.project_structure().plants[0].id)).len(), 1);

    // removed in the company, it stays in the project with its value
    let out = w.company_attribute_remove(ObjectKind::Plant.into(), "warranty_until").unwrap();
    assert!(out.attributes.is_empty());
    let file = w.doc.project.as_ref().unwrap().file.clone();
    let p = Project::read(&file).unwrap();
    let kept = p.objects().attributes.iter().find(|(_, a)| a.key == "warranty_until").map(|(id, _)| id).expect("the attribute stays");
    assert_eq!(p.values().filter(|(_, a, _)| *a == kept).count(), 1);
}

#[test]
fn failed_attribute_refresh_keeps_the_last_loaded_definitions() {
    let a = kxtest::Projekt::mehrzweckhalle("attribute-conflict");
    let _here = kxcore::projdata::CompanyDirHere::enter(a.firma());
    let mut w = open(a.path());
    assert!(w.project_create().ok);
    let link = w.doc.project.as_ref().unwrap();
    let before = link.project.clone();
    let file = link.file.clone();
    let changed = format!("{}\n", before.to_text());
    std::fs::write(&file, &changed).unwrap();
    let result = w.company_attribute_set(None, warranty()).unwrap();
    assert!(result.message.contains("nicht gespeichert"), "{}", result.message);
    assert_eq!(w.doc.project.as_ref().unwrap().project, before);
    assert_eq!(std::fs::read_to_string(file).unwrap(), changed);
}
