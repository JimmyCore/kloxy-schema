//! The check pipeline: a file of steps over the rule catalogue runs by hand and on saving, and its reports are kept with
//! the project.

use kxcore::pipeline::FILE;
use kxcore::{exec, Workspace};
use kxmodel::norm::{Group, RuleId, Severity};
use kxmodel::pipeline::{Counts, Gate, Layer, Pipeline, Report, Step, StepStatus, Target, Trigger};
use std::path::{Path, PathBuf};

/// Where the project of [`open`] lies; dropping it removes it.
pub(super) struct Held {
    pub(super) kxs: PathBuf,
    pub(super) firma: PathBuf,
    _copy: kxtest::Projekt,
}

/// A kloxy project made from a copy of the sample, open in a workspace.
pub(super) fn open(tag: &str) -> (Workspace, Held) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let w = super::kxs_of(p.path());
    let (kxs, firma) = (p.path().with_extension("kxs"), p.firma());
    (w, Held { kxs, firma, _copy: p })
}

pub(super) fn put(w: &Workspace, pipeline: &Pipeline) {
    let dir = w.doc.pipeline_dir().expect("a project folder");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(FILE), serde_json::to_string_pretty(pipeline).unwrap()).unwrap();
}

/// A report without what differs from run to run.
fn plain(r: &Report) -> Report {
    let mut r = r.clone();
    r.at = 0;
    r.ms = 0;
    r.steps.iter_mut().for_each(|s| s.ms = 0);
    r
}

pub(super) fn last(w: &Workspace) -> Report {
    w.doc.check_runs().last().expect("a run").clone()
}

fn sample_steps() -> Vec<Step> {
    vec![Step::new(Target::Group(Group::Connections)), Step::new(Target::Rule(RuleId::DevLoose)), Step::new(Target::Group(Group::Pipes)), Step::new(Target::Group(Group::Designations))]
}

#[test]
fn a_pipeline_file_runs_by_hand_and_gives_its_report() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("pipeline-hand");
    let pipeline = Pipeline::new("Grundprüfung", sample_steps());
    let w = &mut k;
    put(w, &pipeline);
    let r = exec(w, "check.pipeline");
    assert!(r.ok, "{}", r.message);
    assert_eq!(r.message, "Prüfablauf «Grundprüfung»: grün, 0 Fehler, 24 Warnungen, 8 Hinweise.");
    let a = last(&k);
    assert_eq!((a.layer, a.trigger, a.red, a.counts), (Layer::Project, Trigger::Manual, false, Counts { error: 0, warning: 24, info: 8 }));
    let steps: Vec<(String, StepStatus, Counts)> = a.steps.iter().map(|s| (s.name.clone(), s.status, s.counts)).collect();
    let ran = |warning, info| Counts { error: 0, warning, info };
    assert_eq!(
        steps,
        vec![
            ("connections".to_string(), StepStatus::Ran, ran(13, 8)),
            ("Teilsymbol lose".to_string(), StepStatus::Ran, ran(4, 0)),
            ("pipes".to_string(), StepStatus::Ran, ran(6, 0)),
            ("designations".to_string(), StepStatus::Ran, ran(1, 0)),
        ]
    );
    assert!(a.steps[1].found.iter().all(|f| f.rule == RuleId::DevLoose && !f.objs.is_empty()), "findings name their rule and elements");
    assert_eq!(a.findings().count(), 32);
    assert!(k.info().dirty, "the report is a change of the project until it is saved");
}

#[test]
fn a_step_switched_off_a_severity_and_a_sheet_change_what_the_step_reports() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("pipeline-params");
    let mut loose = Step::new(Target::Rule(RuleId::DevLoose));
    loose.severity = Some(Severity::Error);
    let mut pipes = Step::new(Target::Group(Group::Pipes));
    pipes.enabled = false;
    let mut nowhere = Step::new(Target::Group(Group::Connections));
    nowhere.sheets = vec![9999];
    let pipeline = Pipeline::new("Parameter", vec![loose, pipes, nowhere]);
    let w = &mut k;
    put(w, &pipeline);
    let r = exec(w, "check.pipeline");
    assert_eq!(r.message, "Prüfablauf «Parameter»: rot, 4 Fehler, 0 Warnungen, 0 Hinweise.");
    let a = last(&k);
    assert!(a.red);
    assert_eq!(a.steps[0].counts, Counts { error: 4, warning: 0, info: 0 });
    assert!(a.steps[0].found.iter().all(|f| f.severity == Severity::Error), "the step gives its findings its severity");
    assert_eq!((a.steps[1].status, a.steps[1].counts, a.steps[1].found.len()), (StepStatus::Off, Counts::default(), 0), "a step switched off runs nothing");
    assert_eq!((a.steps[2].status, a.steps[2].counts), (StepStatus::Ran, Counts::default()), "no finding on the sheets of the step");
}

#[test]
fn the_gate_decides_which_severity_makes_the_run_red() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("pipeline-gate");
    let loose = Step::new(Target::Rule(RuleId::DevLoose));
    let mut as_error = loose.clone();
    as_error.severity = Some(Severity::Error);
    let pipeline = |steps: Vec<Step>, red_from| {
        let mut p = Pipeline::new("Tor", steps);
        p.gate = Gate { red_from };
        p
    };
    let w = &mut k;
    let red = |w: &mut Workspace, p: Pipeline| {
        put(w, &p);
        assert!(exec(w, "check.pipeline").ok);
        last(w).red
    };
    assert!(!red(w, pipeline(vec![loose.clone()], Some(Severity::Error))), "warnings do not stop a gate set to errors");
    assert!(red(w, pipeline(vec![loose.clone()], Some(Severity::Warning))));
    assert!(red(w, pipeline(vec![as_error.clone()], Some(Severity::Error))));
    assert!(!red(w, pipeline(vec![as_error.clone()], None)), "a gate without a level is never red");
}

#[test]
fn the_attributes_step_runs_on_a_kloxy_project() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("pipeline-notrun");
    let pipeline = Pipeline::new("Attribute", vec![Step::new(Target::Group(Group::Attributes))]);
    put(&k, &pipeline);
    assert!(exec(&mut k, "check.pipeline").ok);
    assert_eq!((last(&k).steps[0].status, last(&k).red), (StepStatus::Ran, false));
}

#[test]
fn a_pipeline_that_starts_on_saving_runs_when_the_project_is_saved() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("pipeline-save");
    let mut pipeline = Pipeline::new("Beim Speichern", sample_steps());
    let w = &mut k;
    put(w, &pipeline);
    let saved = exec(w, "file.save");
    assert!(saved.ok && !saved.message.contains("Prüfablauf"), "a pipeline that starts by hand does not run on saving: {}", saved.message);
    assert!(w.doc.check_runs().is_empty());
    pipeline.triggers = vec![Trigger::Manual, Trigger::Save];
    let w = &mut k;
    put(w, &pipeline);
    let saved = exec(w, "file.save");
    assert!(saved.ok && saved.message.contains("Prüfablauf «Beim Speichern»: grün, 0 Fehler, 24 Warnungen, 8 Hinweise."), "{}", saved.message);
    assert_eq!(w.doc.check_runs().len(), 1);
    assert_eq!(last(w).trigger, Trigger::Save);
    assert!(!w.info().dirty, "the report is written with the save");
}

#[test]
fn what_the_run_on_saving_finds_never_stops_the_save() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("pipeline-save-red");
    let mut step = Step::new(Target::Rule(RuleId::DevLoose));
    step.severity = Some(Severity::Error);
    let mut pipeline = Pipeline::new("Rot", vec![step]);
    pipeline.triggers = vec![Trigger::Save];
    let w = &mut k;
    put(w, &pipeline);
    let saved = exec(w, "file.save");
    assert!(saved.ok && saved.message.contains("rot, 4 Fehler"), "{}", saved.message);
    assert!(last(w).red && !w.info().dirty);
}

#[test]
fn the_reports_reopen_with_the_project() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, held) = open("pipeline-reopen");
    let pipeline = Pipeline::new("Wieder öffnen", sample_steps());
    let w = &mut k;
    put(w, &pipeline);
    assert!(exec(w, "check.pipeline").ok);
    assert!(exec(w, "check.pipeline").ok);
    assert!(exec(w, "file.save").ok);
    let kept = k.doc.check_runs().to_vec();
    assert_eq!(kept.len(), 2, "every run is kept: the runs are a history");
    drop(k);
    let again = Workspace::open(&held.kxs);
    assert_eq!(again.doc.check_runs(), kept, "a kloxy project keeps them in checks.json");
    assert!(held.kxs.join("checks.json").is_file());
    assert!(!again.info().dirty);
}

#[test]
fn a_report_that_is_not_saved_is_not_there_when_the_project_opens_again() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, held) = open("pipeline-unsaved");
    let w = &mut k;
    put(w, &Pipeline::new("Ohne Speichern", sample_steps()));
    assert!(exec(w, "check.pipeline").ok);
    drop(k);
    assert!(Workspace::open(&held.kxs).doc.check_runs().is_empty());
}

#[test]
fn a_pipeline_file_with_a_fault_is_refused_with_its_place_and_does_not_stop_saving() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, _p) = open("pipeline-broken");
    let w = &mut k;
    assert!(!exec(w, "check.pipeline").ok, "without a pipeline file there is nothing to run");
    let dir = w.doc.pipeline_dir().unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(FILE), "{\n  \"format\": \"kloxy-pipeline\",\n  \"version\": 1,\n  \"name\": \"x\",\n  \"steps\": [{ \"run\": { \"rule\": \"no_such_rule\" } }]\n}\n").unwrap();
    let r = exec(w, "check.pipeline");
    assert!(!r.ok && r.message.starts_with("Der Prüfablauf lief nicht: pipeline.json, Zeile 5:") && r.message.contains("no_such_rule"), "{}", r.message);
    let saved = exec(w, "file.save");
    assert!(saved.ok, "{}", saved.message);
    assert!(w.doc.check_runs().is_empty());
}

#[test]
fn the_project_file_gives_the_name_and_the_company_file_the_rest() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (k, held) = open("pipeline-layers");
    let firma = held.firma.clone();
    let _firm = kxcore::projdata::CompanyDirHere::enter(&firma);
    let w = &k;
    assert!(w.doc.pipeline().unwrap().is_none(), "no file anywhere");
    std::fs::write(firma.join(FILE), serde_json::to_string(&Pipeline::new("Firma", vec![])).unwrap()).unwrap();
    let w = &k;
    let (layer, found) = w.doc.pipeline().unwrap().expect("the company pipeline");
    assert_eq!((layer, found.name.as_str()), (Layer::Company, "Firma"));
    let w = &k;
    put(w, &Pipeline::new("Projekt", vec![]));
    let (layer, found) = w.doc.pipeline().unwrap().expect("the project pipeline");
    assert_eq!((layer, found.name.as_str()), (Layer::Project, "Projekt"));
    let dirs = kxcore::layers::Dirs { project: None, company: firma.clone() };
    let found = kxcore::layers::resolve_all(&kxcore::layers::load(&dirs).unwrap()).unwrap().expect("the company file");
    assert_eq!((found.top, found.name.as_str()), (Some(Layer::Company), "Firma"));
    let nowhere = kxcore::layers::Dirs { project: None, company: Path::new("no-such-folder").to_path_buf() };
    assert!(kxcore::layers::resolve_all(&kxcore::layers::load(&nowhere).unwrap()).unwrap().is_none());
}

#[test]
fn a_company_pipeline_runs_on_a_project_without_one_and_the_report_names_its_layer() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut k, held) = open("pipeline-company");
    let firma = held.firma.clone();
    let _firm = kxcore::projdata::CompanyDirHere::enter(&firma);
    std::fs::write(firma.join(FILE), serde_json::to_string(&Pipeline::new("Firma", sample_steps())).unwrap()).unwrap();
    assert!(exec(&mut k, "check.pipeline").ok);
    assert_eq!(last(&k).layer, Layer::Company);
}

/// A pipeline file as a person writes it: with what it names, and what it leaves out taking the default.
#[test]
fn the_file_format_reads_what_a_person_writes_and_refuses_what_it_does_not_know() {
    let text = r#"{
        "format": "kloxy-pipeline",
        "version": 1,
        "name": "Freigabe",
        "triggers": ["manual", "save"],
        "gate": { "red_from": "warning" },
        "steps": [
            { "run": { "group": "connections" } },
            { "name": "Kurzschluss", "run": { "rule": "conn_short_circuit" }, "severity": "error", "sheets": [101, 102] },
            { "run": { "group": "pipes" }, "enabled": false }
        ]
    }"#;
    let p: Pipeline = serde_json::from_str(text).unwrap();
    assert_eq!(p.triggers, vec![Trigger::Manual, Trigger::Save]);
    assert_eq!(p.gate, Gate { red_from: Some(Severity::Warning) });
    assert_eq!((p.steps[0].enabled, p.steps[0].severity, p.steps[0].sheets.len()), (true, None, 0));
    assert_eq!(
        (p.steps[1].run, p.steps[1].label(), p.steps[1].severity, p.steps[1].sheets.clone()),
        (Target::Rule(RuleId::ConnShortCircuit), "Kurzschluss".to_string(), Some(Severity::Error), vec![101, 102])
    );
    assert!(!p.steps[2].enabled);
    assert_eq!(serde_json::from_str::<Pipeline>(&serde_json::to_string(&p).unwrap()).unwrap(), p, "writing and reading give the same pipeline");

    let minimal: Pipeline = serde_json::from_str(r#"{ "format": "kloxy-pipeline", "version": 1, "name": "m", "steps": [] }"#).unwrap();
    assert_eq!((minimal.triggers, minimal.gate), (vec![Trigger::Manual], Gate { red_from: Some(Severity::Error) }));
    let null_gate: Pipeline = serde_json::from_str(r#"{ "format": "kloxy-pipeline", "version": 1, "name": "m", "gate": { "red_from": null }, "steps": [] }"#).unwrap();
    assert_eq!(null_gate.gate.red_from, None);

    for bad in [
        r#"{ "format": "kloxy-pipeline", "version": 1, "name": "m", "steps": [], "colour": 1 }"#,
        r#"{ "format": "kloxy-pipeline", "version": 1, "name": "m", "steps": [{ "run": { "group": "connections" }, "colour": 1 }] }"#,
        r#"{ "format": "kloxy-pipeline", "version": 1, "name": "m", "steps": [{ "run": { "group": "no_such_group" } }] }"#,
        r#"{ "format": "kloxy-pipeline", "version": 1, "name": "m", "triggers": ["on_full_moon"], "steps": [] }"#,
    ] {
        assert!(serde_json::from_str::<Pipeline>(bad).is_err(), "{bad}");
    }
}

/// The schema of the file is generated from the types and stands in `docs/reference/pipeline.schema.json`. Write it anew:
/// `KX_WRITE_SCHEMA=1 cargo test -p kxcore --test it pipeline::`.
#[test]
fn the_schema_file_follows_the_types() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/reference/pipeline.schema.json");
    let now = kxcore::pipeline::schema();
    for named in ["conn_short_circuit", "connections", "red_from", "kloxy-pipeline", "\"save\""] {
        assert!(now.contains(named), "the schema does not name {named}");
    }
    if std::env::var_os("KX_WRITE_SCHEMA").is_some() {
        std::fs::write(&path, &now).unwrap();
    }
    let file = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(file == now, "docs/reference/pipeline.schema.json ist veraltet: KX_WRITE_SCHEMA=1 cargo test -p kxcore --test it pipeline::");
}

#[test]
fn every_rule_and_group_of_the_catalogue_can_be_a_step() {
    for r in kxmodel::norm::RULES {
        let step = Step::new(Target::Rule(r.id));
        let again: Step = serde_json::from_str(&serde_json::to_string(&step).unwrap()).unwrap();
        assert_eq!(again, step, "{:?}", r.id);
    }
    for g in Group::ALL {
        let step = Step::new(Target::Group(g));
        assert_eq!(serde_json::from_str::<Step>(&serde_json::to_string(&step).unwrap()).unwrap(), step, "{g:?}");
    }
}

/// Opens the EWF project as its twin.
fn open_twin(path: &Path) -> Workspace {
    let w = Workspace::open(path);
    assert!(w.doc.twin.is_some(), "opened as the twin: {:?}", w.info().error);
    w
}

/// Runs the pipeline by hand and saves.
fn run_and_save(w: &mut Workspace) {
    assert!(exec(w, "check.pipeline").ok);
    let saved = exec(w, "file.save");
    assert!(saved.ok, "{}", saved.message);
}

/// A run of the pipeline made on the EWF project itself, as another program that edits it would leave it: the report is put
/// into the project file next to the EWF project. The report comes from a run on a copy of the sample.
fn run_on_ewf_side(ewf: &Path, tag: &str) -> Report {
    let copy = kxtest::Projekt::mehrzweckhalle(tag);
    let mut w = Workspace::open(copy.path());
    put(&w, &Pipeline::new("Zwilling", sample_steps()));
    assert!(exec(&mut w, "check.pipeline").ok);
    let report = last(&w);
    let side = kxsdk::api::project::sidecar::sidecar_path(ewf);
    let mut file = kxsdk::api::project::sidecar::KProject::load(&side).unwrap_or_default();
    file.checks.push(report.clone());
    file.save(&side).unwrap();
    report
}

/// The runs the project file of the EWF project keeps.
fn runs_in_ewf(ewf: &Path) -> Vec<Report> {
    kxsdk::api::project::sidecar::KProject::load(&kxsdk::api::project::sidecar::sidecar_path(ewf)).map(|k| k.checks.runs).unwrap_or_default()
}

#[test]
fn the_history_goes_between_an_ewf_project_and_its_twin_both_ways() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("pipeline-twin");
    // the twin is made first, so there is a link that knows the history of the EWF project as empty
    drop(open_twin(p.path()));

    let from_ewf = vec![run_on_ewf_side(p.path(), "pipeline-twin-other")];

    let mut twin = open_twin(p.path());
    assert_eq!(twin.doc.check_runs(), from_ewf, "a run made on EWF is in the twin");
    assert!(twin.info().notice.is_some_and(|n| n.contains("Prüfberichte")));
    put(&twin, &Pipeline::new("Zwilling", sample_steps()));
    run_and_save(&mut twin);
    let both = twin.doc.check_runs().to_vec();
    assert_eq!((both.len(), &both[..1]), (2, &from_ewf[..]));
    assert_eq!(plain(&both[0]), plain(&both[1]), "the twin finds what the EWF project found");
    drop(twin);

    assert_eq!(runs_in_ewf(p.path()), both, "a run made in the twin is in the EWF project after saving");
}

#[test]
fn a_twin_made_from_an_ewf_project_starts_with_its_history() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("pipeline-twin-made");
    let kept = vec![run_on_ewf_side(p.path(), "pipeline-twin-made-other")];
    assert_eq!(open_twin(p.path()).doc.check_runs(), kept);
}

#[test]
fn where_both_sides_ran_since_the_last_sync_the_twin_keeps_its_own_history() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("pipeline-twin-conflict");
    drop(open_twin(p.path()));
    let mut twin = open_twin(p.path());
    put(&twin, &Pipeline::new("Zwilling", sample_steps()));
    // the EWF project runs while the twin is open, then the twin runs too: its write-back finds the EWF project changed
    run_on_ewf_side(p.path(), "pipeline-twin-conflict-other");
    assert!(exec(&mut twin, "check.pipeline").ok);
    let own = twin.doc.check_runs().to_vec();
    assert!(exec(&mut twin, "file.save").ok);
    drop(twin);

    let again = open_twin(p.path());
    assert_eq!(again.doc.check_runs(), own, "the twin keeps its own history");
    assert!(again.info().notice.is_some_and(|n| n.contains("Die Prüfberichte wurden in beiden Schemas geändert")));
}
