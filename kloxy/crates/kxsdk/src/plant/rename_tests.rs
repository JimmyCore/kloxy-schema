//! Tests of renaming device tags.

use super::*;
use crate::plant::aggregates::PlantCatalog;
use std::collections::BTreeMap;

fn pump_type() -> kxcatalog::AggregateType {
    kxcatalog::seed::default_types().into_iter().find(|t| t.code == "PU").unwrap()
}

#[test]
fn numbers_are_normalized() {
    assert_eq!(normalize_num("5").as_deref(), Some("005"));
    assert_eq!(normalize_num(" 12 ").as_deref(), Some("012"));
    assert_eq!(normalize_num("0012").as_deref(), Some("0012"));
    for bad in ["", "x", "12345", "1a", "-3", "0 1"] {
        assert_eq!(normalize_num(bad), None, "{bad:?}");
    }
}

#[test]
fn the_model_follows_the_schema_and_retires_the_old_number() {
    let t = pump_type();
    let mut m = PlantModel::default();
    let a = m.add("H12", &t, "Pumpe", BTreeMap::new(), &[]); // PU001
    let b = m.add("H12", &t, "Ladepumpe", BTreeMap::new(), &[]); // PU002
    assert_eq!(follow_schema(&mut m, a, Some("002"), "Pumpe").unwrap_err(), RenameError::Taken { tag: "PU002".into(), by_model: true });
    assert_eq!(follow_schema(&mut m, a, None, " Pumpe ").unwrap_err(), RenameError::NothingToDo);
    // name only
    follow_schema(&mut m, b, None, "Speicherladepumpe").unwrap();
    assert_eq!((m.get(b).unwrap().tag().as_str(), m.get(b).unwrap().name.as_str()), ("PU002", "Speicherladepumpe"));
    assert!(m.retired.is_empty());
    // number as written in the schema, the old one is closed
    follow_schema(&mut m, a, Some("005"), "Umwälzpumpe").unwrap();
    assert_eq!(m.get(a).unwrap().tag(), "PU005");
    assert_eq!(m.retired, vec!["H12/PU/001".to_string()]);
    assert_eq!(m.next_num("H12", "PU", &[]), "006");
}
