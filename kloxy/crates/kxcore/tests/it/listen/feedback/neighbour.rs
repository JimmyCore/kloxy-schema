//! Prove that another pump on the requested input cannot satisfy the reviewed binding.
use super::{approve, command, Workspace};
use serde_json::{json, Value};

pub(super) fn finding(w: &mut Workspace, id: u64, client: &str) -> Value {
    let (method, rows) = if client == "agent" {
        let method = "engineering_review";
        (method, w.ai_tool(id, method, &json!({})).unwrap().0["findings"].take())
    } else {
        ("Workspace::reviewed_evidence", serde_json::to_value(w.reviewed_evidence(id)).unwrap())
    };
    let row = &rows[0];
    json!({"method":method,"status":row["status"],"observed":row["observed"],"objects":row["objects"]})
}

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
    let input_graph = super::handoff::prepare(&mut w, "heating");
    let path = w.doc.project_path().unwrap().clone();
    let station = kxcore::plc::overview(&w).stations.into_iter().find(|s| s.id == 1).unwrap();
    let module = station.slots.iter().find(|s| s.slot == 0).unwrap().module.as_ref().unwrap();
    let brief = json!({"clauses":[],"plants":["H01"],"binding":{"source":"H01/PU001","key":"H01.PU001.R01","address":format!("{} E2",module.tag),"station":1,"slot":0}});
    let assign = |w: &mut Workspace, code: &str, channel: &str| command(w, "plc.assign", &format!("aktion=zuweisen;station=1;steckplatz=0;kanal={channel};dp={code}.PU001.R01;verschieben=ja"));
    if scenario == "neighbour" {
        assign(&mut w, "H01", "E3");
        assign(&mut w, "H02", "E2");
    } else {
        assign(&mut w, "H01", "E2");
    }
    let inspect = |w: &mut Workspace, id| {
        assert_eq!(w.doc.project.is_some(), format == "native");
        assert_eq!(w.doc.twin.is_some(), format == "linked");
        finding(w, id, client)
    };
    let task = approve(&mut w, &brief);
    let first = inspect(&mut w, task);
    assert_eq!(input_graph, super::physical::observe(&w, "heating"));
    if scenario == "neighbour" {
        assert_eq!(first["status"], "failed");
        assign(&mut w, "H02", "E4");
        assign(&mut w, "H01", "E2");
    }
    let repaired = inspect(&mut w, task);
    assert_eq!(repaired["status"], "verified");
    assert_eq!(input_graph, super::physical::observe(&w, "heating"));
    w.save().unwrap();
    assert_eq!(input_graph, super::physical::observe(&w, "heating"));
    let saved = inspect(&mut w, task);
    drop(w);
    let mut w = Workspace::open(&path);
    let task = approve(&mut w, &brief);
    let reopened = inspect(&mut w, task);
    assert_eq!(repaired, saved);
    assert_eq!(saved, reopened);
    json!({"handoff":super::handoff::check(w,"heating",input_graph),"request":brief["binding"],"first":first,"repaired":repaired,"saved":saved,"reopened":reopened})
}

pub(super) fn point(row: &Value, station: u32, channel: Option<&str>, verified: bool) -> bool {
    let p = &row["observed"];
    if row["status"] != if verified { "verified" } else { "failed" }
        || p["kind"] != "point"
        || p["io"] != "DI"
        || p["key"] != "H01.PU001.R01"
        || !p["id"].is_string()
        || row["objects"] != json!([p["id"]])
    {
        return false;
    }
    let Some(channel) = channel else { return p["channels"] == json!([]) };
    p["channels"] == json!([{"station":station,"slot":0,"device":"H01.PU001","module":format!("-{}D1",989+station),"channel":channel,"terminals":[&channel[1..]]}])
}

pub(super) fn consistent(key: &str, v: &Value) -> bool {
    let conflict = key.contains("/conflict/");
    point(&v["first"], 1, Some(if conflict { "E3" } else { "E2" }), !conflict) && point(&v["saved"], 1, Some("E2"), true) && v["repaired"] == v["saved"] && (conflict || v["first"] == v["saved"])
}
