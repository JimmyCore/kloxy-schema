//! One reviewed feedback circuit, point and principle path on the same private drawing.
mod branches;
mod checks;
mod controls;
mod handoff;
mod large;
mod matrix;
mod neighbour;
mod physical;
mod products;
mod rating;
mod school;
mod score;
mod training;
mod transfer;
mod views;
mod workshop;
use kxcore::{exec_arg, Workspace};
use kxmodel::{
    edit::{Edit, Wires},
    Class,
};
use serde_json::{json, Value};

fn measured_call(metrics: &std::cell::RefCell<Vec<Value>>, w: &mut Workspace, task: u64, name: &str, input: Value) -> Value {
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
    metrics.borrow_mut().push(
        json!({"tool":name,"input_bytes":serde_json::to_vec(&input).unwrap().len(),"output_bytes":serde_json::to_vec(&result).unwrap().len(),"read_events":reads.len(),"distinct_sheets":pages.len()}),
    );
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

fn run(linked: bool, school: bool, automatic: bool) -> Value {
    let started = std::time::Instant::now();
    let metrics = std::cell::RefCell::new(Vec::new());
    let call = |w: &mut Workspace, task: u64, name: &str, input: Value| measured_call(&metrics, w, task, name, input);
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
    let mut brief = json!({"plants":["H01"],"binding":{"source":"H01/PU001","key":"H01.PU001.R01","address":address,"station":1,"slot":0},
        "keep":[{"page":102,"tag":moved.tag()}],
        "clauses":[{"origin":"request","reference":"feedback","requirement":{"circuit":{"page":102,"tag":send.tag(),"source":"feedback","symbol":send.symbol_name,
            "links":{(pin.name.clone()):[{"page":102,"tag":receive.tag(),"pin":pin.name}]}}}}]});
    let inspect = |w: &mut Workspace, task| call(w, task, "engineering_review", json!({}))["findings"].clone();
    let endpoints = json!([{"page":102,"tag":send.tag(),"pin":pin.name},{"page":102,"tag":receive.tag(),"pin":pin.name}]);
    let mut absent = brief.clone();
    absent["clauses"][0]["requirement"] = json!({"path":{"pins":endpoints,"forbidden":false}});
    let missing = approve(&mut w, &absent);
    assert_ne!(inspect(&mut w, missing)[0]["status"], "verified");
    let task = approve(&mut w, &brief);
    let first = inspect(&mut w, task);
    assert_eq!(first[1]["status"], "verified", "{first}");
    for field in ["station", "slot"] {
        let mut incorrect = brief.clone();
        incorrect["binding"][field] = json!(2);
        let wrong_assignment = approve(&mut w, &incorrect);
        assert_eq!(inspect(&mut w, wrong_assignment)[1]["status"], "failed");
    }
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
    let suite = kxcore::ai::evidence::assertions::Suite::freeze(&w, task).unwrap();
    call(&mut w, task, "draw_wire", json!({"points":[pin.at,other.at]}));
    let shown = w.ai_snapshot();
    assert_eq!(shown.proposal.as_ref().unwrap().session, task);
    let review = call(&mut w, task, "engineering_review", json!({}));
    assert_eq!(review["findings"][0]["status"], "failed", "{review}");
    assert!(w.accept_proposal().is_err());
    let failed = suite.assess(&mut w, task).unwrap();
    assert!(!failed.passed());
    assert!(suite.repair(&mut w, "old", "feedback").is_err());
    assert!(suite.repair(&mut w, &failed.revision, "principle").is_err());
    let scope = std::collections::BTreeSet::from([(102, send.symbol)]);
    let ids = std::collections::BTreeSet::from([send.symbol]);
    let view = kxcore::ai::visual::View { page: 102, revision: review["revision"].as_str().unwrap(), objects: &ids, rect: [send.at[0] - 100., send.at[1] - 100., 200., 200.] };
    let stop = std::sync::atomic::AtomicBool::new(false);
    assert!(w.reviewed_image(task, &view, &Default::default(), &stop).is_err());
    let cancelled = std::sync::atomic::AtomicBool::new(true);
    assert!(w.reviewed_image(task, &view, &scope, &cancelled).is_err());
    let overview = w.reviewed_overview(task, view.page, view.revision, &scope, &stop).unwrap();
    assert!(!overview.svg.contains(&moved.tag()));
    let before = w.reviewed_image(task, &view, &scope, &stop).unwrap();
    assert!(!before.svg.contains(&moved.tag()));
    if automatic {
        use kxcore::ai::evidence::assertions::Stop;
        assert!(suite.repair_until_checked(&mut w, "stale", 1).is_err());
        let cancelled = suite.repair_guarded(&mut w, &failed.revision, 3, || false).unwrap();
        assert_eq!(cancelled.stop, Stop::Cancelled);
        assert_eq!(cancelled.initial.revision, failed.revision);
        assert_eq!(cancelled.assessment.revision, failed.revision);
        assert!(cancelled.attempted.is_empty());
        let exhausted = suite.repair_until_checked(&mut w, &failed.revision, 0).unwrap();
        assert_eq!(exhausted.stop, Stop::Budget);
        assert!(exhausted.attempted.is_empty());
        let fixed = suite.repair_until_checked(&mut w, &failed.revision, 1).unwrap();
        assert_eq!(fixed.stop, Stop::Verified);
        assert!(!fixed.initial.passed());
        assert_eq!(fixed.initial.revision, failed.revision);
        assert!(!fixed.initial.source_revision.is_empty());
        assert!(fixed.initial.findings.iter().all(|f| !f.field.is_empty()));
        assert_eq!(fixed.attempted, ["feedback"]);
        let repeat = suite.repair_until_checked(&mut w, &fixed.assessment.revision, 1).unwrap();
        assert_eq!(repeat.stop, Stop::Verified);
        assert!(repeat.attempted.is_empty());
    } else {
        call(&mut w, task, "engineering_repair", json!({"reference":"feedback","revision":review["revision"]}));
    }
    assert!(w.reviewed_image(task, &view, &scope, &stop).is_err());
    let latest = call(&mut w, task, "engineering_review", json!({}));
    let current = kxcore::ai::visual::View { revision: latest["revision"].as_str().unwrap(), ..view };
    let after = w.reviewed_image(task, &current, &scope, &stop).unwrap();
    assert!(before.compare(&before).is_err());
    let visuals = before.compare(&after).unwrap();
    assert_eq!(visuals["connectivity"], "unchecked");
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
    assert!(suite.assess(&mut w, task).unwrap().passed());
    let checked = call(&mut w, task, "engineering_review", json!({}));
    verified(&checked["findings"]);
    use kxcore::ai::evidence::{control::RunContact, Status};
    let command_end: kxsdk::api::tools::Endpoint = serde_json::from_value(endpoints[0].clone()).unwrap();
    let mut contact = RunContact {
        source: "heating/2".into(),
        point: serde_json::from_value(json!(point)).unwrap(),
        key: "H01.PU001.R01".into(),
        station: 1,
        slot: 0,
        channel: "E2".into(),
        command: command_end.clone(),
        path: Vec::new(),
    };
    let missing = contact.assess(&mut w, task);
    assert!(missing.status == Status::Unverified);
    contact.path = serde_json::from_value(endpoints.clone()).unwrap();
    let echo = contact.assess(&mut w, task);
    assert!(echo.status == Status::Failed && echo.field == "commandEcho");
    contact.command.tag = wrong.tag();
    let unrelated = contact.assess(&mut w, task);
    assert!(unrelated.status == Status::Failed && unrelated.field == "input");
    let mut physical = brief.clone();
    physical["clauses"][0]["requirement"] = json!({"path":{"pins":endpoints,"forbidden":false}});
    let path_task = approve(&mut w, &physical);
    assert!(suite.assess(&mut w, path_task).is_err());
    assert_eq!(inspect(&mut w, path_task)[0]["status"], "verified");
    physical["clauses"][0]["requirement"]["path"]["forbidden"] = json!(true);
    let forbidden = approve(&mut w, &physical);
    assert_eq!(inspect(&mut w, forbidden)[0]["status"], "failed");
    physical["clauses"][0]["requirement"]["path"]["pins"][1]["tag"] = json!(wrong.tag());
    physical["clauses"][0]["requirement"]["path"]["forbidden"] = json!(false);
    let swapped = approve(&mut w, &physical);
    assert_ne!(inspect(&mut w, swapped)[0]["status"], "verified");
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
    let attempt = json!({"mode":"offlineReplay","build":std::env::var("KLOXY_CANDIDATE").unwrap_or_else(|_|"local".into()),
        "path":"builtin","model":null,"tools":env!("CARGO_PKG_VERSION"),"profile":inputs()["profile"],"attempt":1,
        "initial":visuals["initial"],"displayed":kxdocs::versions::digest(review["findings"].to_string().as_bytes()),
        "final_revision":checked["revision"],"elapsedMs":started.elapsed().as_millis(),"calls":metrics.borrow().len(),
        "repairs":effort.repairs_before_display,"reviewed":false});
    json!({"attempt":attempt,"format":if linked {"linked"} else {"native"}, "case":if school {"school"}else{"retrofit"},
        "control":{"missing":missing,"echo":echo,"unrelated":unrelated},"expected":brief,"visuals":visuals,"protected_at":moved.at,"first_displayed":review["findings"],"repaired":repaired,"saved":saved,"reopened":checked["findings"],
        "first_shown_ok":effort.first_shown_ok,"repairs_before_display":effort.repairs_before_display,"model_cost":null,"operations":metrics.into_inner()})
}

fn inputs() -> Value {
    let cases: Value = std::env::var_os("KLOXY_CASES_FILE")
        .map(|p| serde_json::from_slice(&kxkxp::io::read_limited(std::path::Path::new(&p)).expect("frozen cases")).expect("invalid case definitions"))
        .unwrap_or_else(|| json!({}));
    assert!(cases.is_object());
    json!({"cases":cases,"profile":kxdocs::versions::digest(include_bytes!("../../../../../../docs/reference/schema-norms.md")),
        "presets":kxcore::ai::evidence::training::PRESETS,
        "reference_jobs":kxdocs::versions::digest(include_bytes!("reference_jobs.json")),
        "brief":kxdocs::versions::digest(include_bytes!("../ki/checked-draft.json"))})
}

fn visual_binding(visuals: &Value) -> String {
    let pair = json!([visuals["before"], visuals["after"], visuals["requested"], visuals["initial"], visuals["repaired"]]);
    kxdocs::versions::digest(pair.to_string().as_bytes())
}

fn observations_match(run: &Value) -> bool {
    let required = &run["expected"];
    let rows = &run["reopened"];
    let circuit = &required["clauses"][0]["requirement"]["circuit"];
    let medium = &required["clauses"][1]["requirement"]["medium"];
    let binding = &required["binding"];
    let port = &rows[1]["observed"][0];
    let point = &rows[2]["observed"];
    let channel = &point["channels"][0];
    let placement = &rows[3]["observed"];
    let before = &run["visuals"]["before"];
    let after = &run["visuals"]["after"];
    circuit["links"] == json!({"A1":[{"page":102,"tag":"-102K4","pin":"A1"}]})
        && rows[0]["observed"]["links"] == circuit["links"]
        && rows[0]["observed"]["symbol"] == circuit["symbol"]
        && port["connected"] == true
        && port["page"] == medium["page"]
        && port["pin"] == medium["port"]
        && port["peers"].as_array().is_some_and(|v| v.contains(&medium["peer"]))
        && port["media"].as_array().is_some_and(|v| v.contains(&medium["medium"]))
        && point["key"] == "H01.PU001.R01"
        && point["key"] == binding["key"]
        && point["io"] == "DI"
        && point["channels"].as_array().is_some_and(|v| v.len() == 1)
        && channel["station"] == binding["station"]
        && channel["slot"] == binding["slot"]
        && channel["channel"] == "E2"
        && channel["module"] == "-990D1"
        && binding["address"] == "-990D1 E2"
        && placement["at"].is_array()
        && placement["at"] == run["protected_at"]
        && placement["labels"][0] == required["keep"][0]["tag"]
        && run["visuals"]["binding"] == visual_binding(&run["visuals"])
        && before["revision"].is_string()
        && after["revision"].is_string()
        && before["revision"] != after["revision"]
        && before["revision"] == run["visuals"]["initial"]
        && after["revision"] == run["visuals"]["repaired"]
        && before["rect"] == after["rect"]
        && before["objects"] == run["visuals"]["requested"]
        && after["objects"] == before["objects"]
        && [before, after].iter().all(|v| {
            v["page"] == 102
                && v["scale"] == 1.0
                && v["printDigest"].as_str().is_some_and(|d| !d.is_empty())
                && v["printBytes"].as_u64().is_some_and(|n| (1..=1_048_576).contains(&n))
                && v["digest"].is_string()
                && v["bytes"].as_u64().is_some_and(|n| n > 0)
        })
}

// Keep the original observations outside the mutable JSON under test.
struct Capture {
    development: Value,
    training: Value,
}

fn consistent(report: &Value, candidate: &str, coverage: &Value, capture: &Capture) -> bool {
    if candidate.trim().is_empty()
        || report["version"] != 10
        || !large::consistent(&report["bounded"])
        || !training::consistent(&report["training"])
        || report["training"] != capture.training
        || !views::consistent(&report["views"])
        || report["coverage"] != *coverage
        || report["scope"] != "H01"
        || report["candidate"] != candidate
        || report["release"] != "open"
        || report["inputs"] != inputs()
        || !matrix::consistent(&report["development"], &report["not_run"], candidate, &report["developmentCounts"])
        || report["development"] != capture.development
    {
        return false;
    }
    let Some(rows) = report["runs"].as_array() else { return false };
    rows.len() == 4
        && ["native", "linked"].iter().all(|&format| {
            ["school", "retrofit"].iter().all(|&case| {
                rows.iter().any(|r| {
                    r["format"] == format
                        && r["case"] == case
                        && r["operations"].as_array().is_some_and(|ops| ops.iter().any(|op| op["tool"] == "engineering_repair"))
                        && r["control"]["missing"]["status"] == "unverified"
                        && r["control"]["echo"]["field"] == "commandEcho"
                        && r["control"]["echo"]["status"] == "failed"
                        && observations_match(r)
                        && r["first_shown_ok"] == false
                        && r["first_displayed"][0]["status"] == "failed"
                        && r["saved"] == r["repaired"]
                        && r["reopened"] == r["saved"]
                        && r["reopened"].as_array().is_some_and(|checks| {
                            checks.len() == 4
                                && checks.iter().all(|c| c["status"] == "verified" && !c["observed"].is_null())
                                && r["expected"]["clauses"].as_array().is_some_and(|clauses| clauses.len() == 2 && clauses.iter().zip(checks).all(|(a, b)| a["reference"] == b["reference"]))
                        })
                })
            })
        })
}

#[test]
fn automatic_repair_rechecks_neighbours_after_reopen() {
    for linked in [false, true] {
        assert!(observations_match(&run(linked, true, true)));
    }
}

#[test]
fn feedback_release_comparison() {
    let candidate = std::env::var("KLOXY_CANDIDATE").unwrap_or_else(|_| "local".into());
    let bounded = large::collect();
    assert!(large::consistent(&bounded), "{bounded}");
    let runs: Vec<_> = [(false, true), (false, false), (true, true), (true, false)].into_iter().map(|(linked, school)| run(linked, school, false)).collect();
    let mut coverage = super::release::coverage(&candidate, &inputs());
    let development = matrix::collect(&candidate);
    let pending = super::reference_jobs::required_cases().into_iter().filter(|key| development.get(key).is_none()).collect::<Vec<_>>();
    assert!(pending.is_empty());
    assert_eq!(development.as_object().unwrap().len(), 120);
    let summary = matrix::counts(&development, &candidate);
    for (id, row) in development.as_object().unwrap() {
        assert_ne!(row["assessment"]["status"], "failed", "{id} {}", row["assessment"]);
    }
    assert!(matrix::consistent(&development, &json!(pending), &candidate, &summary), "{summary}");
    assert_eq!(summary, json!({"passed":120,"partial":0,"failed":0,"unrun":0}));
    for (key, row) in development.as_object().unwrap() {
        assert_eq!(row["assessment"]["outcome"] == "refused", key.starts_with("combined/partial/"), "{key}");
    }
    matrix::mutations(&development, &candidate);
    let capture = Capture { development, training: training::collect(&coverage) };
    super::release::reconcile_local(&mut coverage, &summary, &capture.training);
    let report = json!({"version":10,"developmentCounts":summary,"bounded":bounded,"development":capture.development,"training":capture.training,"views":views::reopened_heating_views(),"coverage":coverage,"inputs":inputs(),"not_run":pending,"candidate":candidate,"scope":"H01","release":"open","runs":runs});
    assert!(training::consistent(&report["training"]));
    training::mutations(&report["training"]);
    assert!(consistent(&report, &candidate, &coverage, &capture));
    assert!(!consistent(&report, &format!("{candidate}-stale"), &coverage, &capture));
    let mut changed = report.clone();
    let checks = changed["training"]["h01-ch"]["independent"]["checks"].as_array_mut().unwrap();
    let warning = checks.iter_mut().find(|r| r["field"] == "print.warnings" && r["object"] == "102").unwrap();
    warning["observed"] = json!([]);
    warning["status"] = json!("verified");
    warning["severity"] = json!("info");
    if changed != report {
        assert!(!consistent(&changed, &candidate, &coverage, &capture));
    }
    for pointer in [
        "/developmentCounts/partial",
        "/development/heating~1normal~1native~1agent/expected/roles",
        "/bounded/unchanged",
        "/training/combined-ch/independent/checks/0/revision",
        "/training/h01-ch/independent/engineeringRelease",
        "/training/combined-ch/drawing/paths/0/pin",
        "/training/l01-compact/drawing/paths/4/endpoint",
        "/training/combined-compact/drawing/paths/5/field",
        "/training/k01-compact/lists/kabel/csv",
        "/training/r01-ch/lists/klemmen/table/rows",
        "/training/k01-ch/lists/stueck/table/kind",
        "/training/l01-ch/lists/datenpunkte/table/records/0",
        "/training/r01-compact/drawing/revision",
        "/training/h01-ch/drawing/issued",
        "/views/h01-ch",
        "/views/h01-compact/feedback/control/observed/channelLink/endpoint",
        "/views/h01-ch/feedback/control/observed/path/0/endpoint",
        "/views/h01-ch/feedback/issued",
        "/views/h01-compact/missing/status",
        "/views/h01-ch/unlinked/status",
        "/coverage/eligible",
        "/coverage/accepted",
        "/release",
        "/bounded/loaded",
        "/not_run",
        "/development/combined~1normal~1linked~1desktop/expected/required",
        "/development/ventilation~1normal~1standalone~1desktop/observation/saved",
        "/development/cooling~1partial~1linked~1agent/observation/first",
        "/development/combined~1conflict~1native~1agent/observation/stale",
        "/development/heating~1conflict~1native~1agent/observation/first/status",
        "/development/heating~1unseen~1native~1agent/observation/first/article",
        "/development/heating~1partial~1linked~1desktop/observation/reopened/unrated",
        "/development/rooms~1normal~1native~1agent/observation/saved",
        "/development/rooms~1partial~1linked~1desktop/case",
        "/development/rooms~1unseen~1standalone~1agent/candidate",
        "/development/rooms~1conflict~1linked~1desktop/observation/excluded",
        "/inputs/brief",
        "/runs/0/visuals/after/objects",
        "/runs/0/visuals/after/scale",
        "/runs/0/visuals/after/printDigest",
        "/runs/0/visuals/after/printBytes",
        "/runs/1/visuals/after/revision",
        "/runs/2/visuals/before/rect",
        "/runs/0/operations",
        "/runs/0",
        "/runs/1/reopened/0/observed",
        "/runs/2/first_displayed/0/status",
        "/runs/3/saved",
    ] {
        let mut bad = report.clone();
        *bad.pointer_mut(pointer).unwrap() = json!("verified");
        assert!(!consistent(&bad, &candidate, &coverage, &capture), "{pointer}");
    }
    for path in ["/0/observed/links", "/1/observed/0/connected", "/2/observed/channels/0/channel", "/3/observed/at"] {
        let mut bad = report.clone();
        for stage in ["repaired", "saved", "reopened"] {
            *bad["runs"][0][stage].pointer_mut(path).unwrap() = Value::Null;
        }
        assert!(!consistent(&bad, &candidate, &coverage, &capture), "{path}");
    }
    if let Some(path) = std::env::var_os("KLOXY_COMPARISON_REPORT") {
        let file = std::fs::File::create_new(path).unwrap();
        serde_json::to_writer(&file, &report).unwrap();
        file.sync_all().unwrap();
    }
    println!("KLOXY_H01 {report}");
}
