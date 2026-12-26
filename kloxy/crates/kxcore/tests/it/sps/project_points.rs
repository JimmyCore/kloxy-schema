//! A data point of the project file is a demand of the PLC: a channel is bound to its key, the data point list shows
//! the channel, and the binding stays in the PLC project of the schematic.

use super::commands::built;
use kxcore::exec_arg;
use kxcore::listrows::NewRow;
use kxproject::{PointFunction, Project};

#[test]
fn a_channel_is_bound_to_a_data_point_of_the_project_file() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, p, _firm, _form, _page, _) = built("project-point");
    assert!(w.project_create().ok);
    let plant = Project::read(&p.path().with_extension("kxp")).unwrap().objects().plants.iter().map(|(_, x)| x.code.clone()).next().expect("a plant of the sample");
    let row = NewRow { plant: plant.clone(), aggregate: "PU001".into(), function: Some(PointFunction::Alarm), ..NewRow::default() };
    w.doc.list_row_add("datenpunkte", &row).expect("added");
    let key = format!("{plant}.PU001.A01");

    let demand = kxcore::plc::demands(&w).into_iter().find(|d| d.dp == key).expect("the data point is a demand of the PLC");
    assert_eq!(format!("{:?}", demand.class), "Di");
    let r = exec_arg(&mut w, "plc.assign", Some(&format!("aktion=zuweisen;station=1;steckplatz=0;kanal=E2;dp={key}")));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.starts_with(&format!("{key} auf ")), "{}", r.message);
    assert!(format!("{:?}", w.doc.plc_record().uses).contains(&format!("{plant}.PU001")), "the aggregate is the device of the channel");

    let list = w.doc.table_data("datenpunkte").unwrap();
    let col = |h: &str| list.headers.iter().position(|x| x == h).unwrap();
    let at = list.rows.iter().position(|r| r[col("Aggregat")] == "PU001" && r[col("Datenpunkt")] == "A01").expect("the row of the data point");
    assert!(list.rows[at][col("Steuergerät:Anschluss")].ends_with("E2"), "{:?}", list.rows[at]);
    assert_eq!(list.refs[at].objects.len(), 1);
}

#[test]
fn a_bound_channel_follows_its_data_point_and_is_set_free_when_the_point_goes() {
    use kxdocs::lists::{CellSet, ListField};
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, _form, _page, _) = built("project-point-follow");
    assert!(w.project_create().ok);
    let aggregate = |w: &kxcore::Workspace| w.doc.project.as_ref().unwrap().project.objects().data_points.iter().next().unwrap().1.aggregate.clone();
    let plant = w.doc.project.as_ref().unwrap().project.objects().plants.iter().map(|(_, x)| x.code.clone()).next().expect("a plant of the sample");
    let row = NewRow { plant: plant.clone(), aggregate: "PU001".into(), function: Some(PointFunction::Alarm), ..NewRow::default() };
    let id = w.doc.list_row_add("datenpunkte", &row).expect("added").object.unwrap();
    let r = exec_arg(&mut w, "plc.assign", Some(&format!("aktion=zuweisen;station=1;steckplatz=0;kanal=E2;dp={plant}.PU001.A01")));
    assert!(r.ok, "{}", r.message);
    let bound = |w: &kxcore::Workspace, key: &str| format!("{:?}", kxcore::plc::overview(w).stations).contains(&format!("\"{key}\""));
    assert!(bound(&w, &format!("{plant}.PU001.A01")));

    // a new aggregate: the channel follows the key in the same step
    let cell = |field, v: &str| CellSet { field, syms: vec![], value: v.into(), tag: None, wires: vec![], objects: vec![id], page: 0 };
    let out = w.list_set_cells(&[cell(ListField::Aggregate, "PU002")], false).unwrap();
    assert!(out.message.contains(&format!("folgt: {plant}.PU002.A01")), "{}", out.message);
    assert!(bound(&w, &format!("{plant}.PU002.A01")) && !bound(&w, &format!("{plant}.PU001.A01")));
    assert!(format!("{:?}", w.doc.plc_record().uses).contains(&format!("{plant}.PU002")), "the aggregate is the device of the channel");
    assert!(!kxcore::plc::overview(&w).findings.iter().any(|f| f.code == "PLC027"));
    // undo takes key and channel back together
    assert!(w.undo());
    assert!(bound(&w, &format!("{plant}.PU001.A01")));
    assert_eq!(aggregate(&w), "PU001");

    // the point goes: its channel is free
    let msg = w.doc.project_objects_remove(&[id]).unwrap();
    assert!(msg.contains("ist frei"), "{msg}");
    assert!(!bound(&w, &format!("{plant}.PU001.A01")));
    assert!(w.undo());
    assert!(bound(&w, &format!("{plant}.PU001.A01")), "undo binds it again");
}

#[test]
fn a_channel_bound_to_a_data_point_that_is_no_longer_there_is_a_finding() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, _form, _page, _) = built("project-point-gone");
    assert!(w.project_create().ok);
    let r = exec_arg(&mut w, "plc.assign", Some("aktion=zuweisen;station=1;steckplatz=0;kanal=E2;dp=ZZ.PU009.A01;klasse=DI"));
    assert!(r.ok, "{}", r.message);
    let f = kxcore::plc::overview(&w).findings.into_iter().find(|f| f.code == "PLC027").expect("the channel names a data point nobody has");
    assert!(f.message.contains("ZZ.PU009.A01") && f.message.contains("E2"), "{}", f.message);
}

#[test]
fn arc_h01_agent_and_editor_share_point_identity_and_history() {
    use serde_json::json;
    let _s = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, _, page, _) = built("arc-h01");
    assert!(w.project_create().ok);
    w.doc.engineering_rows_add("plant", vec![vec![("code".into(), "H01".into())]]).unwrap();
    let rev = w.doc.project_revision();
    let t = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().ctx_page = page;
    let args = json!({"kind":"data_point","rows":[{"plant":"H01","aggregate":"PU001","function":"A"}]});
    w.ai_set_mode(t, "fragen").unwrap();
    assert!(w.ai_tool(t, "engineering_rows_add", &args).is_err());
    assert_eq!(w.doc.project_revision(), rev);
    assert!(!w.proposal_open());
    w.ai_set_mode(t, "freigabe").unwrap();
    w.ai_tool(t, "engineering_rows_add", &args).unwrap();
    let point = |w: &kxcore::Workspace| {
        w.doc.project.as_ref().unwrap().project.objects().data_points.iter().find(|(_, d)| d.aggregate.starts_with("PU")).map(|(id, d)| (kxproject::ObjectId::from(id), d.aggregate.clone()))
    };
    let id = point(&w).unwrap().0;
    assert_ne!(w.doc.project_revision(), rev);
    w.accept_proposal().unwrap();
    assert!(w.undo());
    assert_eq!(point(&w), None);
    assert!(w.redo());
    assert_eq!(point(&w).unwrap().0, id);
    let plant = w.doc.project.as_ref().unwrap().project.objects().plants.iter().find(|(_, pl)| pl.code == "H01").unwrap().0;
    let unassigned = w.ga_board(plant).unwrap().protocol;
    let result = exec_arg(&mut w, "plc.assign", Some("aktion=zuweisen;station=1;steckplatz=0;kanal=E2;dp=H01.PU001.A01"));
    let assigned = w.ga_board(plant).unwrap().protocol;
    assert_ne!(assigned, unassigned);
    assert!(assigned.tests.iter().any(|t| t.definition.contains("E2")));
    assert!(!w.ga_save(unassigned.clone(), unassigned).ok);
    assert!(result.ok, "{}", result.message);
    let before = w.doc.plc_record();
    let lookup = w.ai_tool(t, "find_point", &json!({"tag":"H01.PU001.A01"})).unwrap().0;
    assert_eq!(lookup["binding"]["id"], id.code());
    assert_eq!(lookup["binding"]["channels"][0]["channel"], "E2");
    let edit = json!({"read_back":true,"cells":[{"object":id.code(),"key":"aggregate","was":"PU001","text":"PU002"}]});
    let t = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().ctx_page = page;
    // A writer may not use inline verification to bypass a restricted tool list.
    let agent = w.ai.agents.agents.iter_mut().find(|a| a.id == 1).unwrap();
    let tools = agent.tools.replace(vec!["engineering_cells_set".into()]);
    let denied = w.ai_tool(t, "engineering_cells_set", &edit).unwrap_err();
    assert!(denied.contains("engineering_table"), "{denied}");
    w.ai.agents.agents.iter_mut().find(|a| a.id == 1).unwrap().tools = tools;
    assert_eq!(point(&w), Some((id, "PU001".into())));
    assert_eq!(w.doc.plc_record(), before);
    assert!(!w.proposal_open());
    let child = w.ai_new_task(1).unwrap();
    let session = w.ai.sessions.iter_mut().find(|s| s.id == child).unwrap();
    session.parent = Some(t);
    session.ctx_page = page;
    session.area = Some([100., 100., 400., 600.]);
    assert!(w.ai_tool(child, "engineering_cells_set", &edit).is_err());
    assert_eq!(point(&w), Some((id, "PU001".into())));
    w.ai.sessions.iter_mut().find(|s| s.id == child).unwrap().area = None;
    w.ai_tool(child, "run_script", &json!({"code":format!("kx.engineering_cells_set({edit});")})).unwrap();
    assert_eq!(w.doc.proposal.current.as_ref().unwrap().session_id, t);
    assert_eq!(point(&w), Some((id, "PU002".into())));
    assert!(format!("{:?}", kxcore::plc::overview(&w).stations).contains("H01.PU002.A01"));
    let stale = w.ai_tool(t, "engineering_cells_set", &edit).unwrap_err();
    assert!(stale.contains("aggregate") && stale.contains("stale"), "{stale}");
    assert_eq!(point(&w), Some((id, "PU002".into())));
    w.discard_proposal().unwrap();
    assert_eq!(point(&w), Some((id, "PU001".into())));
    assert_eq!(w.doc.plc_record(), before);
    // A task losing permission cannot accept even via the forced finding override.
    let local = kxtest::Temp::new("local-point-review");
    w.ai.tasks_dir = Some(local.path().to_path_buf());
    let examples = |w: &mut kxcore::Workspace, session, action: serde_json::Value| -> serde_json::Value { serde_json::from_str(&w.ai_point_examples(session, &action.to_string()).unwrap()).unwrap() };
    assert!(w.ai_point_examples(t, r#""preview""#).is_err());
    examples(&mut w, t, json!({"development":{"wanted":"H01.PU003.A01"}}));
    let original_mode = w.ai.sessions.iter().find(|s| s.id == t).unwrap().mode;
    let start_revision = w.doc.project_revision();
    let result = w.ai_tool(t, "engineering_cells_set", &edit).unwrap().0;
    let proposal_revision = w.doc.project_revision();
    let change = w.doc.proposal.current.as_ref().unwrap().point_edits[0].clone();
    assert_eq!(result["read_back"][0]["text"], "PU002");
    let changed = w.ai_tool(t, "find_point", &json!({"tag":"H01.PU002.A01"})).unwrap().0;
    assert_eq!(changed["binding"]["id"], lookup["binding"]["id"]);
    assert_ne!(changed["revision"]["project"], lookup["revision"]["project"]);
    assert_eq!(result["point_changes"][0]["channel"]["channel"], "E2");
    w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().mode = kxagents::flow::Mode::Ask;
    assert!(w.accept_proposal_with(true).is_err());
    w.discard_proposal().unwrap();
    assert_eq!(point(&w), Some((id, "PU001".into())));
    // Aggregate rename must update both owners, even after saving and opening a new workspace.
    let aggregate = w.doc.engineering_rows_add("aggregate", vec![vec![("plant".into(), "H01".into()), ("code".into(), "PU".into()), ("number".into(), "001".into())]]).unwrap().0[0];
    let rename = json!({"cells":[{"object":aggregate.code(),"key":"number","was":"001","text":"003"}]});
    let task = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == task).unwrap().ctx_page = page;
    w.ai_tool(task, "engineering_cells_set", &rename).unwrap();
    assert_eq!(point(&w), Some((id, "PU003".into())));
    w.accept_proposal().unwrap();
    assert!(!w.review_point_correction(&change, "H01.PU003.A01", start_revision, proposal_revision));
    w.doc.corrections.enabled = true;
    assert!(w.review_point_correction(&change, "H01.PU003.A01", start_revision, proposal_revision));
    assert_eq!(w.doc.corrections.development(proposal_revision).unwrap().replay(), (false, true));
    w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().mode = kxagents::flow::Mode::Ask;
    assert!(w.ai_point_examples(t, r#""preview""#).is_err());
    w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().mode = original_mode;
    let preview = examples(&mut w, t, json!("preview"));
    assert!(!preview.to_string().contains("PU00"));
    assert_eq!(preview["preview"]["aliases"], json!([0, 1, 2, 2, 1, 1]));
    let token = preview["preview"]["token"].as_str().unwrap();
    assert!(w.ai_point_examples(t, r#"{"save":{"token":"expired"}}"#).is_err());
    assert_eq!(examples(&mut w, t, json!("list"))["ids"], json!([]));
    assert_eq!(examples(&mut w, t, json!({"save":{"token":token}}))["ids"], json!([token]));
    {
        let _other = kxcore::projdata::CompanyDirHere::enter(local.path().join("other-company"));
        assert_eq!(examples(&mut w, t, json!("list"))["ids"], json!([]));
    }
    let bound = |w: &kxcore::Workspace, tag: &str| w.doc.plc_record().uses.iter().any(|u| u.channel == "E2" && u.device == format!("H01.{tag}"));
    assert!(bound(&w, "PU003"));
    assert!(w.undo());
    assert!(bound(&w, "PU001"));
    assert_eq!(point(&w), Some((id, "PU001".into())));
    assert!(w.redo());
    assert!(bound(&w, "PU003"));
    w.save().unwrap();
    let path = w.doc.path.clone().unwrap();
    drop(w);
    let mut w = kxcore::Workspace::open(&path);
    w.ai.tasks_dir = Some(local.path().to_path_buf());
    let reopened = w.ai_new_task(1).unwrap();
    assert_eq!(examples(&mut w, reopened, json!({"match":{"key":"H01.PU003.A01"}}))["matches"], json!([token]));
    let dir = kxcore::projdata::company_dir().join("Typicals");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("revision.json"), r#"{"name":"Updated local template","teile":[{"paket":"Motorabgang 3~"}]}"#).unwrap();
    assert_eq!(examples(&mut w, reopened, json!({"match":{"key":"H01.PU003.A01"}}))["matches"], json!([]));
    let storage = w.ai.tasks_dir.take();
    assert!(w.ai_point_examples(reopened, r#""list""#).is_err());
    assert!(w.ai_point_examples(reopened, r#"{"development":{"wanted":"H01.PU004.A01"}}"#).is_err());
    w.ai.tasks_dir = storage;
    assert_eq!(examples(&mut w, reopened, json!({"delete":{"id":token}}))["ids"], json!([]));
    assert_eq!(point(&w), Some((id, "PU003".into())));
    assert!(bound(&w, "PU003"));
    let selected = w.desktop_equipment_trace(id).unwrap();
    assert!(selected["facts"].as_array().unwrap().iter().any(|fact| fact["id"] == id.code() && fact["channels"][0]["channel"] == "E2"));
    assert!(w.doc.corrections.development(proposal_revision).is_none());
}

#[test]
fn arc_h01_save_failure_reverts_only_the_joined_channel_edit() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, _, _, _) = built("arc-save-failure");
    assert!(w.project_create().ok);
    w.doc.engineering_rows_add("plant", vec![vec![("code".into(), "H01".into())]]).unwrap();
    let row = NewRow { plant: "H01".into(), aggregate: "PU001".into(), function: Some(PointFunction::Alarm), ..Default::default() };
    let id = w.doc.list_row_add("datenpunkte", &row).unwrap().object.unwrap();
    assert!(exec_arg(&mut w, "plc.assign", Some("aktion=zuweisen;station=1;steckplatz=0;kanal=E2;dp=H01.PU001.A01")).ok);
    let before = w.doc.plc_record();
    let mark = w.doc.step_mark();
    let path = w.doc.project.as_ref().unwrap().file.clone();
    // Preserve model equality through the preflight but change the disk revision before commit.
    let changed = format!("{}\n", std::fs::read_to_string(&path).unwrap());
    std::fs::write(&path, &changed).unwrap();
    let message = w.doc.project_objects_remove(&[id]).unwrap_err();
    assert!(message.contains("gespeichert"), "{message}");
    assert_eq!(w.doc.plc_record(), before);
    assert_eq!(w.doc.step_mark(), mark);
    assert!(w.doc.project.as_ref().unwrap().project.get(id).is_some());
    assert!(Project::read(&path).unwrap().get(id).is_some());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), changed);
}

#[test]
fn arc_h01_concurrent_point_change_survives_discard() {
    let _s = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, _, page, _) = built("arc-concurrent");
    assert!(w.project_create().ok);
    w.doc.engineering_rows_add("plant", vec![vec![("code".into(), "H01".into())]]).unwrap();
    let row = NewRow { plant: "H01".into(), aggregate: "PU001".into(), function: Some(PointFunction::Alarm), ..Default::default() };
    let id = w.doc.list_row_add("datenpunkte", &row).unwrap().object.unwrap();
    let t = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().ctx_page = page;
    w.ai_set_mode(t, "freigabe").unwrap();
    let edit = serde_json::json!({"cells":[{"object":id.code(),"key":"aggregate","was":"PU001","text":"PU002"}]});
    w.ai_tool(t, "engineering_cells_set", &edit).unwrap();
    let file = w.doc.project.as_ref().unwrap().file.clone();
    let mut other = Project::read(&file).unwrap();
    let kxproject::ObjectId::DataPoint(pt) = id else { panic!() };
    let mut point = other.objects().data_points.get(pt).unwrap().clone();
    point.aggregate = "PU009".into();
    other.apply(&kxproject::Edit::Set(id, kxproject::Object::DataPoint(point))).unwrap();
    other.save(&file).unwrap();
    assert!(w.accept_proposal_with(true).is_err());
    w.discard_proposal().unwrap();
    assert_eq!(Project::read(&file).unwrap().point_state(pt), other.point_state(pt));
    assert_eq!(w.doc.project.as_ref().unwrap().project.point_state(pt), other.point_state(pt));
}

/// Verify the old table round trip and inline verification against separate copies of the same drawing.
#[test]
fn h01_read_back_matches_a_full_table_after_reopening() {
    use serde_json::{json, Value};
    let _s = kxcore::settings::SettingsHere::enter();
    let replay = |inline: bool| {
        let (mut w, _p, _firm, _, page, _) = built(if inline { "h01-inline" } else { "h01-full" });
        assert!(w.project_create().ok);
        w.doc.engineering_rows_add("plant", vec![vec![("code".into(), "H01".into())]]).unwrap();
        let point = NewRow { plant: "H01".into(), aggregate: "PU001".into(), function: Some(PointFunction::Alarm), ..Default::default() };
        let id = w.doc.list_row_add("datenpunkte", &point).unwrap().object.unwrap();
        let result = exec_arg(&mut w, "plc.assign", Some("aktion=zuweisen;station=1;steckplatz=0;kanal=E2;dp=H01.PU001.A01"));
        assert!(result.ok, "{}", result.message);
        let t = w.ai_new_task(1).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().ctx_page = page;
        let read = json!({"kind":"data_point"});
        let field = |v: &Value| v["items"].as_array().unwrap().iter().find(|r| r["id"] == id.code()).unwrap()["cells"]["aggregate"].clone();
        let mut calls = 0;
        let mut history = 0;
        let mut bytes = 0;
        let mut elapsed = std::time::Duration::ZERO;
        let mut call = |w: &mut kxcore::Workspace, name: &str, input: &Value| {
            let start = std::time::Instant::now();
            let answer = w.ai_tool(t, name, input).unwrap().0;
            elapsed += start.elapsed();
            calls += 1;
            // Count the growing tool transcript on each following model turn.
            history += json!({"name":name,"input":input}).to_string().len() + answer.to_string().len();
            bytes += history;
            answer
        };
        let initial = call(&mut w, "engineering_table", &read);
        let was = field(&initial);
        assert_eq!(was, "PU001");
        let mut edit = json!({"cells":[{"object":id.code(),"key":"aggregate","was":was,"text":"PU002"}]});
        if inline {
            edit["read_back"] = json!(true);
        }
        let changed = call(&mut w, "engineering_cells_set", &edit);
        let confirmed = if inline {
            assert_eq!(changed["read_back"][0]["object"], id.code());
            changed["read_back"][0]["text"].clone()
        } else {
            assert!(changed.get("read_back").is_none());
            field(&call(&mut w, "engineering_table", &read))
        };
        assert_eq!(confirmed, "PU002");
        w.accept_proposal().unwrap();
        assert!(w.undo());
        assert_eq!(super::commands::used(&w, 0, "E2").unwrap().0, "H01.PU001.A01");
        assert!(w.redo());
        w.save().unwrap();
        let path = w.doc.path.clone().unwrap();
        drop(w);
        let mut reopened = kxcore::Workspace::open(&path);
        let endpoint = super::commands::used(&reopened, 0, "E2").unwrap();
        assert_eq!(endpoint.0, "H01.PU002.A01");
        assert_eq!(endpoint.2, "H01.PU002");
        let labels = reopened.doc.table_data("datenpunkte").unwrap();
        let column = |key: &str| labels.headers.iter().position(|h| h == key).unwrap();
        let row = labels.rows.iter().find(|r| r[column("Aggregat")] == "PU002" && r[column("Datenpunkt")] == "A01").unwrap();
        assert!(row[column("Steuergerät:Anschluss")].ends_with("E2"));
        ((endpoint, row.clone()), calls, bytes, elapsed.as_micros())
    };
    let (full, n, b, us) = replay(false);
    let (inline, m, c, vs) = replay(true);
    assert_eq!(full, inline);
    assert_eq!((n, m), (3, 2));
    assert!(c < b, "{c} vs {b}");
    if let Some(path) = std::env::var_os("KLOXY_H01_TRACE") {
        let report = json!({"full":{"calls":n,"bytes":b,"tool_us":us},"inline":{"calls":m,"bytes":c,"tool_us":vs}});
        serde_json::to_writer(std::fs::File::create_new(path).unwrap(), &report).unwrap();
    }
}

#[test]
fn takeover_checks_the_actual_channel_before_inferring_a_station() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, _form, _page, _) = built("takeover-channel");
    assert!(w.project_create().ok);
    w.doc.engineering_rows_add("plant", vec![vec![("code".into(), "H01".into())]]).unwrap();
    let row = NewRow { plant: "H01".into(), aggregate: "PU001".into(), function: Some(PointFunction::Alarm), ..NewRow::default() };
    w.doc.list_row_add("datenpunkte", &row).unwrap();
    let key = "H01.PU001.A01";
    let station = |w: &kxcore::Workspace| w.doc.project.as_ref().unwrap().project.objects().plants.iter().find(|(_, p)| p.code == "H01").unwrap().1.station;
    let assign = |w: &mut kxcore::Workspace, slot, channel: &str, class: &str| {
        let r = exec_arg(w, "plc.assign", Some(&format!("aktion=zuweisen;station=1;steckplatz={slot};kanal={channel};dp={key};klasse={class};verschieben=ja;trotzdem=ja")));
        assert!(r.ok, "{}", r.message);
    };
    // A legacy record describes a valid analogue input, but the project alarm needs DI.
    assign(&mut w, 1, "E0", "AI");
    let bad = w.engineering_takeover().unwrap();
    assert!(bad.open.iter().any(|m| m.contains(key) && m.contains("DI")), "{:?}", bad.open);
    assert_eq!(station(&w), None);
    assert_eq!(super::commands::used(&w, 1, "E0").unwrap().0, key);
    assign(&mut w, 0, "E2", "DI");
    let good = w.engineering_takeover().unwrap();
    assert_eq!(good.channels, bad.channels + 1);
    assert!(station(&w).is_some());
    assert_eq!(w.engineering_takeover().unwrap().channels, good.channels);
}
