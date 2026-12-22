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
        drop(w);
        let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(root.join("job.json")).unwrap()).unwrap();
        assert_eq!(manifest["profile"], serde_json::to_value(&profile).unwrap());
        let job = HeatingJob::open(&root, false).unwrap();
        let project = job.project();
        let (id, point) = project.objects().data_points.iter().find(|(_, p)| p.function == PointFunction::Feedback).unwrap();
        assert_eq!(point.key("H01"), "H01.PU001.R01");
        let point = ObjectId::from(id);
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
        crate::projekt::apply_edit(&mut w, e, |sheet| kxmodel::edit::Edit::Move { sheet, ids: vec![terminal_id], by: [0., 10.], wires: kxmodel::edit::Wires::Follow });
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
