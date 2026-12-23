//! Replay the two reviewed operations using a real private project and a cold editor.
use kxcore::{
    ai::worker::{heating::stage, Failure},
    jobs::{HeatingInput, HeatingJob},
    Workspace,
};
use kxproject::planning::{Property, Status};
use kxsdk::api::tools::engineering::JobError;
use std::{
    cell::Cell,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

const ENTRY: &str = kxcore::ai::worker::heating::EXAMPLE;

#[test]
fn staged_heating_job_preserves_sources_and_rechecks_host_authority() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("heating-worker");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("Company"));
    let root = temp.join("Schule Zürich");
    let binding = HeatingInput {
        project: "school".into(),
        input: "heating".into(),
        version: "1".into(),
        group_key: "heating/main".into(),
        group_id: "H01".into(),
        pump_key: "circulation".into(),
        pump_id: "H01.PU001".into(),
    };
    let mut job = HeatingJob::create(&root, binding, super::company(), serde_json::from_str(include_str!("heating.json")).unwrap()).unwrap();
    let bytes = || crate::projekt::twin::snapshot(&root);
    let base = job.revision();
    let original = bytes();
    let granted = Cell::new(true);
    let allowed = || granted.get();
    for script in [ENTRY.replace("circulation", "foreign"), ENTRY.replace("return pump;", "throw Error('stop');"), ENTRY.replace("return pump;", "kx.run_command({});")] {
        assert!(stage(&mut job, &base, &script, Arc::default(), &allowed).is_err());
        assert!(crate::projekt::twin::changed(&original, &bytes()).is_empty());
    }
    let stop = Arc::new(AtomicBool::new(false));
    let trial = stage(&mut job, &base, ENTRY, stop.clone(), &allowed).unwrap();
    assert_eq!(trial.calls, 2);
    assert_eq!(trial.pump().pump, "H01.PU001");
    assert!(trial.affected().iter().any(|id| id == "H01.PU001"));
    assert!(crate::projekt::twin::changed(&original, &bytes()).is_empty());
    stop.store(true, Ordering::Relaxed);
    assert!(matches!(trial.apply(), Err(Failure::Cancelled)));
    let trial = stage(&mut job, &base, ENTRY, Arc::default(), &allowed).unwrap();
    granted.set(false);
    assert!(matches!(trial.apply(), Err(Failure::Denied)));
    granted.set(true);
    assert!(crate::projekt::twin::changed(&original, &bytes()).is_empty());
    // Withdraw authorisation after the initial apply check, while deriving the final delta.
    let at_commit = Cell::new(false);
    let checks = Cell::new(0);
    let revoke = || {
        if at_commit.get() {
            checks.set(checks.get() + 1);
        }
        checks.get() < 2
    };
    let pending = stage(&mut job, &base, ENTRY, Arc::default(), &revoke).unwrap();
    at_commit.set(true);
    assert!(pending.apply().is_err());
    assert_eq!(checks.get(), 2);
    assert_eq!(job.revision(), base);
    assert!(crate::projekt::twin::changed(&original, &bytes()).is_empty());
    let pump = stage(&mut job, &base, ENTRY, Arc::default(), &allowed).unwrap().apply().unwrap();
    assert_ne!(pump.group.revision, base);
    assert!(matches!(stage(&mut job, &base, ENTRY, Arc::default(), &allowed), Err(Failure::Contract(JobError::StaleRevision {}))));
    drop(job);
    let current = bytes();
    assert_eq!(current["job.json"], original["job.json"]);
    let studio = Workspace::open(&root.join("Project.kxs"));
    let items = studio.doc.project.as_ref().unwrap().project.planning().items();
    assert_eq!(items.len(), 5);
    assert_eq!(items["H01.PU001"].fields[&Property::Communication].status, Status::Proposed);
    assert!(!items["H01.PU001"].fields.contains_key(&Property::Power));
    drop(studio);
    let mut job = HeatingJob::open(&root, false).unwrap();
    let repeat = stage(&mut job, &pump.group.revision, ENTRY, Arc::default(), &allowed).unwrap();
    assert!(repeat.affected().is_empty());
    assert_eq!(repeat.apply().unwrap().group.revision, pump.group.revision);
    drop(job);
    let mut protected = HeatingJob::open(&root, true).unwrap();
    assert!(matches!(stage(&mut protected, &pump.group.revision, ENTRY, Arc::default(), &allowed), Err(Failure::Contract(JobError::ProtectedEdit {}))));
}

#[test]
fn native_permissions_follow_each_operation_until_publication() {
    use kxcore::{
        ai::worker::native::stage_batch,
        jobs::{NativeAccess, ProjectDraft},
    };
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("native-rights");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("Company"));
    drop(HeatingJob::open_example_copy(temp.path(), "source", "h01-ch").unwrap());
    let file = temp.join("source/Project.kxp");
    let original = std::fs::read(&file).unwrap();
    let job = || {
        let draft = ProjectDraft::open(&file).unwrap();
        let base = draft.revision();
        draft.session(&base).unwrap()
    };
    let denied = Cell::new(NativeAccess::Rename);
    let permitted = |op| op != denied.get();
    let id = job().info()["drawings"][0]["id"].clone();
    let script = || vec![serde_json::json!({"op":"rename", "drawing":id,"name":"Updated"})];
    assert!(stage_batch(job(), script(), Arc::default(), permitted).is_err());
    denied.set(NativeAccess::History);
    let mut caught = script();
    caught.push(serde_json::json!({"op":"history"}));
    assert!(stage_batch(job(), caught, Arc::default(), permitted).is_err());
    let preview = stage_batch(job(), script(), Arc::default(), permitted).unwrap();
    denied.set(NativeAccess::Rename);
    let target = temp.join("result");
    assert!(preview.publish(&target, false).is_err());
    denied.set(NativeAccess::Detach);
    let mut archive = stage_batch(job(), script(), Arc::default(), permitted).unwrap();
    assert!(archive.review_archive().unwrap().is_empty());
    let dir = file.with_extension("kxp.history");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("index.json"), b"invalid").unwrap();
    assert!(archive.publish(&target, true).is_err());
    assert!(!target.exists());
    assert_eq!(std::fs::read(file).unwrap(), original);
}
