//! One planning decision through the editor, agent proposal and standalone worker.
//! Only the ordinary linked project travels to the next planner.
use kxcore::{
    jobs::{HeatingJob, ProjectDraft},
    Workspace,
};
use kxmodel::edit::{Edit, Wires};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

fn proposal() -> Value {
    json!([{"op":"set","id":"H01.PU001","key":"power","status":"proposed",
        "evidence":{"value":1.5,"unit":"kW","source":{"document":"Gespräch · Brief","version":"1","location":"1","author":"Test"}}}])
}

fn author(source: &Path, target: &Path, method: &str) {
    let actions = proposal();
    let file = source.join("Project.kxp");
    if method == "sdk" {
        let draft = ProjectDraft::open(&file).unwrap();
        let base = draft.revision();
        let script = format!("return kx.plant.propose({actions});");
        let path = file.to_str().unwrap();
        let cli = |args: &[&str]| super::fixture::cli(source, args, json!(script), 0);
        let preview = cli(&["native", "run", path, "--revision", &base, "--preview"]);
        assert_eq!(preview["project"]["changed"], true);
        cli(&["native", "run", path, "--revision", &base, "--copy", target.to_str().unwrap(), "--expect", preview["previewId"].as_str().unwrap()]);
        return;
    }
    let mut w = Workspace::open(&source.join("Project.kxs"));
    let revision = w.doc.project.as_ref().unwrap().project.planning_revision();

    if method == "agent" {
        let task = w.ai_new_task(1).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == task).unwrap().ctx_page = w.doc.page_nums()[0];
        let mut request = json!({"revision":revision,"target":"brief","rows":[{"id":"H01.PU001","key":"power","value":1.5,"unit":"kW","input":"brief","document":"Brief","version":"1","location":"1","author":"Test"}]});
        let view = w.ai_tool(task, "engineering_planning", &request).unwrap().0;
        request["token"] = view["token"].clone();
        w.ai_tool(task, "engineering_planning", &request).unwrap();
        assert!(w.proposal_open());
        w.accept_proposal().unwrap();
    } else {
        let request = json!({"revision":revision,"actions":actions});
        let preview = w.planning(request.clone(), None).unwrap();
        assert_eq!(preview["impact"]["changes"][0]["after"]["fields"]["power"]["selected"]["value"], 1.5);
        w.planning(request, Some(preview["token"].as_str().unwrap().to_owned())).unwrap();
    }
    w.save().unwrap();
    drop(w);
    ProjectDraft::open(&file).unwrap().publish(target).unwrap();
}

fn observe(w: &mut Workspace) -> Value {
    use sha2::{Digest, Sha256};
    let mut pages = BTreeMap::new();
    for page in w.doc.page_nums() {
        let m = w.doc.model(page).unwrap();
        let mut roles = Vec::new();
        for d in &m.devices {
            let mut pins = Vec::new();
            for pin in &d.pins {
                let mut peers = Vec::new();
                if let Some(net) = m.net_of(pin.id) {
                    for other in &m.devices {
                        for p in &other.pins {
                            if m.net_of(p.id) == Some(net) {
                                peers.push((other.tag(), p.name.clone()));
                            }
                        }
                    }
                }
                peers.sort();
                pins.push(json!([pin.name, pin.at, peers]));
            }
            roles.push(json!([d.tag(), d.symbol_name, format!("{:?}", d.role), d.at, pins]));
        }
        roles.sort_by_key(Value::to_string);
        let paper = m.header.paper;
        let items = w.doc.page_items(page);
        let svg = kxprint::svg::items_svg(paper[2], paper[3], items.iter().cloned());
        let pdf = kxprint::pdf::to_pdf(&[kxprint::pdf::PdfPage { width: paper[2], height: paper[3], items: items.as_ref().clone() }]);
        let print = format!("{:x}", Sha256::digest(pdf));
        let wires = m.wires.iter().map(|s| (s.a, s.b)).collect::<Vec<_>>();
        pages.insert(page, json!({"roles":roles,"wires":wires,"svg":svg,"pdfSha256":print}));
    }
    let lists = ["geraete", "klemmen", "kabel", "eingabe"].map(|kind| w.doc.list_data(kind).unwrap().rows);
    assert!(!lists[0].is_empty());
    let planning = w.planning(json!({"revision":"","actions":[]}), None).unwrap();
    let decision = &planning["snapshot"]["items"];
    assert_eq!(decision["H01.PU001"]["fields"]["power"]["selected"]["value"], 1.5);
    json!({"pages":pages,"lists":lists,"decision":decision})
}

fn apply_edit(w: &mut Workspace, page: i64, make: impl FnOnce(kxmodel::SheetId) -> Edit) -> Vec<kxmodel::ElementId> {
    w.doc.edit(page, |s| kxsdk::api::ops::apply(s, page, make)).unwrap().value.new
}

#[test]
fn studio_save_invalidates_cli_revision_and_approval() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("studio-cli");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("Company"));
    drop(HeatingJob::open_example_copy(temp.path(), "school", "h01-ch").unwrap());
    let source = temp.join("school");
    let drawing = source.join("Project.kxs");
    let project = source.join("Project.kxp");
    let path = project.to_str().unwrap();
    let mut studio = Workspace::open(&drawing);
    let page = studio.doc.page_nums()[0];
    let before = studio.doc.page_bytes(page).0;
    let old = ProjectDraft::open(&project).unwrap().revision();
    let run = |base: &str, args: &[&str], exit| {
        let request = json!({"version":1,"operations":[{"op":"plan","actions":proposal()}]});
        super::fixture::cli(temp.path(), &[&["native", "batch", path, "--revision", base][..], args].concat(), request, exit)
    };
    let preview = run(&old, &["--preview"], 0);
    let token = preview["previewId"].as_str().unwrap();
    assert!(!apply_edit(&mut studio, page, |sheet| Edit::AddWire { sheet, from: [100., 100.], to: [130., 100.], stroke: None }).is_empty());
    let edited = studio.doc.page_bytes(page).0;
    assert_ne!(before, edited);
    studio.save().unwrap();
    let current = ProjectDraft::open(&project).unwrap().revision();
    assert_ne!(current, old);
    let originals = || super::fixture::saved_tree(&source);
    let saved = originals();
    let copy = temp.join("copy");
    let publish = |base: &str, approval: &str, exit| run(base, &["--copy", copy.to_str().unwrap(), "--expect", approval], exit);
    assert_eq!(publish(&old, token, 4)["code"], "draftChanged");
    assert!(!copy.exists());
    assert_eq!(publish(&current, token, 4)["code"], "previewChanged");
    assert!(!copy.exists());
    assert_eq!(originals(), saved);
    let fresh = run(&current, &["--preview"], 0);
    assert_eq!(publish(&current, fresh["previewId"].as_str().unwrap(), 0)["published"], true);
    assert_eq!(originals(), saved);
    assert!(studio.undo());
    studio.save().unwrap();
    drop(studio);
    assert_eq!(Workspace::open(&drawing).doc.page_bytes(page).0, before);
    let mut reopened = Workspace::open(&copy.join("Project.kxs"));
    assert_eq!(reopened.doc.page_bytes(page).0, edited);
    let planning = reopened.planning(json!({"revision":"","actions":[]}), None).unwrap();
    assert_eq!(planning["snapshot"]["items"]["H01.PU001"]["fields"]["power"]["selected"]["value"], 1.5);
}

fn handoff(target: &Path) -> Value {
    let drawing = target.join("Project.kxs");
    assert_eq!(std::fs::read_dir(target).unwrap().count(), 2);
    let mut w = Workspace::open(&drawing);
    let matches = |d: &kxmodel::Placement| d.tag().trim_start_matches('-') == "PU001" && d.pin("R").is_some();
    let mut candidates = w.doc.sheet_models().into_iter().filter(|(_, _, m)| m.devices.iter().any(matches));
    let (_, page, model) = candidates.next().expect("pump feedback sheet");
    assert!(candidates.next().is_none());
    let pump = model.devices.iter().find(|d| matches(d)).unwrap();
    let net = model.net_of(pump.pin("R").unwrap().id).unwrap();
    let terminal = model.devices.iter().find(|d| d.id != pump.id && d.pins.iter().any(|p| model.net_of(p.id) == Some(net))).unwrap();
    let before = w.doc.page_bytes(page).0;
    apply_edit(&mut w, page, |sheet| Edit::Move { sheet, ids: vec![terminal.id], by: [0., 10.], wires: Wires::Follow });
    let moved = w.doc.page_bytes(page).0;
    assert_ne!(before, moved);
    let new = apply_edit(&mut w, page, |sheet| Edit::AddWire { sheet, from: [100., 100.], to: [130., 100.], stroke: None });
    assert!(!new.is_empty());
    let after = w.doc.page_bytes(page).0;
    assert!(w.undo());
    assert_eq!(w.doc.page_bytes(page).0, moved);
    assert!(w.undo());
    assert_eq!(w.doc.page_bytes(page).0, before);
    assert!(w.redo() && w.redo());
    assert_eq!(w.doc.page_bytes(page).0, after);
    w.save().unwrap();
    let expected = observe(&mut w);
    drop(w);
    let mut w = Workspace::open(&drawing);
    assert_eq!(w.doc.page_bytes(page).0, after);
    let edited = w.doc.model(page).unwrap();
    let saved = edited.devices.iter().find(|d| d.id == terminal.id).unwrap();
    assert_eq!(saved.at, [terminal.at[0], terminal.at[1] + 10.]);
    assert_eq!(saved.members, terminal.members);
    assert!(edited.wires.iter().any(|s| new.contains(&s.id)));
    let actual = observe(&mut w);
    assert!(actual == expected, "reopening changed the edited project");
    actual
}

fn compare(path: &str, a: &Value, b: &Value) {
    if a == b {
        return;
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            assert!(x.keys().eq(y.keys()), "{path}: different keys {:?} {:?}", x.keys(), y.keys());
            for key in x.keys() {
                compare(&format!("{path}/{key}"), &x[key], &y[key]);
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{path}");
            for (i, (u, v)) in x.iter().zip(y).enumerate() {
                compare(&format!("{path}/{i}"), u, v);
            }
        }
        (Value::String(x), Value::String(y)) => {
            let n = x.chars().zip(y.chars()).take_while(|(a, b)| a == b).count();
            panic!("{path} at {n}: {:?} vs {:?}", x.chars().skip(n).take(70).collect::<String>(), y.chars().skip(n).take(70).collect::<String>());
        }
        _ => panic!("{path}: {a} vs {b}"),
    }
}

#[test]
fn script_free_handover_matches_manual_agent_and_sdk_changes() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("handover-parity");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("Company"));
    for preset in ["h01-ch", "h01-compact"] {
        let mut expected = None;
        for method in ["manual", "agent", "sdk"] {
            let name = format!("{preset}-{method}");
            let target = temp.join(&name);
            let source = kxtest::Temp::new(&name);
            drop(HeatingJob::open_example_copy(source.path(), "school", preset).unwrap());
            author(&source.join("school"), &target, method);
            drop(source);
            let result = handoff(&target);
            compare(&format!("{preset}/{method}"), expected.get_or_insert_with(|| result.clone()), &result);
        }
    }
}

#[test]
fn public_candidate_requires_a_current_result_per_client_and_profile() {
    let root = kxtest::Temp::new("agent-matrix");
    let run = |mode, code| super::fixture::cli(root.path(), &["agent", mode, "public"], Value::Null, code);
    let report = run("replay", 0);
    assert_eq!(report["results"].as_array().unwrap().len(), 20);
    assert_eq!(report["mode"], "publicOffline");
    assert_eq!(report.get("acceptance"), Some(&Value::Null));
    assert_eq!(report["engineeringRelease"], false);
    assert_eq!(run("check", 0), report);
    let path = root.join("public/candidate.json");
    for (key, value) in [("mode", json!("independent")), ("acceptance", json!(true)), ("engineeringRelease", json!(true))] {
        let mut forged = report.clone();
        forged[key] = value;
        std::fs::write(&path, forged.to_string()).unwrap();
        assert_eq!(run("check", 4)["code"], "candidateChanged");
    }
    for fault in ["missing", "duplicate", "stale"] {
        let mut broken = report.clone();
        match fault {
            "missing" => {
                broken["results"].as_array_mut().unwrap().pop();
            }
            "duplicate" => broken["results"][1] = broken["results"][0].clone(),
            _ => broken["results"][0]["revision"] = json!("old"),
        }
        std::fs::write(&path, broken.to_string()).unwrap();
        run("check", 4);
    }
    std::fs::write(&path, report.to_string()).unwrap();
    std::fs::write(root.join("public/h01-ch-builtin.json"), "{}").unwrap();
    assert_eq!(run("check", 4)["code"], "resultChanged");
}
