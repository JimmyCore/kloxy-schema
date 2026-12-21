//! One reviewed feedback circuit, point and principle path on the same private drawing.
use kxcore::{exec_arg, Workspace};
use kxmodel::{
    edit::{Edit, Wires},
    Class,
};
use serde_json::{json, Value};

fn call(w: &mut Workspace, task: u64, name: &str, input: Value) -> Value {
    use kxkxp::store::SheetRead;
    w.doc.kloxy.as_mut().unwrap().trace_sheet_reads();
    let result = w.ai_tool(task, name, &input).unwrap_or_else(|reason| panic!("{name}: {reason}")).0;
    let reads = w.doc.kloxy.as_mut().unwrap().take_sheet_reads();
    let pages = reads
        .iter()
        .map(|e| match e {
            SheetRead::Graph(id) | SheetRead::Batch(id) => id.as_u32(),
        })
        .collect::<std::collections::BTreeSet<_>>();
    eprintln!("feedback {name} {} {} {}", serde_json::to_vec(&input).unwrap().len(), serde_json::to_vec(&result).unwrap().len(), pages.len());
    result
}

fn command(w: &mut Workspace, name: &str, args: &str) {
    let result = exec_arg(w, name, Some(args));
    assert!(result.ok, "{name} {args}: {}", result.message);
}

fn approve(w: &mut Workspace, brief: &Value) -> u64 {
    let task = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == task).unwrap().ctx_page = 102;
    let raw = brief.to_string();
    let view: Value = serde_json::from_str(&w.ai_draft_review(task, &raw, None).unwrap()).unwrap();
    assert_eq!(view["blockers"], json!([]), "{view}");
    w.ai_draft_review(task, &raw, Some(view["token"].as_str().unwrap().into())).unwrap();
    task
}

fn run(linked: bool, school: bool) {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, sample, _plc) = crate::sps::feedback_station(linked);
    let _firm = kxcore::projdata::CompanyDirHere::enter(sample.firma());
    super::engineering_plants::write_catalog(&sample.firma().join("Katalog"));
    assert_eq!(w.doc.twin.is_some(), linked);
    if school {
        let manifest: Value = serde_json::from_str(include_str!("../ki/checked-draft.json")).unwrap();
        super::engineering_sheets::school_change(&mut w, &manifest["expected"]);
    }
    for code in ["H01", "H02"] {
        w.doc.engineering_plant_make(&super::engineering_plants::new_plant(code, "wired")).unwrap();
    }
    let path = w.doc.project_path().unwrap().clone();
    let sym = w.doc.model(100).unwrap().devices.iter().find(|d| d.tag().is_empty() && d.placement.is_some()).unwrap().placement.unwrap();
    let paper = w.doc.header(105).unwrap().paper;
    let (x, y) = (paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.7);
    command(&mut w, "pr.chain", &format!("prinzip=100:{sym};aks=H01.PU001;blatt=105;x={x};y={y}"));
    let assign = |w: &mut Workspace, channel: &str| command(w, "plc.assign", &format!("aktion=zuweisen;station=1;steckplatz=0;kanal={channel};dp=H01.PU001.R01;verschieben=ja"));
    assign(&mut w, "E2");
    let station = kxcore::plc::overview(&w).stations.into_iter().find(|s| s.id == 1).unwrap();
    let module = station.slots.iter().find(|s| s.slot == 0).unwrap().module.as_ref().unwrap();
    let address = format!("{} E2", module.tag);
    let setup = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == setup).unwrap().ctx_page = 102;
    let symbol = w.doc.book.search("schütz -11", false, 3).first().unwrap().id.clone();
    for x in [300, 500, 700] {
        call(&mut w, setup, "place_symbol", json!({"symbol_id":symbol,"x":x,"y":400,"free":true}));
    }
    w.accept_proposal_with(true).unwrap();
    let sheet = w.doc.model(102).unwrap();
    let terminal = sheet.devices.iter().find(|d| d.class == Class::Terminal && !d.tag().is_empty()).unwrap();
    crate::projekt::apply_edit(&mut w, 102, |sheet| Edit::Move { sheet, ids: terminal.members.clone(), by: [0., 10.], wires: Wires::Follow });
    let drawing = w.doc.model(102).unwrap();
    let moved = drawing.devices.iter().find(|d| d.id == terminal.id).unwrap();
    assert_ne!(moved.at, terminal.at);
    let device = |suffix: &str| drawing.devices.iter().find(|d| d.tag().ends_with(suffix)).unwrap();
    let (wrong, send, receive) = (device("K2"), device("K3"), device("K4"));
    let pin = send.pins.iter().find(|p| !p.name.is_empty()).unwrap();
    let other = wrong.pins.iter().find(|p| p.name == pin.name).unwrap();
    let mut brief = json!({"plants":["H01"],"binding":{"source":"H01/PU001","key":"H01.PU001.R01","address":address},
        "keep":[{"page":102,"tag":moved.tag()}],
        "clauses":[{"origin":"request","reference":"feedback","requirement":{"circuit":{"page":102,"tag":send.tag(),"source":"feedback","symbol":send.symbol_name,
            "links":{(pin.name.clone()):[{"page":102,"tag":receive.tag(),"pin":pin.name}]}}}}]});
    let inspect = |w: &mut Workspace, task| call(w, task, "engineering_review", json!({}))["findings"].clone();
    let task = approve(&mut w, &brief);
    let first = inspect(&mut w, task);
    assert_eq!(first[1]["status"], "verified", "{first}");
    let point = first[1]["objects"][0].as_str().unwrap();
    let equipment = call(&mut w, task, "read_project", json!({"what":"equipment","of":point}));
    let details = equipment["items"][0]["details"].as_array().unwrap();
    let port = details.iter().find(|v| v["kind"] == "port" && v["peers"][0].is_number() && v["media"][0].is_string()).expect("connected principle port");
    brief["clauses"].as_array_mut().unwrap().push(json!({"origin":"protected","reference":"principle","requirement":{"medium":{
        "aggregate":point,"page":100,"port":port["pin"],"peer":port["peers"][0],"medium":port["media"][0]}}}));
    let task = approve(&mut w, &brief);
    let search = json!({"page":102,"reference":"H01/PU001","role":"feedback"});
    let options = call(&mut w, task, "engineering_comparable", search);
    assert!(options["items"].as_array().unwrap().iter().any(|p| p["key"] == "H02.PU001.R01"));
    let original_wires = drawing.wires.clone();
    call(&mut w, task, "draw_wire", json!({"points":[pin.at,other.at]}));
    crate::ki::user_note(&mut w, 104, "Handänderung H01").unwrap();
    w.discard_proposal().unwrap();
    assert_eq!(w.doc.model(102).unwrap().wires, original_wires);
    assign(&mut w, "E3");
    assert_eq!(inspect(&mut w, task)[2]["status"], "failed");
    assert!(w.ai_tool(task, "engineering_generate", &json!({"codes":["H01"],"preview":true})).is_err());
    assign(&mut w, "E2");
    let mut bad = brief.clone();
    bad["clauses"][1]["requirement"]["medium"]["peer"] = json!(u32::MAX);
    let fault = approve(&mut w, &bad);
    call(&mut w, fault, "draw_wire", json!({"points":[pin.at,other.at]}));
    assert_eq!(inspect(&mut w, fault)[1]["status"], "failed");
    assert!(w.accept_proposal_with(true).is_err());
    w.discard_proposal().unwrap();
    let task = approve(&mut w, &brief);
    let files = kxtest::Temp::new("reviewed-feedback");
    w.ai.tasks_dir = Some(files.join("tasks"));
    assert!(w.ai_persist().is_empty());
    w.ai.sessions.retain(|s| s.id != task);
    w.ai_open_task(task).unwrap();
    call(&mut w, task, "draw_wire", json!({"points":[pin.at,other.at]}));
    let shown = w.ai_snapshot();
    assert_eq!(shown.proposal.as_ref().unwrap().session, task);
    let review = call(&mut w, task, "engineering_review", json!({}));
    assert_eq!(review["findings"][0]["status"], "failed", "{review}");
    assert!(w.accept_proposal().is_err());
    call(&mut w, task, "engineering_repair", json!({"reference":"feedback","revision":review["revision"]}));
    let verified = |rows: &Value| assert!(rows.as_array().unwrap().iter().all(|r| r["status"] == "verified"), "{rows}");
    let repaired = inspect(&mut w, task);
    verified(&repaired);
    let mut effort = kxagents::effort::Effort::default();
    w.ai.sessions.iter().find(|s| s.id == task).unwrap().draft.report(&mut effort);
    assert_eq!((effort.first_submitted_ok, effort.first_shown_ok, effort.repairs_before_display, effort.retries, effort.reviewed_ok), (Some(false), Some(false), Some(0), Some(0), None));
    w.accept_proposal().unwrap();
    assert!(w.undo());
    assert!(w.redo());
    w.save().unwrap();
    let saved = inspect(&mut w, task);
    verified(&saved);
    drop(w);
    let mut w = Workspace::open(&path);
    let task = approve(&mut w, &brief);
    let checked = call(&mut w, task, "engineering_review", json!({}));
    verified(&checked["findings"]);
    let stages = [&review["findings"], &repaired, &saved, &checked["findings"]];
    for rows in stages {
        assert_eq!(rows.as_array().unwrap().len(), brief["clauses"].as_array().unwrap().len() + 2);
        assert_eq!(rows[2]["reference"], brief["binding"]["source"]);
        assert_eq!(rows[3]["reference"], format!("Blatt 102 · {} · {}", moved.tag(), moved.id.as_u32()));
        for (clause, row) in brief["clauses"].as_array().unwrap().iter().zip(rows.as_array().unwrap()) {
            assert_eq!(clause["reference"], row["reference"]);
            assert!(!row["observed"].is_null());
        }
    }
    assert_eq!(saved, repaired, "Saving must retain the reviewed evidence");
    assert_eq!(checked["findings"], saved, "A cold read must agree with the saved checks");
    let result = call(&mut w, task, "engineering_repair", json!({"reference":"feedback","revision":checked["revision"]}));
    assert_eq!(result["changed"], false);
    assert!(!w.proposal_open());
    assert_eq!(w.doc.model(102).unwrap().devices.iter().find(|d| d.tag() == moved.tag()).unwrap().at, moved.at);
    assert!(w.doc.model(104).unwrap().texts.iter().any(|text| text.text == "Handänderung H01"));
    if linked {
        use crate::projekt::twin::{in_macschema, move_motor, save_twin_only, snapshot};
        move_motor(&mut w, [0., 30.]);
        save_twin_only(&mut w);
        drop(w);
        in_macschema(sample.path(), [20., 0.]);
        let mut w = Workspace::open(sample.path());
        assert_eq!(w.info().twin_conflicts, 1);
        let before = snapshot(sample.path());
        assert!(kxcore::exec(&mut w, "file.save").ok);
        assert_eq!(before, snapshot(sample.path()), "external changes must not be overwritten");
    }
}

#[test]
fn feedback_native_school() {
    run(false, true)
}
#[test]
fn feedback_native_retrofit() {
    run(false, false)
}
#[test]
fn feedback_linked_school() {
    run(true, true)
}
#[test]
fn feedback_linked_retrofit() {
    run(true, false)
}
