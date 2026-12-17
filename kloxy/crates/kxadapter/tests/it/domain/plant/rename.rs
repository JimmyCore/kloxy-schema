//! Renaming aggregates: the plan, the column titles of the sample project and the model.

use super::super::open_sample;
use super::catalog;
use kxsdk::api::plant::aggregates::{locations, plant_key, schema_tags, PlantCatalog, PlantModel};
use kxsdk::api::plant::rename::{apply_rename, plan_rename, plan_reset_titles, RenameError, RenameRequest};
use std::collections::BTreeMap;

fn pump_type() -> kxcatalog::AggregateType {
    kxcatalog::seed::default_types().into_iter().find(|t| t.code == "PU").unwrap()
}

#[test]
fn refusals_need_no_schema() {
    let (_b, s) = open_sample("rename_refuse");
    let mut m = PlantModel::default();
    let t = pump_type();
    let a = m.add("H12", &t, "Pumpe", BTreeMap::new(), &[]); // PU001
    let b = m.add("H12", &t, "Ladepumpe", BTreeMap::new(), &[]); // PU002
    let other_plant = m.add("H13", &t, "Pumpe", BTreeMap::new(), &[]); // PU001 in another plant
    let req = |id, num: Option<&str>, name: Option<&str>| RenameRequest { id, new_num: num.map(String::from), new_name: name.map(String::from) };
    assert_eq!(plan_rename(&s, &m, &req(99, Some("7"), None)).unwrap_err(), RenameError::UnknownAggregate);
    assert!(matches!(plan_rename(&s, &m, &req(a, Some("x1"), None)), Err(RenameError::BadNumber(_))));
    assert_eq!(plan_rename(&s, &m, &req(a, Some("2"), None)).unwrap_err(), RenameError::Taken { tag: "PU002".into(), by_model: true });
    assert_eq!(plan_rename(&s, &m, &req(a, Some("1"), Some("Pumpe"))).unwrap_err(), RenameError::NothingToDo);
    // the same number in another plant is no clash
    assert!(plan_rename(&s, &m, &req(other_plant, Some("2"), None)).is_ok());
    // a number that was handed out and removed stays closed
    m.remove(b);
    assert_eq!(plan_rename(&s, &m, &req(a, Some("002"), None)).unwrap_err(), RenameError::Retired("PU002".into()));
    assert!(plan_rename(&s, &m, &req(a, Some("3"), None)).is_ok());
}

#[test]
fn renaming_rewrites_every_title_of_the_plant_and_the_model_once() {
    let (_b, mut s) = open_sample("rename_apply");
    let pages: Vec<i64> = s.page_list().iter().map(|p| p.0).filter(|n| s.columns(*n).is_some()).collect();
    let page = pages[0];
    let anl = plant_key(&s.page_settings(page).unwrap().anl);
    let mut m = PlantModel::default();
    let id = m.add(&anl, &pump_type(), "Pumpe", BTreeMap::new(), &[]);
    s.add_function_title(page, 1, "PU001 Pumpe");
    s.add_function_title(page, 2, "PU001 Pumpe");
    s.add_function_title(page, 3, "TF007 Vorlauf"); // somebody else's aggregate: must stay

    let plan = plan_rename(&s, &m, &RenameRequest { id, new_num: Some("5".into()), new_name: Some("Umwälzpumpe  Nord".into()) }).unwrap();
    assert_eq!((plan.old_tag().as_str(), plan.new_tag().as_str(), plan.new_name.as_str()), ("PU001", "PU005", "Umwälzpumpe Nord"));
    assert_eq!(plan.edits.len(), 2, "{plan:?}");
    assert!(plan.summary().contains("PU005") && plan.summary().contains("2 Spaltentitel"), "{}", plan.summary());
    // planning changes nothing
    assert_eq!(m.get(id).unwrap().tag(), "PU001");
    assert_eq!(locations(&s, m.get(id).unwrap()).len(), 2);

    assert_eq!(apply_rename(&mut s, &mut m, &plan), 2);
    let a = m.get(id).unwrap();
    assert_eq!((a.tag().as_str(), a.name.as_str()), ("PU005", "Umwälzpumpe Nord"));
    assert_eq!(locations(&s, a).len(), 2, "the titles are found again under the new number");
    assert!(schema_tags(&s, &anl).contains(&"TF007".to_string()));
    assert!(!schema_tags(&s, &anl).contains(&"PU001".to_string()));
    let titles: Vec<String> = s.page_functions(page).into_iter().map(|f| f.title).collect();
    assert!(titles.contains(&"PU005 Umwälzpumpe Nord".to_string()) && titles.contains(&"TF007 Vorlauf".to_string()), "{titles:?}");
    // the old number is closed for good
    assert!(m.retired.contains(&format!("{anl}/PU/001")));
    assert_eq!(m.next_num(&anl, "PU", &[]), "006");
    // the model and the schema agree again: nothing to reconcile for this aggregate
    let (_cat, c) = catalog("rename");
    let f = kxsdk::api::plant::reconcile::reconcile(&s, &m, Some(&c), None);
    assert!(!f.iter().any(|x| x.aggregate == Some(id) && matches!(x.kind, kxsdk::api::plant::reconcile::Kind::NameDiffers { .. } | kxsdk::api::plant::reconcile::Kind::ViewMissing)), "{f:?}");
}

#[test]
fn a_tag_that_stands_in_the_schema_is_not_taken_and_a_name_only_change_keeps_foreign_names() {
    let (_b, mut s) = open_sample("rename_schema_clash");
    let page = s.page_list().iter().map(|p| p.0).find(|n| s.columns(*n).is_some()).unwrap();
    let anl = plant_key(&s.page_settings(page).unwrap().anl);
    let mut m = PlantModel::default();
    let id = m.add(&anl, &pump_type(), "Pumpe", BTreeMap::new(), &[]);
    s.add_function_title(page, 1, "PU001 Pumpe");
    s.add_function_title(page, 2, "PU009 Fremde Pumpe"); // typed in EWF, not in the model
    let r = RenameRequest { id, new_num: Some("9".into()), new_name: None };
    assert_eq!(plan_rename(&s, &m, &r).unwrap_err(), RenameError::Taken { tag: "PU009".into(), by_model: false });

    // number only: the title keeps the name that stands in the schema, even when it differs from the model
    s.add_function_title(page, 3, "PU001 Anderer Name");
    let p = plan_rename(&s, &m, &RenameRequest { id, new_num: Some("4".into()), new_name: None }).unwrap();
    let news: Vec<&str> = p.edits.iter().map(|e| e.new.as_str()).collect();
    assert!(news.contains(&"PU004 Pumpe") && news.contains(&"PU004 Anderer Name"), "{news:?}");
}

#[test]
fn reset_titles_brings_the_model_name_back_into_the_schema() {
    let (_b, mut s) = open_sample("rename_reset");
    let page = s.page_list().iter().map(|p| p.0).find(|n| s.columns(*n).is_some()).unwrap();
    let anl = plant_key(&s.page_settings(page).unwrap().anl);
    let mut m = PlantModel::default();
    let id = m.add(&anl, &pump_type(), "Pumpe", BTreeMap::new(), &[]);
    s.add_function_title(page, 1, "PU001 Pumpe");
    assert_eq!(plan_reset_titles(&s, &m, id).unwrap_err(), RenameError::NothingToDo);
    s.add_function_title(page, 2, "PU001 In EWF umbenannt");
    let p = plan_reset_titles(&s, &m, id).unwrap();
    assert_eq!(p.edits.len(), 1, "{p:?}");
    assert_eq!(apply_rename(&mut s, &mut m, &p), 1);
    let titles: Vec<String> = s.page_functions(page).into_iter().map(|f| f.title).collect();
    assert_eq!(titles.iter().filter(|t| *t == "PU001 Pumpe").count(), 2, "{titles:?}");
    assert!(m.retired.is_empty() && m.get(id).unwrap().name == "Pumpe");
}

#[test]
fn an_aggregate_that_is_not_in_the_schema_is_renamed_in_the_model_only() {
    let (_b, mut s) = open_sample("rename_model_only");
    let page = s.page_list().iter().map(|p| p.0).find(|n| s.columns(*n).is_some()).unwrap();
    let anl = plant_key(&s.page_settings(page).unwrap().anl);
    let mut m = PlantModel::default();
    let id = m.add(&anl, &pump_type(), "Pumpe", BTreeMap::new(), &[]);
    let plan = plan_rename(&s, &m, &RenameRequest { id, new_num: None, new_name: Some("Ladepumpe".into()) }).unwrap();
    assert!(plan.edits.is_empty());
    assert!(plan.summary().contains("nirgends"), "{}", plan.summary());
    assert_eq!(apply_rename(&mut s, &mut m, &plan), 0);
    assert_eq!(m.get(id).unwrap().name, "Ladepumpe");
    assert!(m.retired.is_empty(), "same number: nothing retired");
}
