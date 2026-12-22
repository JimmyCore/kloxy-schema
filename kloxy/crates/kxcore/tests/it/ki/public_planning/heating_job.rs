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
