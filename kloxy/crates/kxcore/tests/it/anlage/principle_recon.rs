//! Reconciliation findings with their actions, and the actions as steps on the plant model.

use kxcatalog::Catalog;
use kxkxp::store::Project;
use kxplant::principle::recon as rc;
use kxplant::principle::{dirty, Fail, Touch};
use kxsdk::api::plant::aggregates::PlantModel;
use std::collections::BTreeMap;

/// The sample project opened on its twin: its kloxy store.
fn open(tag: &str) -> (kxtest::Projekt, Project) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let w = kxcore::Workspace::open(p.path());
    let s = w.doc.kloxy.unwrap_or_else(|| panic!("the sample opens: {:?}", w.doc.error));
    (p, s)
}

fn model_with_pump() -> (PlantModel, u32) {
    let mut m = PlantModel::default();
    let params = BTreeMap::from([("drive".to_string(), "fu".to_string())]);
    let id = m.add_numbered("H99", "PU", "001", "Testpumpe", "", 0, params).unwrap();
    (m, id)
}

#[test]
fn a_unit_without_a_view_offers_its_removal() {
    let (_p, s) = open("plant-recon-missing");
    let (m, id) = model_with_pump();
    let t = kxtest::Temp::new("plant-recon-missing-cat");
    let run = rc::run(&s, &m, Catalog::open(t.path()), &[]);
    assert!(run.cat.is_none(), "an empty catalog counts as none");
    let list = rc::findings(&run, &m);
    let f = list.iter().find(|f| f.aggregate == Some(id)).expect("a finding for the pump that is not drawn");
    assert!(f.actions.iter().any(|a| a.arg == format!("aktion=entfernen;id={id}")), "{:?}", f.actions);
    assert!(["warnung", "hinweis"].contains(&f.severity));
}

#[test]
fn model_steps_change_the_model_and_say_so() {
    let (mut m, id) = model_with_pump();
    let (msg, touch) = rc::follow(&mut m, id, Some("005"), Some("Umwälzpumpe")).unwrap();
    assert!(msg.contains("PU005"), "{msg}");
    assert_eq!(touch, Touch::Nothing);
    assert_eq!(m.get(id).unwrap().name, "Umwälzpumpe");
    rc::remove_param(&mut m, id, "drive").unwrap();
    assert!(rc::remove_param(&mut m, id, "drive").unwrap_err().msg.contains("gibt es nicht"));
    let t = kxtest::Temp::new("plant-recon-steps-cat");
    let cat = Catalog::open(t.path());
    assert!(rc::link(&mut m, id, &cat, "aggr.xx").is_err(), "unknown catalog type");
    rc::mark_seen(&mut m, id, &cat).unwrap();
    rc::remove(&mut m, id).unwrap();
    assert!(m.get(id).is_none());
    assert_eq!(rc::remove(&mut m, id).unwrap_err(), Fail::from("Das Aggregat gibt es nicht mehr."));
}

#[test]
fn errors_say_whether_the_schematic_was_touched() {
    assert!(!Fail::from("x").dirty);
    assert!(!Fail::from(String::from("x")).dirty);
    assert!(dirty("x").dirty);
}

#[test]
fn adopting_an_unknown_title_is_refused() {
    let (_p, s) = open("plant-recon-adopt");
    let mut m = PlantModel::default();
    let t = kxtest::Temp::new("plant-recon-adopt-cat");
    let cat = Catalog::open(t.path());
    let err = rc::adopt(&s, &mut m, &cat, "H99", "PU777").unwrap_err();
    assert!(err.msg.contains("PU777"), "{}", err.msg);
    assert!(!err.dirty);
}
