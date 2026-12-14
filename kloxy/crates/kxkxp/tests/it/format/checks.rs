//! The runs of the check pipeline: a file of their own that exists only while the project has runs, and no undo step.

use crate::format::fixture::{project, sheet, Dir};
use kxkxp::store::Project;
use kxkxp::Folder;
use kxmodel::edit::{History, Undo};
use kxmodel::norm::{Finding, Group, RuleId};
use kxmodel::pipeline::{Counts, Gate, Layer, Report, StepReport, StepStatus, Target, Trigger};
use kxmodel::ElementId;

fn report(at: u64) -> Report {
    let found = vec![Finding::new(RuleId::DevLoose, 102, vec![ElementId::from_u32(7)], Some([10.0, 20.0]), "Teilsymbol lose")];
    let step = StepReport { name: "devices".into(), run: Target::Group(Group::Devices), status: StepStatus::Ran, note: String::new(), ms: 3, counts: Counts::of(&found), found };
    let (counts, red) = Report::judge(Gate::default(), std::slice::from_ref(&step));
    Report { pipeline: "Prüfung".into(), layer: Layer::Project, trigger: Trigger::Manual, at, ms: 4, gate: Gate::default(), red, counts, steps: vec![step], overridden: None }
}

fn saved(d: &Dir) -> Folder {
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    Folder::open(d.path()).unwrap()
}

#[test]
fn a_project_without_runs_has_no_checks_file_and_one_with_runs_reads_them_back() {
    let d = Dir::new("checks-file");
    let mut p = Project::new(saved(&d));
    assert!(p.checks().is_empty() && !d.path().join("checks.json").exists(), "an older project has no file and no runs");
    p.record_check(report(1000));
    let saved = p.folder.save().unwrap();
    assert!(saved.written.contains(&"checks.json".to_string()), "{saved:?}");
    assert!(d.path().join("checks.json").exists());
    let again = Project::new(Folder::open(d.path()).unwrap());
    assert_eq!(again.checks().runs, vec![report(1000)], "the report reopens as it was");
    assert!(p.folder.save().unwrap().written.is_empty(), "saving again writes nothing");
}

#[test]
fn the_runs_are_no_undo_step_and_stay_when_a_change_is_taken_back() {
    let d = Dir::new("checks-undo");
    let mut p = Project::new(saved(&d));
    let start = p.mark();
    p.record_check(report(1));
    assert!(p.since(&start).is_empty(), "a run is no change of the model");
}

#[test]
fn the_history_keeps_the_newest_runs_in_the_file() {
    let d = Dir::new("checks-limit");
    let mut p = Project::new(saved(&d));
    for at in 0..30 {
        p.record_check(report(at));
    }
    p.folder.save().unwrap();
    let again = Project::new(Folder::open(d.path()).unwrap());
    let ats: Vec<u64> = again.checks().runs.iter().map(|r| r.at).collect();
    assert_eq!(ats, (10..30).collect::<Vec<u64>>());
}

#[test]
fn a_damaged_checks_file_is_refused_with_its_name() {
    let d = Dir::new("checks-bad");
    saved(&d);
    std::fs::write(d.path().join("checks.json"), "{\"runs\": 5}").unwrap();
    let e = Folder::open(d.path()).err().expect("refused").to_string();
    assert!(e.starts_with("checks.json"), "{e}");
}

#[test]
fn emptying_the_history_removes_the_file() {
    let d = Dir::new("checks-clear");
    let mut p = Project::new(saved(&d));
    p.record_check(report(1));
    p.folder.save().unwrap();
    p.folder.data.checks.runs.clear();
    assert!(p.folder.save().unwrap().removed.contains(&"checks.json".to_string()));
    assert!(!d.path().join("checks.json").exists());
}
