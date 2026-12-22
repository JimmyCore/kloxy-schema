use kxcore::{
    ai::evidence::{heating::review, Status},
    jobs::HeatingJob,
    Workspace,
};
use kxmodel::edit::{Edit, Wires};
use serde_json::{json, Value};

pub(super) fn reopened_heating_views() -> Value {
    let mut results = json!({});
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("verify-heating");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    for (preset, field) in [("h01-ch", 103), ("h01-compact", 503)] {
        drop(HeatingJob::open_example_copy(temp.path(), preset, preset).unwrap());
        let root = temp.path().join(preset);
        let drawing = root.join("Project.kxs");
        let mut w = Workspace::open(&drawing);
        let model = w.doc.model(field).unwrap();
        let terminal = model.devices.iter().find(|d| d.tag() == "X2").unwrap();
        let (id, at) = (terminal.id, terminal.pins[0].at);
        crate::projekt::apply_edit(&mut w, field, |sheet| Edit::Move { sheet, ids: vec![id], by: [0., 10.], wires: Wires::Follow });
        w.save().unwrap();
        drop(w);

        let before = crate::projekt::twin::snapshot(&root);
        let mut w = Workspace::open(&drawing);
        let report = review(&mut w, preset).unwrap();
        assert!(report.verified, "{}", serde_json::to_string(&report).unwrap());
        assert!(!report.issued);
        assert!(!report.gaps.is_empty());
        assert_eq!(report.records["rows"], 6);
        assert_eq!(report.control.observed["channelLink"]["matches"], true);
        assert!(!review(&mut w, if field == 103 { "h01-compact" } else { "h01-ch" }).unwrap().verified);
        let model = w.doc.model(field).unwrap();
        assert_eq!(model.devices.iter().find(|d| d.id == id).unwrap().pins[0].at, [at[0], at[1] + 10.]);
        let view = model.devices.iter().find(|d| d.tag() == "-D1").unwrap().id;
        let x2 = model.devices.iter().find(|d| d.id == id).unwrap().pins[0].id;
        let pump = model.devices.iter().find(|d| d.tag() == "PU001").unwrap();
        let pin = |name: &str| pump.pins.iter().find(|p| p.name == name).unwrap().at;
        let bridge = [(pin("S"), pin("R"))];
        assert!(crate::projekt::twin::changed(&before, &crate::projekt::twin::snapshot(&root)).is_empty());
        assert!(!w.doc.edit(field, |s| Ok(kxsdk::api::ops::add_wires(s, field, &bridge, None, false))).unwrap().value.is_empty());
        let short = review(&mut w, preset).unwrap();
        assert!(!short.verified);
        assert_eq!(short.control.status, Status::Failed);
        assert_eq!(short.control.field, "commandEcho");
        drop(w);
        let mut w = Workspace::open(&drawing);
        crate::projekt::apply_edit(&mut w, field, |sheet| Edit::SetPinName { sheet, pin: x2, name: "unknown".into() });
        let missing = review(&mut w, preset).unwrap();
        assert!(!missing.verified);
        assert_eq!(missing.control.status, Status::Unverified);
        assert_eq!(missing.control.field, "path");

        drop(w);
        let mut w = Workspace::open(&drawing);
        crate::projekt::apply_edit(&mut w, field, |sheet| Edit::LinkChannel { sheet, view, row: None });
        let unlinked = review(&mut w, preset).unwrap();
        assert!(!unlinked.verified);
        assert_eq!(unlinked.control.status, Status::Unverified);
        assert_eq!(unlinked.control.field, "channelLink");
        results[preset] = json!({"feedback":report,"unlinked":unlinked.control,"echo":short.control,"missing":missing.control,"protected":[at[0],at[1]+10.]});
    }
    results
}

pub(super) fn consistent(views: &Value) -> bool {
    views.as_object().is_some_and(|v| v.len() == 2)
        && [("h01-ch", 101), ("h01-compact", 501)].iter().all(|&(preset, page)| {
            let sample = &views[preset];
            let check = &sample["feedback"];
            let contact = &check["control"];
            let observed = &contact["observed"];
            let link = &observed["channelLink"];
            let channel = &observed["point"]["channels"][0];
            let path = &observed["path"];
            check["principle"] == page
                && check["issued"] == false
                && check["verified"] == true
                && check["linked"] == true
                && check["ports"] == true
                && check["list"] == true
                && check["records"]["rows"] == 6
                && check["records"]["records"].as_array().is_some_and(|r| r.len() == 6 && r.iter().all(Value::is_string))
                && check["gaps"].as_array().is_some_and(|a| !a.is_empty())
                && check["revision"].is_string()
                && check["revision"] == contact["revision"]
                && contact["status"] == "verified"
                && observed["point"]["key"] == "H01.PU001.R01"
                && observed["point"]["io"] == "DI"
                && channel["station"] == 1
                && channel["slot"] == 1
                && channel["channel"] == "E0"
                && channel["module"] == "-D1"
                && link["matches"] == true
                && link["box"].is_number()
                && link["box"] == link["endpoint"]
                && link["page"] == page + 2
                && path.as_array().is_some_and(|v| {
                    v.len() == 4
                        && v.iter()
                            .zip([("PU001", "R"), ("X2", "1a"), ("X2", "1b"), ("-D1", "0")])
                            .all(|(p, (tag, pin))| p["endpoint"] == json!({"page":page+2,"tag":tag,"pin":pin}) && p["wires"].as_array().is_some_and(|w| !w.is_empty()))
                })
                && sample["protected"] == json!([280., 390.])
                && sample["echo"]["status"] == "failed"
                && sample["echo"]["field"] == "commandEcho"
                && sample["unlinked"]["status"] == "unverified"
                && sample["unlinked"]["field"] == "channelLink"
                && sample["missing"]["status"] == "unverified"
                && sample["missing"]["field"] == "path"
        })
}

#[test]
fn public_drawing_reviews_refuse_a_broken_signal() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("drawing-reviews");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    for &preset in kxcore::ai::evidence::training::PRESETS.iter().filter(|name| !name.starts_with("h01-")) {
        let mut w = kxcore::jobs::open_training_copy(temp.path(), preset, preset).unwrap();
        let report = kxcore::ai::evidence::training::review(&mut w, preset).unwrap_or_else(|error| panic!("{preset}: {error}"));
        let path = &report.paths[0];
        let field = path.field;
        let model = w.doc.model(field).unwrap();
        let target = model.devices.iter().find(|d| d.tag() == path.endpoint).unwrap().id;
        crate::projekt::apply_edit(&mut w, field, |sheet| Edit::Delete { sheet, ids: vec![target] });
        w.save().unwrap();
        drop(w);
        let mut reopened = Workspace::open(&temp.path().join(preset).join("Project.kxs"));
        let error = kxcore::ai::evidence::training::review(&mut reopened, preset).err().unwrap();
        assert!(error.contains(&path.key), "{preset}: {error}");
    }
}
