//! Aggregates found in the column titles of the sample project.

use super::super::open_sample;
use super::catalog;
use kxsdk::api::plant::aggregates::{adopt, locations, plant_key, scan, schema_tags, PlantCatalog, PlantModel, Proposal};
use kxsdk::api::plant::sheets;
use std::collections::BTreeMap;

fn pump() -> kxcatalog::AggregateType {
    kxcatalog::seed::default_types().into_iter().find(|t| t.code == "PU").unwrap()
}

#[test]
fn scan_finds_titles_and_adopt_keeps_their_numbers() {
    let (_b, mut s) = open_sample("plant_scan");
    let (_d, c) = catalog("scan");
    // a plant with two aggregates, written the way the aggregate dialog does it
    let page = s.page_list().iter().map(|p| p.0).find(|n| sheets::columns(&s, *n).is_some()).expect("sample has a page with columns");
    let anl = plant_key(&s.page_settings(page).unwrap().anl);
    sheets::add_function_title(&mut s, page, 1, "PU003 Ladepumpe");
    sheets::add_function_title(&mut s, page, 2, "TF007");
    sheets::add_function_title(&mut s, page, 3, "Steuersicherung");
    let mut model = PlantModel::default();
    let found = scan(&s, &model, Some(&c));
    let mine: Vec<&Proposal> = found.iter().filter(|p| p.anl == anl && (p.num == "003" || p.num == "007")).collect();
    assert_eq!(mine.len(), 2, "{found:?}");
    let pu = mine.iter().find(|p| p.code == "PU").unwrap();
    assert_eq!((pu.name.as_str(), pu.type_id.as_deref(), pu.pages.clone()), ("Ladepumpe", Some("aggr.pu"), vec![page]));
    assert!(!found.iter().any(|p| p.name == "Steuersicherung" || p.code == "ST"));
    // numbers of the schema survive; the next new one comes after them
    let n = adopt(&mut model, Some(&c), &found);
    assert_eq!(n, found.len());
    assert_eq!(model.find_tag(&anl, "PU003").unwrap().name, "Ladepumpe");
    assert_eq!(model.next_num(&anl, "PU", &[]), "004");
    // a second scan finds nothing new, a second adopt adds nothing
    assert!(scan(&s, &model, Some(&c)).is_empty());
    assert_eq!(adopt(&mut model, Some(&c), &found), 0);
    // the aggregate is found again in the schema
    let loc = locations(&s, model.find_tag(&anl, "PU003").unwrap());
    assert_eq!(loc.iter().map(|l| (l.page, l.column)).collect::<Vec<_>>(), vec![(page, 1)]);
    assert!(schema_tags(&s, &anl).contains(&"TF007".to_string()));
}

#[test]
fn a_renamed_column_title_is_still_the_same_aggregate() {
    let (_b, mut s) = open_sample("plant_rename");
    let page = s.page_list().iter().map(|p| p.0).find(|n| sheets::columns(&s, *n).is_some()).expect("sample has a page with columns");
    let anl = plant_key(&s.page_settings(page).unwrap().anl);
    let mut m = PlantModel::default();
    let id = m.add(&anl, &pump(), "Pumpe", BTreeMap::new(), &[]);
    // somebody wrote another name behind the tag in EWF
    sheets::add_function_title(&mut s, page, 1, "PU001 Umwälzpumpe Nord");
    assert_eq!(locations(&s, m.get(id).unwrap()).len(), 1);
    assert!(scan(&s, &m, None).iter().all(|p| p.code != "PU" || p.num != "001"), "known tag is not proposed again");
}
