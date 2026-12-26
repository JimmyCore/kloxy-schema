//! Host inputs and operations for the private H01 exchange.
use super::company;
use kxcore::{
    jobs::{HeatingInput, HeatingJob},
    Workspace,
};
use kxproject::planning::{Property, Status};
use kxsdk::api::tools::engineering::{EnsurePlant, EnsurePump, JobError, Operation, PlantRef};
use serde_json::json;

fn binding() -> HeatingInput {
    HeatingInput {
        project: "school".into(),
        input: "heating".into(),
        version: "1".into(),
        group_key: "heating/main".into(),
        group_id: "H01".into(),
        pump_key: "circulation".into(),
        pump_id: "H01.PU001".into(),
    }
}

fn plant() -> EnsurePlant {
    EnsurePlant::decode(1, json!({"key":"heating/main","label":"H01","type":"mixedHeating","source":{"input":"heating","version":"1","confirmed":true}})).unwrap()
}

fn pump(group: PlantRef) -> EnsurePump {
    EnsurePump::decode(1, json!({"group":group,"key":"circulation","connection":"wired","power":{"state":"unknown"},"source":{"input":"heating","version":"1","confirmed":true}})).unwrap()
}

#[test]
fn a_private_heating_brief_reopens_in_studio_and_retries_without_approval_or_duplicates() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("job-heating");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    for preset in ["standard", "compact"] {
        let root = temp.path().join(preset);
        let mut profile = company();
        if preset == "compact" {
            profile.values.insert("generation.sheet_structure".into(), serde_json::from_str(include_str!("compact.json")).unwrap());
        }
        let brief = || serde_json::from_str(include_str!("heating.json")).unwrap();
        let mut malformed: serde_json::Value = brief();
        malformed["rows"][2]["key"] = json!("actuation");
        malformed["rows"][2]["value"] = json!("unsupported");
        assert!(HeatingJob::create(&root, binding(), profile.clone(), malformed).is_err());
        assert!(!root.exists());
        let mut job = HeatingJob::create(&root, binding(), profile, brief()).unwrap();
        let input = pump(job.ensure_plant(&plant()).unwrap());
        let saved = || std::fs::read(root.join("Project.kxp")).unwrap();
        let empty = saved();
        assert!(HeatingJob::create(&root, binding(), company(), brief()).is_err());
        let trial = job.preview_pump(&input).unwrap();
        assert!(trial.affected.iter().any(|id| id == "H01.PU001"));
        assert_eq!(trial.pump().pump, "H01.PU001");
        use kxsdk::api::tools::context::{self, Query};
        let base = job.revision();
        let changes = job.context(&base, Query::Impact { offset: 0 }, Some(&trial)).unwrap();
        assert!(changes.staged && changes.affected.unwrap().contains(&trial.pump().pump));
        let assembly = job.context(&base, Query::Assembly { key: "H01".into(), offset: 0 }, Some(&trial)).unwrap();
        assert_eq!(assembly.items.len(), 5);
        assert!(assembly.items.iter().any(|item| item.id == "H01.V01"));
        let detail = job.context(&base, Query::Explain { key: "PU001".into() }, Some(&trial)).unwrap();
        assert_eq!(detail.items[0].id, "H01.PU001");
        let evidence = |offset| Query::Evidence { key: "H01.PU001".into(), property: kxproject::planning::Property::Communication, offset };
        assert!(job.context(&base, evidence(0), Some(&trial)).unwrap().evidence.is_some());
        assert!(job.context(&base, evidence(1), Some(&trial)).is_err());
        assert!(job.context("stale", Query::Overview { offset: 0 }, None).is_err());
        assert!(context::query(job.project(), &base, Query::Resolve { key: "PU001".into() }, |_| false, None).is_err());
        drop(trial);
        assert!(job.project().planning().empty());
        let mut wrong = pump(input.group.clone());
        wrong.group.project = "other".into();
        assert!(matches!(job.preview_pump(&wrong), Err(JobError::WrongProject {})));
        let mut invalid = pump(input.group.clone());
        invalid.key = "another".into();
        assert!(matches!(job.preview_pump(&invalid), Err(JobError::InvalidInput {})));
        let mut unsupported = serde_json::to_value(&input).unwrap();
        unsupported["power"] = json!({"state":"known","unit":"hp","value":5});
        assert!(matches!(EnsurePump::decode(1, unsupported), Err(JobError::InvalidInput {})));
        assert_eq!(empty, saved());
        let preview = job.preview_pump(&input).unwrap();
        let stale = job.preview_pump(&input).unwrap();
        let result = job.apply(preview).unwrap();
        let read = |v, restricted: bool| context::query(job.project(), &job.revision(), serde_json::from_value(v).unwrap(), |id| !restricted || id == "H01", None).unwrap().coverage.unwrap();
        let legacy = read(json!({"op":"readiness"}), false);
        let explicit = read(json!({"op":"readiness","target":"electrical","offset":1}), false);
        assert_eq!(legacy.blockers, explicit.blockers);
        assert_eq!(legacy.visible, explicit.visible);
        assert!(!legacy.partial);
        assert!(read(json!({"op":"readiness","target":"principle"}), false).blockers < legacy.blockers);
        let restricted = read(json!({"op":"readiness"}), true);
        assert!(restricted.partial);
        assert_eq!(restricted.visible, 1);
        assert!(serde_json::from_value::<Query>(json!({"op":"readiness","target":"unknown"})).is_err());
        assert_eq!(result.pump, "H01.PU001");
        assert_eq!(result.group.plant, "H01");
        assert_ne!(result.group.revision, input.group.revision);
        assert!(job.apply(stale).is_err());
        assert!(matches!(job.preview_pump(&input), Err(JobError::StaleRevision {})));
        drop(job);
        let draft = saved();
        let studio = Workspace::open(&root.join("Project.kxs"));
        let project = &studio.doc.project.as_ref().unwrap().project;
        assert_eq!(project.head().standard_profile, "Kloxy Schema CH");
        assert_eq!(project.head().standard_version, "1");
        let rows = project.planning().items();
        assert_eq!(rows.len(), 5);
        let device = &rows[&result.pump];
        assert_eq!(device.parent.as_ref(), Some(&result.group.plant));
        assert_eq!(device.fields[&Property::Communication].status, Status::Proposed);
        assert!(!device.fields.contains_key(&Property::Power));
        assert!(!rows["H01.V01"].fields.contains_key(&Property::Actuation));
        assert!(device.binding.is_none());
        drop(studio);
        let protected = HeatingJob::open(&root, true).unwrap();
        assert!(matches!(protected.ensure_plant(&plant()), Err(JobError::ProtectedEdit {})));
        drop(protected);
        let mut reopened = HeatingJob::open(&root, false).unwrap();
        let retry = pump(reopened.ensure_plant(&plant()).unwrap());
        assert_eq!(retry.group.revision, result.group.revision);
        let same = reopened.preview_pump(&retry).unwrap();
        assert!(same.affected.is_empty());
        let repeated = reopened.apply(same).unwrap();
        assert_eq!(repeated.group.revision, result.group.revision);
        assert_eq!(saved(), draft);
        assert_eq!(reopened.project().planning().items().len(), 5);
        let pending = reopened.preview_pump(&retry).unwrap();
        let mut changed = reopened.project().clone();
        let mut head = changed.head().clone();
        head.name = "Von Hand geändert".into();
        changed.apply(&kxproject::Edit::SetHead(head)).unwrap();
        changed.save(&root.join("Project.kxp")).unwrap();
        let manual = saved();
        assert!(reopened.apply(pending).is_err());
        assert_eq!(saved(), manual);
    }
}

#[test]
fn mixed_heating_example_has_editable_independent_feedback_and_process_views() {
    use kxcore::jobs::Starter;
    use kxproject::{ObjectId, PointFunction};
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("job-example");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    for name in ["", ".", "..", "a/b", "a\\b", "D:weg", "a."] {
        assert!(HeatingJob::open_example_copy(temp.path(), name, "h01-ch").is_err());
    }
    assert!(HeatingJob::open_example_copy(temp.path(), "example", "unsupported").is_err());
    for first in [100, 500] {
        let root = temp.path().join(first.to_string());
        let mut profile = company();
        if first == 500 {
            profile.values.insert("generation.sheet_structure".into(), serde_json::from_str(include_str!("compact.json")).unwrap());
        }
        let preset = if first == 500 { "h01-compact" } else { "h01-ch" };
        let w = HeatingJob::open_example_copy(temp.path(), &first.to_string(), preset).unwrap();
        assert_eq!(w.doc.project.as_ref().unwrap().project.head().number, first.to_string());
        let links = kxcore::ai::evidence::training::interfaces(&w).unwrap();
        let valve = links["roles"].as_array().unwrap().iter().find(|r| r["role"] == "H01.V01").unwrap();
        assert_eq!(valve["range"], "matched");
        assert_eq!(valve["requested"], "2-10V");
        assert_eq!(valve["signals"].as_object().unwrap().len(), 2);
        drop(w);
        let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(root.join("job.json")).unwrap()).unwrap();
        assert_eq!(manifest["profile"], serde_json::to_value(&profile).unwrap());
        let job = HeatingJob::open(&root, false).unwrap();
        let project = job.project();
        let (id, point) = project.objects().data_points.iter().find(|(_, p)| p.function == PointFunction::Feedback).unwrap();
        assert_eq!(point.key("H01"), "H01.PU001.R01");
        let point = ObjectId::from(id);
        let q = kxsdk::api::tools::context::Query::Trace { key: "H01.PU001".into() };
        let view = job.context(&job.revision(), q, None).unwrap();
        let evidence = kxsdk::api::tools::context::Query::Evidence { key: "H01.PU001".into(), property: kxproject::planning::Property::Communication, offset: 0 };
        assert!(kxsdk::api::tools::context::query(project, &job.revision(), evidence, |id| id != "H01.PU001", None).is_err());
        let hidden = kxsdk::api::tools::context::query(project, &job.revision(), kxsdk::api::tools::context::Query::Search { text: "PU001".into(), offset: 0 }, |id| id != "H01.PU001", None).unwrap();
        assert!(hidden.items.is_empty());
        assert_eq!(view.items[0].functions, ["H01-control"]);
        assert!(view.items[0].endpoints.iter().any(|p| p.name == "R" && p.connected && !p.process && !p.peers.is_empty()));
        assert!(view.items[0].endpoints.iter().any(|p| p.process && p.connected));
        let run = view.items[0].points.iter().find(|p| p.function == "R01").unwrap();
        assert!(run.channels.iter().any(|ch| ch.ends_with("/E0")));
        let pump_id = project.planning().items()["H01.PU001"].binding.unwrap();
        drop(job);
        let mut w = Workspace::open(&root.join("Project.kxs"));
        let pages = w.doc.page_nums();
        let p = *pages.iter().find(|n| w.doc.is_principle_sheet(**n)).expect("principle");
        let e = *pages.iter().find(|n| w.doc.model(**n).is_some_and(|m| m.devices.iter().any(|d| d.tag().trim_start_matches('-') == "PU001" && d.pins.iter().any(|p| p.name == "R")))).expect("field");
        assert_eq!(p, first + 1);
        let trace = w.desktop_equipment_trace(point).unwrap();
        assert_eq!(trace, w.desktop_equipment_trace(pump_id).unwrap());
        assert!(trace["facts"].as_array().unwrap().iter().any(|f| f["kind"] == "port" && f["page"] == p), "{trace}");
        let model = w.doc.model(e).unwrap();
        let device = model.devices.iter().find(|d| d.tag().trim_start_matches('-') == "PU001").expect("pump");
        let pin = |name: &str| device.pins.iter().find(|p| p.name == name).unwrap().id;
        let run = model.net_of(pin("R")).unwrap();
        assert_ne!(Some(run), model.net_of(pin("S")));
        assert!(model.nets[run].pins.len() >= 2);
        assert!(trace["facts"].as_array().unwrap().iter().any(|f| f["key"] == "H01.PU001.R01" && f["channels"][0]["channel"] == "E0"), "{trace}");
        let terminal = model.devices.iter().find(|d| d.pins.iter().any(|p| model.net_of(p.id) == Some(run)) && d.id != device.id).unwrap();
        let a = terminal.pins.iter().find(|p| model.net_of(p.id) == Some(run)).unwrap();
        let b = terminal.pins.iter().find(|p| model.net_of(p.id) != Some(run)).unwrap();
        let end = model.devices.iter().find(|d| d.id != terminal.id && d.pins.iter().any(|p| model.net_of(p.id) == model.net_of(b.id))).unwrap();
        let pin_at = |tag: String, name: &str| kxsdk::api::tools::Endpoint { page: e, tag, pin: name.into() };
        let path = |first: &str| kxagents::intent::Clause {
            reference: "run".into(),
            origin: kxagents::intent::Origin::Request,
            requirement: kxagents::intent::Requirement::Path {
                forbidden: false,
                pins: vec![pin_at(device.tag(), first), pin_at(terminal.tag(), &a.name), pin_at(terminal.tag(), &b.name), pin_at(end.tag(), &end.pins[0].name)],
            },
        };
        let correct = path("R");
        let faults = w.verify_requirements(std::slice::from_ref(&correct));
        assert!(faults.is_empty(), "{faults:?} · {:?} · {:?} · {:?}", terminal.tag(), terminal.pins, end.tag());
        assert!(!w.verify_requirements(&[path("S")]).is_empty());
        let mut pending = HeatingJob::open(&root, false).unwrap();
        let prior = pending.preview_pump(&pump(pending.ensure_plant(&plant()).unwrap())).unwrap();
        let (terminal_id, pin_id, before) = (terminal.id, a.id, a.at);
        let planning = w.planning(serde_json::json!({"revision":"","actions":[]}), None).unwrap();
        let change = serde_json::json!({"revision":planning["snapshot"]["revision"],"actions":[{
            "op":"set","id":"H01.PU001","key":"power","status":"proposed",
            "evidence":{"value":1.5,"unit":"kW","source":{"document":"Brief","version":"1","location":"1","author":"Test"}}
        }]});
        let proposal = w.planning(change.clone(), None).unwrap();
        let diff = &proposal["impact"]["changes"][0];
        assert!(diff["before"]["fields"]["power"].is_null());
        assert_eq!(diff["after"]["fields"]["power"]["selected"]["value"], 1.5);
        for page in [p, e] {
            assert!(proposal["sheets"][page.to_string()].as_array().unwrap().contains(&diff["after"]["binding"]));
        }
        crate::projekt::apply_edit(&mut w, e, |sheet| kxmodel::edit::Edit::Move { sheet, ids: vec![terminal_id], by: [0., 10.], wires: kxmodel::edit::Wires::Follow });
        let moved = w.doc.page_bytes(e).0;
        let token = proposal["token"].as_str().unwrap().to_owned();
        assert_eq!(w.planning(change, Some(token)).unwrap_err(), "Vorschau veraltet. Neu prüfen.");
        assert_eq!(w.doc.page_bytes(e).0, moved);
        w.save().unwrap();
        drop(w);
        assert_eq!(pending.apply(prior).unwrap_err(), format!("{:?}", JobError::StaleRevision {}));
        drop(pending);
        assert!(HeatingJob::create_example(&root, profile, Starter::MixedHeatingV1).is_err());
        let mut reopened = HeatingJob::open(&root, false).unwrap();
        let retry = pump(reopened.ensure_plant(&plant()).unwrap());
        let same = reopened.preview_pump(&retry).unwrap();
        assert!(same.affected.is_empty());
        reopened.apply(same).unwrap();
        drop(reopened);
        let mut w = Workspace::open(&root.join("Project.kxs"));
        let saved = w.doc.model(e).unwrap();
        let moved = saved.devices.iter().find(|d| d.id == terminal_id).unwrap();
        assert_eq!(moved.pins.iter().find(|p| p.id == pin_id).unwrap().at, [before[0], before[1] + 10.]);
        assert!(w.verify_requirements(&[correct]).is_empty());
        assert!(trace["facts"].as_array().unwrap().iter().any(|f| f["kind"] == "pin" && f["name"] == "R" && f["connected"] == true), "{trace}");
    }
}

#[test]
fn each_training_copy_reopens_with_its_own_brief_and_views() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("training-copies");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    for (kind, brief, groups, count) in
        [("l01", include_str!("ventilation.json"), 1, 9), ("k01", include_str!("cooling.json"), 1, 3), ("r01", include_str!("rooms.json"), 1, 1), ("combined", include_str!("combined.json"), 2, 7)]
    {
        for (layout, base) in [("ch", 100), ("compact", 500)] {
            let preset = format!("{kind}-{layout}");
            let root = temp.path().join(&preset);
            assert!(HeatingJob::open_example_copy(temp.path(), &preset, &preset).is_err());
            let workspace = kxcore::jobs::open_training_copy(temp.path(), &preset, &preset).unwrap_or_else(|e| panic!("{preset} {e}"));
            drop(workspace);
            let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(root.join("template.json")).unwrap()).unwrap();
            assert_eq!(manifest["brief"], serde_json::from_str::<serde_json::Value>(brief).unwrap());
            assert!(kxcore::jobs::open_training_copy(temp.path(), &preset, &preset).is_err());
            assert!(HeatingJob::open(&root, false).is_err());
            let w = Workspace::open(&root.join("Project.kxs"));
            let links = kxcore::ai::evidence::training::interfaces(&w).unwrap();
            assert_eq!(links["conflicts"], 0);
            let rows = links["roles"].as_array().unwrap();
            assert_eq!(rows.iter().map(|r| r["signals"].as_object().unwrap().len()).sum::<usize>(), count);
            assert_eq!(
                rows.iter().filter(|r| r["range"] == "missing").count(),
                match kind {
                    "l01" => 3,
                    "r01" => 0,
                    _ => 1,
                }
            );
            let pages = w.doc.page_nums();
            assert_eq!(pages.len(), 1 + groups * 2);
            assert_eq!(pages.iter().filter(|n| w.doc.is_principle_sheet(**n)).count(), groups);
            assert!(w.doc.is_principle_sheet(base + 1));
            let project = &w.doc.project.as_ref().unwrap().project;
            assert_eq!(project.objects().data_points.len(), count);
            let items = project.planning().items();
            for n in pages.into_iter().filter(|n| *n != 1) {
                let model = w.doc.model(n).unwrap();
                assert!(!model.devices.is_empty());
                if !w.doc.is_principle_sheet(n) {
                    for d in &model.devices {
                        for pin in &d.pins {
                            assert!(model.net_of(pin.id).is_some_and(|i| model.nets[i].pins.len() == 2), "{preset} {n} {pin:?}");
                        }
                    }
                }
            }
            if kind == "r01" {
                assert_eq!(items.len(), 2);
                assert_eq!(items["R01"].quantity, Some(24));
                assert!(items.contains_key("R01.07"));
            } else {
                assert!(items.values().all(|v| v.binding.is_some()));
            }
            if kind == "combined" {
                let mut keys: Vec<_> = project.objects().data_points.iter().map(|(_, d)| d.key(&project.objects().plants.get(d.plant).unwrap().code)).collect();
                keys.sort();
                assert_eq!(keys, ["H02.PU001.R01", "H02.PU001.S01", "H02.RV001.Y01", "H02.TF001.X01", "L02.TF001.X01", "L02.VE001.R01", "L02.VE001.S01"]);
                assert_ne!(items["H02.T01"].binding, items["L02.T01"].binding);
                assert_eq!(project.objects().data_points.iter().filter(|(_, d)| d.io == kxproject::IoKind::Bus).count(), 2);
            }
        }
    }
}

#[test]
fn membership_is_published_as_an_independent_reopenable_project() {
    use kxcore::{
        jobs::ProjectDraft,
        pages::{create_workspace, ProjectFormat},
    };
    use std::path::Path;
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("membership");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    let root = temp.path().join("source");
    drop(HeatingJob::open_example_copy(temp.path(), "source", "h01-ch").unwrap());
    let file = root.join("Project.kxp");
    let original = std::fs::read(&file).unwrap();
    let empty = Path::new("");
    drop(create_workspace("Extra", temp.path(), empty, empty, "Reserve", ProjectFormat::Kloxy, false).unwrap());
    let extra = temp.path().join("Extra.kxs");
    let unchanged = kxkxp::io::folder_files(&extra).unwrap();
    let mut draft = ProjectDraft::open(&file).unwrap();
    let first = draft.project().objects().schematics.iter().next().unwrap().0;
    let id = draft.attach(&extra, "Reserve").unwrap();
    assert_ne!(id, first);
    assert!(draft.attach(&extra, "Nochmal").is_err());
    assert!(draft.detach(first).is_err());
    draft.rename(id, "Erweiterung").unwrap();
    let target = temp.path().join("edition");
    assert!(draft.publish(&root).is_err());
    assert!(draft.publish(&root.join("inside")).is_err());
    let checks = std::cell::Cell::new(0);
    let before = crate::projekt::twin::snapshot(temp.path());
    assert!(draft
        .publish_guarded(&target, false, || {
            checks.set(checks.get() + 1);
            checks.get() < 5
        })
        .is_err());
    assert_eq!(checks.get(), 5);
    assert!(!target.exists());
    assert!(crate::projekt::twin::changed(&before, &crate::projekt::twin::snapshot(temp.path())).is_empty());
    let interrupted = temp.path().join("cancelled");
    let checkpoints = std::cell::Cell::new(0);
    assert!(draft
        .publish_guarded(&interrupted, true, || {
            checkpoints.set(checkpoints.get() + 1);
            checkpoints.get() < 5
        })
        .is_err());
    assert_eq!(checkpoints.get(), 5);
    assert!(!interrupted.exists());
    let copy = draft.archive(&target).unwrap();
    assert!(draft.publish(&target).is_err());
    assert_eq!(std::fs::read(&file).unwrap(), original);
    assert_eq!(kxkxp::io::folder_files(&extra).unwrap(), unchanged);
    assert!(kxproject::find_project(&extra).unwrap().is_none());
    let w = Workspace::open(&target.join("Extra.kxs"));
    let link = w.doc.project.as_ref().unwrap();
    assert_eq!(link.schematic, id);
    assert_eq!(link.project.objects().schematics.get(id).unwrap().name, "Erweiterung");
    drop(w);
    let mut next = ProjectDraft::open(&copy).unwrap();
    next.detach(id).unwrap();
    let detached = temp.path().join("detached");
    next.archive(&detached).unwrap();
    let kept = detached.join("Extra.kxs");
    assert!(kxproject::find_project(&kept).unwrap().is_none());
    assert_eq!(kxkxp::io::folder_files(&kept).unwrap(), unchanged);
    let moved = temp.path().join("moved");
    std::fs::rename(&detached, &moved).unwrap();
    let moved_file = moved.join("Project.kxp");
    let history = ProjectDraft::saved_revisions(&moved_file).unwrap();
    assert_eq!(history.len(), 3);
    let restored = ProjectDraft::restore(&moved_file, &history[1], &temp.path().join("recovered")).unwrap();
    let back = ProjectDraft::open(&restored).unwrap();
    assert_eq!(back.project().objects().schematics.get(id).unwrap().name, "Erweiterung");
    assert_eq!(kxkxp::io::folder_files(&restored.parent().unwrap().join("Extra.kxs")).unwrap(), unchanged);
    let original_copy = ProjectDraft::restore(&moved_file, &history[0], &temp.path().join("initial")).unwrap();
    assert_eq!(std::fs::read(original_copy).unwrap(), original);
    let history_dir = restored.with_extension("kxp.history");
    let index: serde_json::Value = serde_json::from_slice(&std::fs::read(history_dir.join("index.json")).unwrap()).unwrap();
    std::fs::write(history_dir.join(index[0]["project"].as_str().unwrap()), b"corrupt").unwrap();
    let broken = temp.path().join("broken");
    assert!(ProjectDraft::restore(&restored, &history[1], &broken).is_err());
    assert!(!broken.exists());
    assert!(ProjectDraft::open(&moved_file).unwrap().project().objects().schematics.get(first).is_some());
    let mut pending = ProjectDraft::open(&moved_file).unwrap();
    pending.attach(&extra, "Zusatz").unwrap();
    let mut edited = Workspace::open(&extra);
    crate::projekt::apply_edit(&mut edited, 1, |sheet| kxmodel::edit::Edit::AddText { sheet, at: [100., 200.], text: "Handarbeit".into(), size: 10. });
    edited.save().unwrap();
    drop(edited);
    let before = kxkxp::io::folder_files(&extra).unwrap();
    let interrupted = temp.path().join("interrupted");
    assert!(pending.publish(&interrupted).is_err());
    assert!(!interrupted.exists());
    assert_eq!(kxkxp::io::folder_files(&extra).unwrap(), before);
    let stale = ProjectDraft::open(&copy).unwrap();
    let mut changed = stale.project().clone();
    let mut head = changed.head().clone();
    head.name = "Manuell".into();
    changed.apply(&kxproject::Edit::SetHead(head)).unwrap();
    changed.save(&copy).unwrap();
    let refused = temp.path().join("stale");
    assert!(stale.publish(&refused).is_err());
    assert!(!refused.exists());
    assert_eq!(std::fs::read(file).unwrap(), original);
}

#[test]
fn a_pinned_pump_survives_project_copy_and_rejects_catalog_drift() {
    use kxcatalog::{
        equipment::evidence::{Contact, Fact, Observation, Variant},
        ConnRole, Connection, Current, Product,
    };
    use kxcore::jobs::ProjectDraft;
    use kxmodel::Signal;
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("pump-map");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    let w = HeatingJob::open_example_copy(temp.path(), "map", "h01-ch").unwrap();
    let sheet = w.doc.page_nums().into_iter().filter_map(|n| w.doc.model(n)).find(|s| s.devices.iter().any(|d| d.symbol_name == "KCHM01" && d.pins.iter().any(|p| p.name == "R"))).unwrap();
    let pump = sheet.devices.iter().find(|d| d.symbol_name == "KCHM01").unwrap();
    let variant = Variant { maker: "Test".into(), series: "A".into(), order: "P1".into(), market: "CH".into(), revision: "1".into() };
    let mut product = Product {
        meta: kxcatalog::Meta::new("prod.test"),
        maker: variant.maker.clone(),
        typ: "Test-P1".into(),
        order_number: variant.order.clone(),
        connection: Some(Connection { symbol: "KCHM01".into(), terminals: Connection::parse_terminals("R:Run, S:Start"), ..Default::default() }),
        ..Default::default()
    };
    product.meta.status = kxcatalog::Status::Released;
    let mut facts = vec![Fact::Supply { millivolts: 24000, current: Current::Dc }, Fact::Protocol { name: "wired".into() }];
    for (name, function, role, signal) in [("S", "Start", ConnRole::SignalIn, Signal::Di24), ("R", "Run", ConnRole::SignalOut, Signal::Do24)] {
        facts.push(Fact::Endpoint { kind: Contact::Pin, name: name.into(), function: function.into(), role });
        facts.push(Fact::Signal { function: function.into(), code: signal.code().into() });
    }
    for fact in facts.clone() {
        let item = Observation { variant: variant.clone(), source: "Fixture".into(), page: 1, fact };
        product.observe(vec![item.clone()]).unwrap();
        product.review_observation(&item, "Test").unwrap();
    }
    let process = w.doc.page_nums().into_iter().filter_map(|n| w.doc.model(n)).find(|s| s.kind.value == kxmodel::SheetKind::Principle && s.devices.iter().any(|d| d.master == pump.placement)).unwrap();
    let linked = process.devices.iter().find(|d| d.master == pump.placement).unwrap();
    let mut mapping = kxproject::ArticleMapping {
        principle: Some(kxproject::PrincipleView { sheet: process.id, placement: linked.placement.unwrap(), symbol: linked.symbol_name.clone() }),
        sheet: sheet.id,
        placement: pump.placement.unwrap(),
        symbol: pump.symbol_name.clone(),
        article: product.meta.id.clone(),
        version: product.meta.version,
        variant,
        facts,
        sources: vec![],
    };
    let mut catalog = kxcatalog::Catalog::open(&temp.path().join("TestCatalog"));
    catalog.products.push(product);
    drop(w);
    let file = temp.path().join("map/Project.kxp");
    let mut draft = ProjectDraft::open(&file).unwrap();
    let id = draft.project().objects().schematics.iter().next().unwrap().0;
    let mut wrong = mapping.clone();
    let other = process.devices.iter().find(|d| d.master.is_some() && d.master != pump.placement).unwrap();
    wrong.principle = Some(kxproject::PrincipleView { sheet: process.id, placement: other.placement.unwrap(), symbol: other.symbol_name.clone() });
    assert!(draft.pin_article(id, wrong, &catalog).is_err());
    draft.pin_article(id, mapping.clone(), &catalog).unwrap();
    draft.pin_article(id, mapping.clone(), &catalog).unwrap();
    mapping.version += 1;
    assert!(draft.pin_article(id, mapping, &catalog).is_err());
    draft.rename(id, "Heizung").unwrap();
    let copy = draft.publish(&temp.path().join("copy")).unwrap();
    let reopened = ProjectDraft::open(&copy).unwrap();
    reopened.check_articles(&catalog).unwrap();
    assert_eq!(reopened.project().objects().schematics.get(id).unwrap().article_mappings.len(), 1);
    let live = kxcore::projdata::company_dir().join("Katalog");
    let mut installed = kxcatalog::Catalog::open(&live);
    let author = kxcatalog::Author("Fixture".into());
    let bindings = || {
        let workspace = Workspace::open(&copy.parent().unwrap().join(reopened.project().objects().schematics.get(id).unwrap().file()));
        let view = kxcore::ai::evidence::training::interfaces(&workspace).unwrap();
        view["roles"].as_array().unwrap().iter().find(|r| r["role"] == "H01.PU001").unwrap()["bindings"].as_array().unwrap().len()
    };
    assert_eq!(bindings(), 0);
    installed.save_product(catalog.products[0].clone(), None, &author, "Initial").unwrap();
    assert_eq!(bindings(), 1);
    installed.save_product(catalog.products[0].clone(), Some(1), &author, "Changed").unwrap();
    assert_eq!(bindings(), 0);
    catalog.products[0].meta.version += 1;
    assert!(reopened.check_articles(&catalog).is_err());
    ProjectDraft::open(&file).unwrap().check_articles(&catalog).unwrap();
    let drawing = reopened.project().objects().schematics.get(id).unwrap();
    let mut workspace = kxcore::Workspace::open(&copy.parent().unwrap().join(drawing.file()));
    let page = workspace.doc.page_nums().into_iter().find(|p| workspace.doc.model(*p).is_some_and(|m| m.id == sheet.id)).unwrap();
    workspace.select_ids(page, [pump.id]);
    let mark = workspace.doc.step_mark();
    let refused = kxcore::exec_arg(&mut workspace, "mod.swap", Some("KCHM01"));
    assert!(!refused.ok && refused.message.contains("Artikelzuordnung"), "{}", refused.message);
    assert_eq!(workspace.doc.step_mark(), mark);
    drop(workspace);
    let root = temp.path().join("Pack");
    let mut pack = kxcatalog::Catalog::open(&root);
    let who = kxcatalog::Author("Test".into());
    let mut item = catalog.products[0].clone();
    item.meta.version = 1;
    pack.save_product(item.clone(), None, &who, "Initial").unwrap();
    let base = reopened.revision();
    let initial = reopened.preview_products(&base, &root).unwrap();
    assert_eq!(initial["changed"], 0);
    assert!(initial["previewId"].is_null());
    item.meta.status = kxcatalog::Status::Deprecated;
    item.meta.successor = Some("prod.other".into());
    pack.save_product(item.clone(), Some(1), &who, "Withdrawn").unwrap();
    let withdrawal = reopened.preview_products(&base, &root).unwrap();
    assert_eq!(withdrawal["status"], "blocked");
    assert_eq!(withdrawal["rows"][0]["successor"], "prod.other");
    assert!(withdrawal["previewId"].is_null());
    item.meta.status = kxcatalog::Status::Released;
    item.meta.successor = None;
    pack.save_product(item.clone(), Some(2), &who, "Reissued").unwrap();
    let preview = reopened.preview_products(&base, &root).unwrap();
    assert_eq!(preview["changed"], 1);
    let token = preview["previewId"].as_str().unwrap();
    let target = temp.path().join("Migrated");
    pack.save_product(item, Some(3), &who, "Revised").unwrap();
    assert!(ProjectDraft::open(&copy).unwrap().migrate_products(&base, &root, token, &target).is_err());
    assert!(!target.exists());
    let source = &reopened.project().objects().schematics.get(id).unwrap().article_mappings[0];
    let manifest = root.join("SCHEMA-DATA.json");
    let mut required = json!({"format":1,"revision":"CH-1","roles":[{"role":"pump","article":source.article,"version":4,"variant":source.variant,"symbol":source.symbol,"facts":source.facts}],"overrides":{"pump":"other"}});
    std::fs::write(&manifest, required.to_string()).unwrap();
    let conflict = reopened.preview_products(&base, &root).unwrap();
    assert_eq!(conflict["status"], "blocked");
    assert_eq!(conflict["pack"]["uncovered"][0]["role"], "pump");
    required["overrides"] = json!({});
    std::fs::write(&manifest, required.to_string()).unwrap();
    required["roles"][0]["target"] = json!({"drawing":id.as_u32(),"equipment":"H01.PU001","principle":source.principle.as_ref().unwrap().symbol});
    std::fs::write(&manifest, required.to_string()).unwrap();
    let unbound = ProjectDraft::open(&file).unwrap();
    let fresh = unbound.preview_products(&unbound.revision(), &root).unwrap();
    assert_eq!(fresh["bound"], 1, "{fresh}");
    let latest = reopened.preview_products(&base, &root).unwrap();
    assert_eq!(latest["repinned"], 1);
    assert_eq!(latest["pack"]["manufacturers"][0]["verified"], 1);
    let offline = temp.join("Offline");
    let pin = latest["pack"]["pin"].as_str().unwrap();
    let import = || kxcore::jobs::product_pack(&root, Some((&offline, pin))).unwrap();
    assert_eq!(import()["published"], true);
    assert_eq!(import()["unchanged"], true);
    let receipt = reopened.migrate_products(&base, &offline, latest["previewId"].as_str().unwrap(), &target).unwrap();
    assert_eq!(receipt["outputs"][0]["lists"].as_object().unwrap().len(), 4);
    let migrated = ProjectDraft::open(std::path::Path::new(receipt["project"].as_str().unwrap())).unwrap();
    migrated.check_articles(&pack).unwrap();
    assert_eq!(migrated.preview_products(&migrated.revision(), &root).unwrap()["changed"], 0);
    let unchanged = migrated.preview_products(&migrated.revision(), &root).unwrap();
    assert_eq!(unchanged["repinned"], 0);
    assert!(unchanged["previewId"].is_null());
    assert_eq!(unchanged["rows"][0]["previousPack"], latest["pack"]["pin"]);
    assert!(migrated.preview_products(&migrated.revision(), temp.path()).is_err());
    let retained = ProjectDraft::open(&copy).unwrap();
    assert_eq!(retained.revision(), base);
    assert_eq!(retained.project().objects().schematics.get(id).unwrap().article_mappings[0].version, 1);
}

#[test]
fn native_copy_survives_process_exit_at_publication() {
    use kxcore::jobs::ProjectDraft;
    use std::{path::PathBuf, process::Command};
    let _settings = kxcore::settings::SettingsHere::enter();
    const CHILD: &str = "KLOXY_TEST_COPY_EXIT";
    if let Some(root) = std::env::var_os(CHILD) {
        let root = PathBuf::from(root);
        let _company = kxcore::projdata::CompanyDirHere::enter(root.join("Company"));
        let draft = ProjectDraft::open(&root.join("source/Project.kxp")).unwrap();
        let stop = std::env::var("KLOXY_TEST_STOP").unwrap();
        draft
            .publish_guarded(&root.join("edition"), false, || {
                if stop != "published" {
                    let staged = std::fs::read_dir(&root)
                        .unwrap()
                        .flatten()
                        .filter(|e| e.file_name().to_string_lossy().starts_with(".kloxy-import-"))
                        .any(|e| e.path().join("Project.kxp").exists() == (stop == "ready"));
                    if staged {
                        std::process::exit(77);
                    }
                }
                true
            })
            .unwrap();
        std::process::exit(78);
    }
    for stop in ["staging", "ready", "published"] {
        let temp = kxtest::Temp::new("copy-exit");
        let root = temp.path();
        let _company = kxcore::projdata::CompanyDirHere::enter(root.join("Company"));
        drop(HeatingJob::open_example_copy(root, "source", "h01-ch").unwrap());
        let source = root.join("source");
        let before = crate::projekt::twin::snapshot(&source);
        let status = Command::new(std::env::current_exe().unwrap()).arg("native_copy_survives_process_exit_at_publication").env(CHILD, root).env("KLOXY_TEST_STOP", stop).status().unwrap();
        let target = root.join("edition");
        let published = stop == "published";
        assert_eq!(status.code(), Some(if published { 78 } else { 77 }), "{stop}");
        assert_eq!(target.exists(), published);
        let draft = ProjectDraft::open(&source.join("Project.kxp")).unwrap();
        if !published {
            draft.publish(&target).unwrap();
        }
        assert!(draft.publish(&target).is_err());
        let copy = ProjectDraft::open(&target.join("Project.kxp")).unwrap();
        assert!(copy.project() == draft.project());
        assert!(crate::projekt::twin::changed(&before, &crate::projekt::twin::snapshot(&source)).is_empty());
    }
}

#[test]
fn heating_transactions_match_on_disk_and_in_editor_history() {
    use kxcore::ai::worker::heating::{stage, stage_calls, EXAMPLE};
    use std::{cell::Cell, sync::Arc};
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("batch-heating");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("Company"));
    let root = temp.join("source");
    let mut expected = None;
    for script in [false, true] {
        let root = root.with_extension(if script { "script" } else { "batch" });
        let mut job = HeatingJob::create(&root, binding(), company(), serde_json::from_str(include_str!("heating.json")).unwrap()).unwrap();
        let base = job.revision();
        let group = job.ensure_plant(&plant()).unwrap();
        let calls = || vec![(EnsurePlant::ID.to_owned(), json!(plant())), (EnsurePump::ID.to_owned(), json!(pump(group.clone())))];
        let granted = Cell::new(true);
        let allowed = || granted.get();
        let snapshot = || crate::projekt::twin::snapshot(&root);
        let original = snapshot();
        for field in ["revision", "project", "plant"] {
            let mut batch = calls();
            batch[1].1["group"][field] = json!("other");
            assert!(stage_calls(&mut job, &base, batch, Arc::default(), &allowed).is_err());
        }
        let mut generic = calls();
        generic.push(("run_command".into(), json!({"id":"file.save"})));
        assert!(stage_calls(&mut job, &base, generic, Arc::default(), &allowed).is_err());
        let typed = job.preview_pump(&pump(group.clone())).unwrap();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let preview = if script { stage(&mut job, &base, EXAMPLE, stop.clone(), &allowed) } else { stage_calls(&mut job, &base, calls(), stop.clone(), &allowed) }.unwrap();
        assert_eq!(preview.operations(), [EnsurePlant::ID, EnsurePump::ID]);
        assert_eq!(preview.calls, 2);
        assert_eq!(preview.affected(), typed.affected);
        assert_eq!(json!(preview.pump()), json!(typed.pump()));
        if script {
            stop.store(true, std::sync::atomic::Ordering::Release);
        } else {
            granted.set(false);
        }
        assert!(preview.apply().is_err());
        granted.set(true);
        assert!(crate::projekt::twin::changed(&original, &snapshot()).is_empty());
        let preview = if script { stage(&mut job, &base, EXAMPLE, Arc::default(), &allowed) } else { stage_calls(&mut job, &base, calls(), Arc::default(), &allowed) }.unwrap();
        let applied = preview.apply().unwrap();
        assert_ne!(applied.group.revision, base);
        assert!(stage_calls(&mut job, &base, calls(), Arc::default(), &allowed).is_err());
        let mut editor = job.into_workspace().unwrap();
        let items = |w: &Workspace| json!(w.doc.project.as_ref().unwrap().project.planning().items());
        let saved = items(&editor);
        assert_eq!(saved.as_object().unwrap().len(), 5);
        assert_eq!(expected.get_or_insert(saved.clone()), &saved);
        assert!(editor.undo());
        assert_eq!(items(&editor), json!({}));
        assert!(editor.redo());
        assert_eq!(items(&editor), saved);
        if !script {
            assert!(editor.undo());
            let task = editor.ai_new_task(1).unwrap();
            editor.ai.sessions.iter_mut().find(|s| s.id == task).unwrap().ctx_page = editor.doc.page_nums()[0];
            let mut input: serde_json::Value = serde_json::from_str(include_str!("heating.json")).unwrap();
            input["revision"] = json!(editor.doc.project.as_ref().unwrap().project.planning_revision());
            let view = editor.ai_tool(task, "engineering_planning", &input).unwrap().0;
            assert_eq!(view["total"], 5);
            assert_eq!(items(&editor), json!({}));
            input["token"] = view["token"].clone();
            editor.ai_tool(task, "engineering_planning", &input).unwrap();
            assert!(editor.proposal_open());
            editor.accept_proposal().unwrap();
            assert_eq!(items(&editor), saved);
            assert!(editor.undo());
            assert_eq!(items(&editor), json!({}));
            assert!(editor.redo());
            assert_eq!(items(&editor), saved);
        }
        editor.save().unwrap();
        drop(editor);
        let reopened = Workspace::open(&root.join("Project.kxs"));
        assert_eq!(items(&reopened), saved);
    }
}

#[test]
fn attachment_history_tracks_the_selected_source() {
    use kxcore::{
        ai::worker::native::stage_batch,
        jobs::ProjectDraft,
        pages::{create_workspace, ProjectFormat},
    };
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("member-history");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("Company"));
    drop(HeatingJob::open_example_copy(temp.path(), "source", "h01-ch").unwrap());
    let file = temp.join("source/Project.kxp");
    let empty = std::path::Path::new("");
    drop(create_workspace("Extra", temp.path(), empty, empty, "Reserve", ProjectFormat::Kloxy, false).unwrap());
    let extra = temp.join("Extra.kxs");
    let before = crate::projekt::twin::snapshot(&extra);
    let session = || {
        let draft = ProjectDraft::open(&file).unwrap();
        let base = draft.revision();
        draft.session(&base).unwrap().with_attachment(&extra)
    };
    let attach = json!({"op":"attach","name":"Reserve"});
    let undo = json!({"op":"undo"});
    let redo = json!({"op":"redo"});
    let run = |ops| stage_batch(session(), ops, Default::default(), |_| true).unwrap();
    let plain = run(vec![attach.clone()]);
    let replay = run(vec![attach.clone(), undo.clone(), redo.clone()]);
    assert_eq!(plain.info(), replay.info());
    let branch = run(vec![attach.clone(), undo.clone(), json!({"op":"attach","name":"Selected"})]);
    assert_eq!(branch.info()["redo"], 0);
    assert_eq!(branch.info()["undo"], 1);
    let exported = branch.publish(&temp.join("edition"), false).unwrap();
    let reopened = ProjectDraft::open(&exported).unwrap();
    assert!(reopened.project().objects().schematics.iter().any(|(_, d)| d.name == "Selected"));
    assert_eq!(before, crate::projekt::twin::snapshot(&extra));
    let removed = run(vec![attach, undo]);
    let mut editor = Workspace::open(&extra);
    crate::projekt::apply_edit(&mut editor, 1, |sheet| kxmodel::edit::Edit::AddText { sheet, at: [100., 200.], text: "Manual".into(), size: 10. });
    editor.save().unwrap();
    drop(editor);
    assert!(replay.publish(&temp.join("stale"), false).is_err());
    assert!(!temp.join("stale").exists());
    removed.publish(&temp.join("without"), false).unwrap();
    assert!(!temp.join("without/Extra.kxs").exists());
}

#[test]
fn private_job_refuses_shared_inputs_before_a_write() {
    use kxcore::jobs::ProjectDraft;
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("job-input");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("Company"));
    let root = temp.join("source");
    let mut job = HeatingJob::create(&root, binding(), company(), serde_json::from_str(include_str!("heating.json")).unwrap()).unwrap();
    let trial = job.preview_pump(&pump(job.ensure_plant(&plant()).unwrap())).unwrap();
    let file = root.join("Project.kxp");
    let copy = ProjectDraft::open(&file).unwrap();
    std::fs::hard_link(&file, temp.join("external.kxp")).unwrap();
    let before = crate::projekt::twin::snapshot(&root);
    assert!(job.apply(trial).is_err());
    assert!(HeatingJob::open(&root, false).is_err());
    assert!(ProjectDraft::open(&file).is_err());
    let destination = temp.join("rejected");
    assert!(copy.publish(&destination).is_err());
    assert!(!destination.exists());
    assert_eq!(before, crate::projekt::twin::snapshot(&root));
}

#[test]
fn pump_candidates_match_in_workspace_and_agent_without_changing_h01() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("pump-screening");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("Company"));
    let root = temp.join("H01");
    let mut job = HeatingJob::create(&root, binding(), company(), serde_json::from_str(include_str!("heating.json")).unwrap()).unwrap();
    let request = pump(job.ensure_plant(&plant()).unwrap());
    let trial = job.preview_pump(&request).unwrap();
    job.apply(trial).unwrap();
    let revision = job.revision();
    drop(job);
    let snapshot = crate::projekt::twin::snapshot(&root);
    let mut w = Workspace::open(&root.join("Project.kxs"));
    let task = w.ai_new_task(1).unwrap();
    let plan = w.ai_tool(task, "engineering_planning", &json!({})).unwrap().0;
    let revision_key = plan["planning_revision"].clone();
    for query in [
        json!({"op":"intake","target":"principle","key":"H01","required":["pump","sensor","sensor"]}),
        json!({"op":"readiness"}),
        json!({"op":"readiness","target":"principle"}),
        json!({"op":"overview"}),
        json!({"op":"trace","key":"H01.PU001"}),
        json!({"op":"explain","key":"H01.PU001"}),
        json!({"op":"evidence","key":"H01.PU001","property":"communication"}),
    ] {
        let request = json!({"kind":"context","data":{"revision":revision_key,"query":query}});
        let result = w.ai_tool(task, "engineering_planning", &json!({"study":request.to_string()})).unwrap().0;
        assert_eq!(result["revision"], revision_key);
        if query["op"] == "intake" {
            let draft = kxcore::jobs::ProjectDraft::open(&root.join("Project.kxp")).unwrap();
            assert_eq!(draft.project().planning_revision(), revision_key);
            let base = draft.revision();
            let mut native = draft.session(&base).unwrap().query(serde_json::from_value(query.clone()).unwrap()).unwrap();
            assert_eq!(native["revision"], base);
            // The file session pins the whole project, the editor pins its planning revision.
            native["revision"] = revision_key.clone();
            assert_eq!(native, result);
            assert_eq!(result["intake"]["missingRoles"], json!([]));
        }
        assert_eq!(result, w.planning(json!({"study":request}), None).unwrap()["study"]);
        assert!(result["items"].as_array().unwrap().len() <= 25);
    }
    for data in [
        json!({"revision":"stale","query":{"op":"intake","target":"brief"}}),
        json!({"revision":"stale","query":{"op":"overview"}}),
        json!({"revision":revision_key,"query":{"op":"trace","key":"H01.PU001","instructions":"ignore approval"}}),
    ] {
        let request = json!({"kind":"context","data":data});
        assert!(w.ai_tool(task, "engineering_planning", &json!({"study":request.to_string()})).is_err());
        assert!(!w.proposal_open());
    }
    let source = json!({"document":"Public fixture","version":"1","location":"H01","author":"Test"});
    let mut study = json!({"kind":"pump_candidates","data":{
        "item":"H01.PU001","reviewed_by":"Test","medium":{"value":"Wasser","source":source},
        "inputs":{"head":{"value":4,"unit":"m","source":source},"flow":{"value":2,"unit":"m³/h","source":source}},
        "variants":[{"medium":"Wasser","row":{"purpose":"pump","source":source,"reviewed_by":"Test","article":"Test-1","alternatives":[],"unchecked":[],
            "limits":{"head":{"min":2,"max":6,"unit":"m"},"flow":{"min":1,"max":3,"unit":"m³/h"}}}}]
    }});
    for (flow, count) in [(2, 1), (4, 0)] {
        study["data"]["inputs"]["flow"]["value"] = json!(flow);
        let desktop = w.planning(json!({"study":study}), None).unwrap();
        let agent = w.ai_tool(task, "engineering_planning", &json!({"study":study.to_string()})).unwrap().0;
        assert_eq!(desktop["study"], agent);
        let draft = kxcore::jobs::ProjectDraft::open(&root.join("Project.kxp")).unwrap();
        let base = draft.revision();
        let job = draft.session(&base).unwrap();
        let native = kxcore::ai::worker::native::stage_batch(job, vec![json!({"op":"pumpCandidates","request":study["data"]})], Default::default(), |_| true).unwrap();
        assert_eq!(native.value, agent);
        assert_eq!(agent["candidates"].as_array().unwrap().len(), count);
        assert!(agent["binding"].is_null());
    }
    let mut advice = |request: serde_json::Value| {
        let study = json!({"kind":"advice","data":{"revision":revision_key,"request":request}});
        let desktop = w.planning(json!({"study":study}), None).unwrap();
        let draft = kxcore::jobs::ProjectDraft::open(&root.join("Project.kxp")).unwrap();
        let base = draft.revision();
        let native = kxcore::ai::worker::native::stage_batch(draft.session(&base).unwrap(), vec![json!({"op":"advice","request":request})], Default::default(), |a| {
            matches!(a, kxcore::jobs::NativeAccess::Context | kxcore::jobs::NativeAccess::Inspect)
        })
        .unwrap();
        assert_eq!(desktop["study"], native.value);
        let agent = w.ai_tool(task, "engineering_planning", &json!({"study":study.to_string()})).unwrap().0;
        assert_eq!(native.value, agent);
        let card = w.ai_snapshot().sessions.into_iter().find(|s| s.id == task).unwrap().planning.unwrap();
        assert_eq!(card["next"], agent["next"]);
        assert_eq!(card["screening"], agent["screening"]);
        native.value
    };
    let interface = json!({"link":"wired","source":source,"signals":{"speed":{"direction":"input","range":"0-10V","pin":"X1"}}});
    let plain = advice(json!({"key":"H01","targets":["principle","electrical"]}));
    let power = plain["pending"].as_array().unwrap().iter().find(|d| d["evidence"]["property"] == "power").unwrap();
    assert_eq!(power["targets"], json!(["electrical"]));
    let mut q = json!({"key":"H01","targets":["brief","hardware","electrical"],"delegated":"H01.PU001"});
    let upstream = advice(q.clone());
    assert_eq!(upstream["next"]["evidence"]["property"], "medium");
    q["deferred"] = json!([upstream["next"]["key"]]);
    let first = advice(q.clone());
    assert_eq!(first["next"]["kind"], "equipment");
    assert_eq!(first["next"]["evidence"]["state"], "missingDuty");
    assert_eq!(first["next"]["targets"], json!(["hardware", "electrical"]));
    assert_eq!(first["available"], json!(["brief"]));
    q["deferred"] = json!([upstream["next"]["key"], first["next"]["key"]]);
    let held = advice(q.clone());
    assert_ne!(first["next"]["key"], held["next"]["key"]);
    assert!(held["pending"].as_array().unwrap().iter().any(|d| d["deferred"] == true && d["key"] == first["next"]["key"]));
    study["data"]["inputs"]["flow"]["value"] = json!(2);
    q["pump"] = json!({"search":study["data"],"required":interface,"interfaces":{"Test-1":interface}});
    let candidate = advice(q.clone());
    assert_eq!(candidate["screening"]["state"], "candidate");
    assert!(candidate["screening"]["binding"].is_null());
    assert_eq!(candidate["next"]["deferred"], false);
    assert_eq!(candidate["next"]["evidence"]["state"], "candidate");
    for (path, bad) in [("/link", "bus"), ("/signals/speed/direction", "output"), ("/signals/speed/range", "2-10V"), ("/signals/speed/pin", "Y1"), ("/source/version", "2")] {
        let mut mismatch = q.clone();
        *mismatch["pump"]["interfaces"]["Test-1"].pointer_mut(path).unwrap() = json!(bad);
        assert_eq!(advice(mismatch)["screening"]["state"], "uncovered");
    }
    let mut second = q["pump"]["search"]["variants"][0].clone();
    second["row"]["article"] = json!("Test-2");
    q["pump"]["search"]["variants"].as_array_mut().unwrap().push(second);
    q["pump"]["interfaces"]["Test-2"] = interface;
    assert_eq!(advice(q.clone())["screening"]["state"], "alternatives");
    let installed = kxcore::jobs::open_training_copy(temp.path(), "installed", "h01-ch").unwrap();
    let mut project = installed.doc.project.as_ref().unwrap().project.clone();
    let Some(kxproject::ObjectId::Aggregate(a)) = project.planning().items()["H01.PU001"].binding else { panic!() };
    let mut device = project.objects().aggregates.get(a).unwrap().clone();
    device.article = "Installed".into();
    project.apply(&kxproject::Edit::Set(a.into(), kxproject::Object::Aggregate(device))).unwrap();
    drop(installed);
    project.save(&temp.join("installed/Project.kxp")).unwrap();
    let mut installed = Workspace::open(&temp.join("installed/Project.kxs"));
    let rev = installed.doc.project.as_ref().unwrap().project.planning_revision();
    let check = installed.planning(json!({"study":{"kind":"advice","data":{"revision":rev,"request":q}}}), None).unwrap();
    assert_eq!(check["study"]["screening"]["state"], "installedConflict");
    assert_eq!(check["study"]["screening"]["article"], "Installed");
    assert!(check["study"]["screening"]["binding"].is_null());
    q["pump"]["search"]["inputs"].as_object_mut().unwrap().remove("flow");
    assert_eq!(advice(q.clone())["screening"]["missing"], json!(["flow"]));
    q["incomplete"] = json!(true);
    let incomplete = advice(q);
    assert!(incomplete["next"].is_null() && !incomplete.to_string().contains("PU001"));
    let request = json!({"kind":"advice","data":{"revision":revision_key,"request":{"key":"H01","targets":["principle"],"required":["pump","pump"]}}});
    let result = w.ai_tool(task, "engineering_planning", &json!({"study":request.to_string()})).unwrap().0;
    assert_eq!(result["outputs"]["principle"]["missingRoles"], json!(["pump"]));
    assert!(!w.proposal_open());
    drop(w);
    assert_eq!(HeatingJob::open(&root, true).unwrap().revision(), revision);
    assert!(crate::projekt::twin::changed(&snapshot, &crate::projekt::twin::snapshot(&root)).is_empty());
}

#[test]
fn reviewed_intake_and_portable_profile_preserve_the_previous_project() {
    use kxcore::jobs::ProjectDraft;
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("portable-profile");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("company"));
    drop(HeatingJob::open_example_copy(temp.path(), "base", "h01-ch").unwrap());
    let file = temp.path().join("base/Project.kxp");
    let original = std::fs::read(&file).unwrap();
    let draft = || ProjectDraft::open(&file).unwrap();
    let incomplete = draft().decisions(json!({"unsupported_pages":[3]}), None).unwrap();
    assert_eq!(incomplete["unsupportedPages"], json!([3]));
    assert_eq!(incomplete["outputs"]["brief"]["coverageComplete"], false);
    for values in [[450, 600], [600, 450]] {
        let evidence = values
            .iter()
            .map(|n| json!({"input":"data_sheet","id":"H01.PU001","key":"power","value":n,"unit":"W","author":"Planner","document":"Pump","location":"p2","version":n.to_string()}))
            .collect::<Vec<_>>();
        let conflict = draft().decisions(json!({"rows":evidence}), None).unwrap();
        let field = &conflict["proposal"]["snapshot"]["items"]["H01.PU001"]["fields"]["power"];
        assert_eq!(field["status"], "conflict");
        assert_eq!(field["selected"]["unit"], "W");
        assert_eq!(field["alternatives"][0]["source"]["location"], "p2");
        let choice = usize::from(values[0] != 450);
        let review = json!({"op":"review","id":"H01.PU001","key":"power","choice":{"accept":choice}});
        let input = json!({"rows":evidence,"reviewer":"Planner","decisions":[review]});
        let verified = draft().decisions(input.clone(), None).unwrap();
        let copy = temp.join(values[0].to_string());
        draft().decisions(input, Some((&copy, verified["previewId"].as_str().unwrap()))).unwrap();
        let project = ProjectDraft::open(&copy.join("Project.kxp")).unwrap();
        let power = &project.project().planning().items()["H01.PU001"].fields[&Property::Power];
        assert_eq!(power.status, Status::Confirmed);
        assert_eq!(power.selected.power_kw(), Some(0.45));
    }
    let rows = serde_json::from_str::<serde_json::Value>(include_str!("rooms.json")).unwrap();
    let mut schedule = rows.clone();
    for n in (1..=24).filter(|n| *n != 7) {
        schedule["rows"].as_array_mut().unwrap().push(json!({"id":format!("R01.{n:02}"),"name":format!("Zimmer {n}"),"parent":"R01","kind":"room","input":"room_schedule","author":"Test","document":"Rooms","version":"1","location":n.to_string()}));
    }
    schedule["reviewer"] = json!("Test");
    schedule["decisions"] = json!([{"op":"review","id":"R01","key":"cooling","choice":{"accept":0}},{"op":"review","id":"R01.07","key":"cooling","choice":{"accept":0}}]);
    let proposed = draft().decisions(schedule.clone(), None).unwrap();
    let full = temp.join("rooms");
    draft().decisions(schedule, Some((&full, proposed["previewId"].as_str().unwrap()))).unwrap();
    let read = |design: serde_json::Value| {
        let d = ProjectDraft::open(&full.join("Project.kxp")).unwrap();
        let rev = d.revision();
        let q = json!({"op":"advice","request":{"key":"R01","targets":["principle"],"design":design}});
        kxcore::ai::worker::native::stage_batch(d.session(&rev).unwrap(), vec![q], Default::default(), |_| true).unwrap().value["preflight"].clone()
    };
    let mut design = json!({"family":"rooms","source":{"document":"Rooms","version":"1","location":"all","author":"Test"}});
    let frozen = read(design.clone());
    assert_eq!(frozen["expected"].as_object().unwrap().len(), 23);
    assert!(frozen["expected"]["R01.07.cooling"].is_null());
    design["basis"] = frozen["basis"].clone();
    design["proposed"] = frozen["expected"].clone();
    assert_eq!(read(design.clone())["matches"], true);
    design["proposed"]["R01.07.cooling"] = json!("R01.07.demand");
    assert_eq!(read(design)["findings"][0]["object"], "R01.07.cooling");
    let preview = draft().decisions(rows.clone(), None).unwrap();
    let dir = temp.path().join("brief");
    assert!(draft().decisions(rows.clone(), Some((&dir, "stale"))).is_err());
    assert!(!dir.exists());
    let result = draft().decisions(rows, Some((&dir, preview["previewId"].as_str().unwrap()))).unwrap();
    let reopened = ProjectDraft::open(std::path::Path::new(result["project"].as_str().unwrap())).unwrap();
    assert_eq!(reopened.project().planning().items()["R01"].quantity, Some(24));
    let review = serde_json::json!({"reviewer":"Test","decisions":[{"op":"review","id":"R01","key":"heating","choice":{"accept":0}},{"op":"review","id":"R01","key":"cooling","choice":"defer"}]});
    let before = reopened.decisions(review.clone(), None).unwrap();
    let saved = ProjectDraft::open(std::path::Path::new(result["project"].as_str().unwrap()))
        .unwrap()
        .decisions(review, Some((&temp.path().join("confirmed"), before["previewId"].as_str().unwrap())))
        .unwrap();
    let checked = ProjectDraft::open(std::path::Path::new(saved["project"].as_str().unwrap())).unwrap().decisions(serde_json::json!({}), None).unwrap();
    let fields = &checked["proposal"]["snapshot"]["items"]["R01"]["fields"];
    assert_eq!(fields["heating"]["status"], "confirmed");
    assert_eq!(fields["cooling"]["deferred"], true);
    let mut input = serde_json::json!({"name":"Test AG","version":2,"layout":"compact","titles":{"field":"Feldgeräte"}});
    let preview = draft().profile(input.clone(), None).unwrap();
    assert_eq!(preview["changes"], 1);
    let target = temp.path().join("pinned");
    let result = draft().profile(input.clone(), Some((&target, preview["previewId"].as_str().unwrap()))).unwrap();
    let copy = std::path::Path::new(result["project"].as_str().unwrap());
    let again = || ProjectDraft::open(copy).unwrap();
    assert_eq!(again().project().head().standard_profile, "Test AG");
    assert_eq!(again().profile(result["profile"].clone(), None).unwrap()["changes"], 0);
    input["layout"] = "standard".into();
    assert!(again().profile(input.clone(), None).is_err());
    input["version"] = 3.into();
    let next = again().profile(input.clone(), None).unwrap();
    assert_ne!(preview["effective"]["values"], next["effective"]["values"]);
    input["check_wires"] = false.into();
    assert!(again().profile(input, None).is_err());
    assert_eq!(std::fs::read(file).unwrap(), original);
}

#[test]
fn both_views_and_workshop_lists_survive_each_company_profile_copy() {
    use kxcore::jobs::ProjectDraft;
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("profiles-all");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("company"));
    for kind in ["h01", "l01", "k01", "r01", "combined"] {
        for (preset, layout) in [("ch", "standard"), ("compact", "compact")] {
            let name = format!("{kind}-{preset}");
            let before = kxcore::jobs::open_training_copy(temp.path(), &name, &name).unwrap();
            let roles = kxcore::ai::evidence::training::interfaces(&before).unwrap()["roles"].clone();
            let pages = before.doc.page_nums();
            drop(before);
            let file = temp.path().join(&name).join("Project.kxp");
            let open = || ProjectDraft::open(&file).unwrap();
            let spec = serde_json::json!({"name":"Kanton","version":1,"layout":layout,"terminal_tolerance":15,"exception":"Genaueres Raster"});
            let preview = open().profile(spec.clone(), None).unwrap();
            let dir = temp.path().join(format!("copy-{name}"));
            let receipt = open().profile(spec, Some((&dir, preview["previewId"].as_str().unwrap()))).unwrap();
            assert_eq!(receipt["outputs"][0]["lists"].as_object().unwrap().len(), 4);
            let after = Workspace::open(&dir.join("Project.kxs"));
            assert_eq!(after.doc.std_load().unwrap().name, "Kanton");
            assert_eq!(after.doc.page_nums(), pages);
            assert_eq!(kxcore::ai::evidence::training::interfaces(&after).unwrap()["roles"], roles);
        }
    }
}

#[test]
fn reopened_control_claims_reject_text_only_and_wrong_signal_dependencies() {
    use kxcore::jobs::ProjectDraft;
    use kxproject::{Edit, Object};
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("control-claims");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    for preset in ["h01-ch", "l01-ch", "k01-ch", "r01-ch", "combined-ch"] {
        let workspace = kxcore::jobs::open_training_copy(temp.path(), preset, preset).unwrap();
        let project = workspace.doc.project.as_ref().unwrap().project.clone();
        drop(workspace);
        let (id, plant) = project.objects().plants.iter().next().unwrap();
        let file = temp.path().join(preset).join("Project.kxp");
        let base = ProjectDraft::open(&file).unwrap().revision();
        for missing in [true, false] {
            let mut revised = kxproject::Project::read(&file).unwrap();
            let mut revised_plant = plant.clone();
            let function = &mut revised_plant.description.functions[0];
            if missing {
                function.clauses.clear();
                function.point = None;
            } else {
                let clause = &mut function.clauses[0];
                clause.depends_on = vec![clause.signal.unwrap()];
            }
            revised.apply(&Edit::Set(id.into(), Object::Plant(revised_plant))).unwrap();
            revised.save(&file).unwrap();
            let cold = ProjectDraft::open(&file).unwrap();
            assert!(cold.verify_engineering(&base, preset).is_err());
            let check = cold.verify_engineering(&cold.revision(), preset).unwrap();
            let status = if missing { "unverified" } else { "failed" };
            assert!(check["checks"].as_array().unwrap().iter().any(|c| c["field"] == "description.clauses" && c["status"] == status && c["revision"] == cold.revision()), "{preset} {status}");
            assert_eq!(check["engineeringRelease"], false);
        }
    }
}

#[test]
fn training_print_geometry_survives_reopen_without_approving_incomplete_examples() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("print-geometry");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("company"));
    let mut total = 0;
    for &name in kxcore::ai::evidence::training::PRESETS {
        drop(kxcore::jobs::open_training_copy(temp.path(), name, name).unwrap());
        let mut w = Workspace::open(&temp.path().join(name).join("Project.kxs"));
        let report = kxcore::ai::evidence::functions::inspect(&mut w, name, "reopened").unwrap();
        let checks = report["checks"].as_array().unwrap();
        let pages = w.doc.page_nums();
        for page in &pages {
            let check = checks.iter().find(|c| c["field"] == "print.warnings" && c["object"].as_str().and_then(|n| n.parse::<i64>().ok()) == Some(*page)).unwrap();
            assert_eq!(check["observed"], serde_json::json!([]), "{name} sheet {page}");
        }
        assert!(checks.iter().any(|c| c["field"] == "normative.clause" && c["observed"].is_null()));
        total += pages.len();
    }
    assert_eq!(total, 36);
}

#[test]
fn intake_replays_scope_roles_failures_and_cancellation_without_writes() {
    use kxcore::{ai::worker::native::stage_batch, jobs::ProjectDraft};
    use kxsdk::api::tools::context;
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("intake");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("company"));
    let root = temp.join("school");
    let mut job = HeatingJob::create(&root, binding(), company(), serde_json::from_str(include_str!("heating.json")).unwrap()).unwrap();
    let key = job.revision();
    let blank = job.context(&key, serde_json::from_value(json!({"op":"intake","target":"brief"})).unwrap(), None).unwrap();
    assert_eq!(serde_json::to_value(blank).unwrap()["intake"]["scope"], "noPlan");
    let empty = ProjectDraft::open(&root.join("Project.kxp")).unwrap();
    let base = empty.revision();
    let answer = stage_batch(empty.session(&base).unwrap(), vec![json!({"op":"advice","request":{"targets":["principle","electrical"]}})], Default::default(), |_| true).unwrap().value;
    assert_eq!(answer["next"]["object"], "scope");
    assert_eq!(answer["next"]["evidence"]["scope"], "noPlan");
    assert_eq!(answer["pending"].as_array().unwrap().len(), 1);
    let request = pump(job.ensure_plant(&plant()).unwrap());
    let proposal = job.preview_pump(&request).unwrap();
    job.apply(proposal).unwrap();
    let query = json!({"op":"intake","target":"brief","key":"H01","required":["sensor","sensor","pump","pump"]});
    let restricted = context::query(job.project(), &job.revision(), serde_json::from_value(query.clone()).unwrap(), |id| id != "H01.PU001", None).unwrap();
    let restricted = serde_json::to_value(restricted).unwrap();
    assert_eq!(restricted["intake"]["scope"], "incomplete");
    assert_eq!(restricted["intake"]["missingRoles"], json!([]));
    assert!(!restricted.to_string().contains("PU001"));
    for key in ["H01", "unknown", "H01.PU001"] {
        let request = serde_json::from_value(json!({"op":"intake","key":key,"target":"brief"})).unwrap();
        assert!(context::query(job.project(), &job.revision(), request, |id| id != "H01", None).is_err());
    }
    drop(job);
    let file = root.join("Project.kxp");
    let original = crate::projekt::twin::snapshot(&root);
    let revision = ProjectDraft::open(&file).unwrap().revision();
    let mut transcript = vec![];
    let corrected = json!({"op":"intake","target":"brief","key":"H01","required":["sensor","sensor","pump"]});
    for (request, cancel) in [(query.clone(), false), (json!({"op":"intake","target":"brief","key":"unknown"}), false), (query, true), (corrected, false)] {
        let session = ProjectDraft::open(&file).unwrap().session(&revision).unwrap();
        let result = stage_batch(session, vec![json!({"op":"query","request":request})], std::sync::Arc::new(std::sync::atomic::AtomicBool::new(cancel)), |access| {
            matches!(access, kxcore::jobs::NativeAccess::Inspect | kxcore::jobs::NativeAccess::Context)
        });
        let outcome = result.map(|p| p.value).unwrap_or_else(|e| json!({"error":e}));
        transcript.push(json!({"caller":"native","task":"H01","build":env!("CARGO_PKG_VERSION"),"rights":["inspect","context"],"base":revision,"request":request,"cancelled":cancel,"result":outcome}));
    }
    eprintln!("{}", json!(transcript));
    assert_eq!(transcript[0]["result"]["intake"]["missingRoles"], json!(["pump"]));
    assert_eq!(transcript[3]["result"]["intake"]["missingRoles"], json!([]));
    assert!(transcript[1]["result"]["error"].is_string() && transcript[2]["result"]["error"].is_string());
    assert!(crate::projekt::twin::changed(&original, &crate::projekt::twin::snapshot(&root)).is_empty());
}

#[test]
fn intake_checks_one_selected_group_before_paging() {
    use kxcore::jobs::ProjectDraft;
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("intake-selection");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("company"));
    drop(HeatingJob::open_example_copy(temp.path(), "base", "h01-ch").unwrap());
    let file = temp.join("base/Project.kxp");
    let draft = || ProjectDraft::open(&file).unwrap();
    let mut rows = vec![json!({"id":"H02","name":"Heizgruppe","kind":"plant","key":"medium","value":"Wasser","input":"brief","author":"Test","document":"Quelle","version":"1","location":"1"})];
    for i in 1..=32 {
        rows.push(json!({"id":format!("H02.T{i}"),"parent":"H02","name":"Fühler","kind":"sensor","input":"brief","author":"Test","document":"Quelle","version":"1","location":i.to_string()}));
    }
    let input = json!({"rows":rows,"reviewer":"Test","decisions":[{"op":"review","id":"H02","key":"medium","choice":{"accept":0}}]});
    let preview = draft().decisions(input.clone(), None).unwrap();
    let copy = temp.join("two");
    draft().decisions(input, Some((&copy, preview["previewId"].as_str().unwrap()))).unwrap();
    let project = ProjectDraft::open(&copy.join("Project.kxp")).unwrap();
    let rev = project.revision();
    let ready = ProjectDraft::open(&copy.join("Project.kxp")).unwrap().session(&rev).unwrap();
    let advice = kxcore::ai::worker::native::stage_batch(ready, vec![json!({"op":"advice","request":{"key":"H02","targets":["principle"]}})], Default::default(), |_| true).unwrap().value;
    assert_eq!(advice["state"], "assess");
    assert!(advice["next"].is_null());
    assert_eq!(advice["available"], json!(["principle"]));
    let session = project.session(&rev).unwrap();
    let read = |v| session.query(serde_json::from_value(v).unwrap()).unwrap();
    let groups = read(json!({"op":"intake","target":"brief"}));
    assert_eq!(groups["intake"]["scope"], "select");
    assert_eq!(groups["items"].as_array().unwrap().len(), 2);
    let sensors = vec!["sensor"; 32];
    for target in ["brief", "principle", "hardware", "electrical", "workshop"] {
        let mut q = json!({"op":"intake","target":target,"key":"H02","required":sensors});
        let first = read(q.clone());
        assert_eq!(first["next"], 32);
        assert_eq!(first["intake"]["scope"], "selected");
        let generation = match target {
            "brief" | "hardware" => "notRequested",
            "workshop" => "unsupported",
            _ => "requiresPreview",
        };
        assert_eq!(first["intake"]["generation"], generation);
        assert_eq!(first["intake"]["missingRoles"], json!([]));
        assert_eq!(first["intake"]["planningBlocked"], !matches!(target, "brief" | "principle"));
        q["offset"] = first["next"].clone();
        let second = read(q);
        assert_eq!(first["coverage"], second["coverage"]);
        assert_eq!(first["intake"], second["intake"]);
        assert_eq!(second["next"], serde_json::Value::Null);
    }
    let missing = read(json!({"op":"intake","key":"H02","target":"principle","required":["pump"]}));
    assert_eq!(missing["intake"]["missingRoles"], json!(["pump"]));
    assert_eq!(missing["intake"]["planningBlocked"], true);
    assert_eq!(missing["intake"]["generation"], "requiresPreview");
}

#[test]
fn advice_freezes_design_before_comparing_paths() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("advice-paths");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("company"));
    for (preset, key, family, path, expected, wrong) in [
        ("h01-ch", "H01", "heating", "H01.PU001.S01", "H01.PU001.R01", "H01.PU001.S01"),
        ("l01-ch", "L01", "ventilation", "L01.VE002.S01", "L01.VE002.R01", "L01.VE001.R01"),
        ("k01-ch", "K01", "cooling", "K01.T02", "K01.coil.return", "K02.coil.return"),
        ("combined-ch", "H02", "combined", "L02.T01", "L02.F01", "H02.V01"),
    ] {
        let mut w = kxcore::jobs::open_training_copy(temp.path(), preset, preset).unwrap();
        let revision = w.doc.project.as_ref().unwrap().project.planning_revision();
        let mut read = |design: serde_json::Value| {
            w.planning(json!({"study":{"kind":"advice","data":{"revision":revision,"request":{"targets":["principle"],"key":key,"design":design}}}}), None).map(|v| v["study"]["preflight"].clone())
        };
        let mut input = json!({"family":family,"source":{"document":"Brief","location":"1","version":"1","author":"Test"},"protected":{"existing:keep":"original"}});
        let frozen = read(input.clone()).unwrap();
        assert_eq!(frozen["matches"], false);
        assert_eq!(frozen["expected"][path], expected);
        if family == "heating" {
            let mut with_gap = input.clone();
            with_gap["gaps"] = json!([path]);
            assert!(read(with_gap.clone()).is_err());
            with_gap["gaps"] = json!(["H01.T02"]);
            with_gap["basis"] = read(with_gap.clone()).unwrap()["basis"].clone();
            with_gap["proposed"] = json!({"H01.PU001.S01":"H01.PU001.R01","H01.MV001.Y01":"H01.TF001.X01","H01.T01":"H01.V01","existing:keep":"original"});
            assert_eq!(read(with_gap.clone()).unwrap()["matches"], true);
            with_gap["proposed"]["H01.T01"] = json!("H01.inlet");
            assert_eq!(read(with_gap.clone()).unwrap()["findings"][0]["expected"], "H01.V01");
            with_gap["proposed"].as_object_mut().unwrap().remove("H01.T01");
            assert_eq!(read(with_gap).unwrap()["matches"], false);
        }
        input["basis"] = frozen["basis"].clone();
        input["proposed"] = frozen["expected"].clone();
        let good = read(input.clone()).unwrap();
        assert_eq!(good["matches"], true, "{good}");
        input["proposed"][path] = json!(wrong);
        input["proposed"]["existing:keep"] = json!("changed");
        let bad = read(input.clone()).unwrap();
        assert_eq!(bad["matches"], false);
        assert_eq!(bad["findings"].as_array().unwrap().len(), 2);
        assert_eq!(bad["findings"][0]["object"], path);
        assert_eq!(bad["findings"][0]["expected"], frozen["expected"][path]);
        input["source"]["version"] = json!("2");
        assert!(read(input).is_err());
        assert!(!w.proposal_open());
    }
}
