//! Prove that another pump on the requested input cannot satisfy the reviewed binding.
use super::{approve, command, Workspace};
use serde_json::{json, Value};

pub(super) fn replay(format: &str, client: &str, scenario: &str) -> Value {
    let (mut w, sample, _plc) = crate::sps::feedback_station(format == "linked");
    let _firm = kxcore::projdata::CompanyDirHere::enter(sample.firma());
    super::super::engineering_plants::write_catalog(&sample.firma().join("Katalog"));
    for code in ["H01", "H02"] {
        w.doc.engineering_plant_make(&super::super::engineering_plants::new_plant(code, "wired")).unwrap();
    }
    if format == "native" {
        let result = w.project_create();
        assert!(result.ok, "{}", result.message);
    }
    let path = w.doc.project_path().unwrap().clone();
    let station = kxcore::plc::overview(&w).stations.into_iter().find(|s| s.id == 1).unwrap();
    let module = station.slots.iter().find(|s| s.slot == 0).unwrap().module.as_ref().unwrap();
    let brief = json!({"clauses":[],"plants":["H01"],"binding":{"source":"H01/PU001","key":"H01.PU001.R01","address":format!("{} E2",module.tag),"station":1,"slot":0}});
    let assign = |w: &mut Workspace, code: &str, channel: &str| command(w, "plc.assign", &format!("aktion=zuweisen;station=1;steckplatz=0;kanal={channel};dp={code}.PU001.R01;verschieben=ja"));
    match scenario {
        "neighbour" => {
            assign(&mut w, "H01", "E3");
            assign(&mut w, "H02", "E2");
        }
        "partial" => {}
        "unseen" => assign(&mut w, "H01", "E4"),
        _ => assign(&mut w, "H01", "E2"),
    }
    let inspect = |w: &mut Workspace, id| {
        assert_eq!(w.doc.project.is_some(), format == "native");
        assert_eq!(w.doc.twin.is_some(), format == "linked");
        let rows = if client == "agent" { w.ai_tool(id, "engineering_review", &json!({})).unwrap().0["findings"].take() } else { serde_json::to_value(w.reviewed_evidence(id)).unwrap() };
        let row = &rows[0];
        json!({"status":row["status"],"observed":row["observed"],"objects":row["objects"]})
    };
    let task = approve(&mut w, &brief);
    let first = inspect(&mut w, task);
    let mut stale = Value::Null;
    match scenario {
        "neighbour" => {
            assert_eq!(first["status"], "failed");
            assign(&mut w, "H02", "E4");
            assign(&mut w, "H01", "E2");
        }
        "partial" => assert_ne!(first["status"], "verified"),
        "conflict" => {
            assert_eq!(first["status"], "verified");
            assign(&mut w, "H01", "E3");
            stale = inspect(&mut w, task);
            assert_ne!(stale["status"], "verified");
            assign(&mut w, "H01", "E2");
        }
        "unseen" => {
            assert_ne!(first["status"], "verified");
            assign(&mut w, "H01", "E2");
        }
        _ => assert_eq!(first["status"], "verified"),
    }
    let repaired = inspect(&mut w, task);
    if scenario != "partial" {
        assert_eq!(repaired["status"], "verified", "{repaired}");
    }
    w.save().unwrap();
    let saved = inspect(&mut w, task);
    drop(w);
    let mut w = Workspace::open(&path);
    let task = approve(&mut w, &brief);
    let reopened = inspect(&mut w, task);
    assert_eq!(repaired, saved);
    assert_eq!(saved, reopened);
    json!({"stale":stale,"first":first,"repaired":repaired,"saved":saved,"reopened":reopened})
}

pub(super) fn consistent(v: &Value) -> bool {
    let first = &v["first"];
    let saved = &v["saved"];
    first["status"] == "failed"
        && saved["status"] == "verified"
        && !saved["observed"].is_null()
        && first["observed"] != saved["observed"]
        && saved["objects"].as_array().is_some_and(|a| !a.is_empty())
        && saved == &v["repaired"]
}

pub(super) fn destination(key: &str, v: &Value) -> bool {
    let first = &v["first"];
    let saved = &v["saved"];
    if saved != &v["repaired"] || !saved["status"].is_string() {
        return false;
    }
    if key.contains("/partial/") {
        return first == saved && saved["status"] != "verified";
    }
    if saved["status"] != "verified" || saved["observed"].is_null() || saved["objects"].as_array().is_none_or(Vec::is_empty) {
        return false;
    }
    if key.contains("/conflict/") {
        return v["stale"]["status"] == "failed" && first == saved;
    }
    if key.contains("/unseen/") {
        return first["status"] == "failed" && first["observed"] != saved["observed"];
    }
    first == saved
}
