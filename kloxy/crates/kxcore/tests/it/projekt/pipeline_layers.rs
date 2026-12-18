//! The layers of the check pipeline (profile, company, project): what each layer may change, where each step comes from,
//! that a project step leaves the company file as it is, and the trial run on the open project.

use super::pipeline::{open, put};
use kxcore::layers::{self, Dirs, PipelineEdit};
use kxcore::pipeline::FILE;
use kxcore::projdata::CompanyDirHere;
use kxcore::settings::SettingsHere;
use kxcore::step_kinds::{self, Field, ParamKind};
use kxcore::users::{Role, SignedIn, SignedInHere};
use kxcore::{exec, Workspace};
use kxmodel::norm::{Group, RuleId, Severity};
use kxmodel::pipeline::{Gate, Layer, Pipeline, Step, StepStatus, Target, Trigger};
use serde_json::json;

fn dirs(w: &Workspace) -> Dirs {
    w.doc.pipeline_dirs()
}

/// What a window would send to write the layer: the steps it shows, changed by `f`.
fn edit(w: &Workspace, scope: Layer, f: impl FnOnce(&mut Vec<Step>)) -> PipelineEdit {
    let v = w.doc.pipeline_view(scope).expect("the view");
    let mut steps: Vec<Step> = v.steps.iter().map(|s| s.step.clone()).collect();
    f(&mut steps);
    PipelineEdit { name: v.name, triggers: v.triggers, gate: v.gate, steps }
}

fn step(id: &str, run: Target) -> Step {
    let mut s = Step::new(run);
    s.id = id.to_string();
    s
}

/// Signs in a person who maintains the standard.
fn manager() -> SignedInHere {
    SignedInHere::enter(SignedIn::named("anna", "Anna", &[Role::Standard]))
}

fn ids(v: &layers::PipelineView) -> Vec<&str> {
    v.steps.iter().map(|s| s.id.as_str()).collect()
}

fn origins(v: &layers::PipelineView) -> Vec<(&str, Layer)> {
    v.steps.iter().map(|s| (s.id.as_str(), s.origin)).collect()
}

#[test]
fn a_project_step_leaves_the_company_file_byte_identical() {
    let _settings = SettingsHere::enter();
    let (w, held) = open("layers-company-bytes");
    let _firm = CompanyDirHere::enter(&held.firma);
    let _who = manager();
    // the company builds on the shipped profile and adds a step of its own
    let company = edit(&w, Layer::Company, |_| {});
    layers::set_profile(&dirs(&w), Layer::Company, "iec-basis").unwrap();
    let mut company = PipelineEdit { steps: edit(&w, Layer::Company, |_| {}).steps, ..company };
    company.steps.push(step("lose", Target::Rule(RuleId::DevLoose)));
    layers::save(&dirs(&w), Layer::Company, company).unwrap();
    let file = dirs(&w).file(Layer::Company).unwrap();
    let before = std::fs::read(&file).unwrap();

    // the project adds a step of its own and switches off one of the company's
    let changed = edit(&w, Layer::Project, |steps| {
        steps.push(step("kurzschluss", Target::Rule(RuleId::ConnShortCircuit)));
        steps.iter_mut().find(|s| s.id == "group:pipes").unwrap().enabled = false;
    });
    let view = layers::save(&dirs(&w), Layer::Project, changed).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), before, "saving the project layer does not write the company file");

    let o = origins(&view);
    assert_eq!(o.iter().filter(|(_, l)| *l == Layer::Profile).count(), 6, "the six steps of the profile");
    assert!(o.contains(&("lose", Layer::Company)) && o.contains(&("kurzschluss", Layer::Project)), "{o:?}");
    let pipes = view.steps.iter().find(|s| s.id == "group:pipes").unwrap();
    assert_eq!((pipes.step.enabled, pipes.origin, pipes.overridden.clone()), (false, Layer::Profile, vec![Layer::Project]));

    // the project file holds only what differs: its own step and the changed one
    let project = layers::load(&dirs(&w)).unwrap().project.expect("the project file");
    assert_eq!(project.steps.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["group:pipes", "kurzschluss"]);
    assert!(project.removed.is_empty() && project.order.is_empty() && project.profile.is_empty());

    // the company's own view is unchanged
    let company_view = w.doc.pipeline_view(Layer::Company).unwrap();
    assert!(!ids(&company_view).contains(&"kurzschluss") && company_view.steps.iter().all(|s| s.step.enabled));
}

#[test]
fn a_layer_adds_removes_reorders_and_overrides_and_the_view_names_the_origin_of_each_step() {
    let _settings = SettingsHere::enter();
    let (w, held) = open("layers-ops");
    let _firm = CompanyDirHere::enter(&held.firma);
    let _who = manager();
    layers::set_profile(&dirs(&w), Layer::Company, "iec-basis").unwrap();
    let v = w.doc.pipeline_view(Layer::Company).unwrap();
    assert_eq!(ids(&v), vec!["group:connections", "group:designations", "group:devices", "group:forms", "group:texts", "group:pipes"]);
    assert!(v.steps.iter().all(|s| s.origin == Layer::Profile && s.overridden.is_empty()));
    assert_eq!((v.profile.as_str(), v.profile_in_use.as_str(), v.exists), ("iec-basis", "iec-basis", true));

    // company: take one out, move one to the front, add one, raise a severity
    let company = edit(&w, Layer::Company, |steps| {
        steps.retain(|s| s.id != "group:forms");
        let texts = steps.remove(steps.iter().position(|s| s.id == "group:texts").unwrap());
        steps.insert(0, texts);
        steps.push(step("kurzschluss", Target::Rule(RuleId::ConnShortCircuit)));
        steps.iter_mut().find(|s| s.id == "group:devices").unwrap().severity = Some(Severity::Error);
    });
    let v = layers::save(&dirs(&w), Layer::Company, company).unwrap();
    assert_eq!(ids(&v), vec!["group:texts", "group:connections", "group:designations", "group:devices", "group:pipes", "kurzschluss"]);
    assert_eq!(origins(&v).last(), Some(&("kurzschluss", Layer::Company)));
    let devices = v.steps.iter().find(|s| s.id == "group:devices").unwrap();
    assert_eq!((devices.step.severity, devices.overridden.clone()), (Some(Severity::Error), vec![Layer::Company]));
    let file = layers::load(&dirs(&w)).unwrap().company.unwrap();
    assert_eq!(file.removed, vec!["group:forms".to_string()]);
    assert!(!file.order.is_empty());

    // project: sees the company's pipeline, moves the new step to the front and removes another
    let project = edit(&w, Layer::Project, |steps| {
        steps.retain(|s| s.id != "group:pipes");
        let last = steps.pop().unwrap();
        steps.insert(0, last);
    });
    let v = layers::save(&dirs(&w), Layer::Project, project).unwrap();
    assert_eq!(ids(&v), vec!["kurzschluss", "group:texts", "group:connections", "group:designations", "group:devices"]);
    // and the company still has its own order
    assert_eq!(ids(&w.doc.pipeline_view(Layer::Company).unwrap())[0], "group:texts");

    // the pipeline that runs is the project's
    let (layer, pipeline) = w.doc.pipeline().unwrap().expect("a pipeline");
    assert_eq!(layer, Layer::Project);
    assert_eq!(pipeline.steps.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ids(&v));

    // clearing the project layer gives back what the company has
    let v = layers::clear(&dirs(&w), Layer::Project).unwrap();
    assert!(!v.exists);
    assert_eq!(ids(&v)[0], "group:texts");
    assert!(ids(&v).contains(&"group:pipes"));
}

#[test]
fn the_company_layer_is_changed_only_by_who_maintains_the_standard_and_the_project_layer_only_in_a_project() {
    let _settings = SettingsHere::enter();
    let (w, held) = open("layers-roles");
    let _firm = CompanyDirHere::enter(&held.firma);
    let v = w.doc.pipeline_view(Layer::Company).unwrap();
    assert!(!v.editable && v.why_not.contains("Firmenstandard pflegt"), "{}", v.why_not);
    let refused = layers::save(&dirs(&w), Layer::Company, edit(&w, Layer::Company, |s| s.push(step("a", Target::Group(Group::Pipes)))));
    assert!(refused.unwrap_err().contains("Firmenstandard pflegt"));
    assert!(!dirs(&w).file(Layer::Company).unwrap().exists(), "nothing was written");
    assert!(w.doc.pipeline_view(Layer::Project).unwrap().editable);
    let _who = manager();
    assert!(w.doc.pipeline_view(Layer::Company).unwrap().editable);

    let no_project = Dirs { project: None, company: held.firma.clone() };
    let v = layers::view(&no_project, Layer::Project).unwrap();
    assert!(!v.editable && !v.project_open && v.why_not == "Kein Projekt geöffnet.");
    assert!(layers::view(&no_project, Layer::Profile).is_err(), "the profile is not edited");
    assert!(layers::set_profile(&dirs(&w), Layer::Project, "gibt-es-nicht").unwrap_err().contains("kennt dieses Programm nicht"));
}

#[test]
fn a_profile_that_a_file_names_and_the_program_does_not_know_stops_the_pipeline_with_a_message() {
    let _settings = SettingsHere::enter();
    let (mut w, _p) = open("layers-unknown-profile");
    let mut pipeline = Pipeline::new("Projekt", vec![]);
    pipeline.profile = "aus-der-zukunft".into();
    put(&w, &pipeline);
    let r = exec(&mut w, "check.pipeline");
    assert!(!r.ok && r.message.contains("«aus-der-zukunft»"), "{}", r.message);
}

#[test]
fn the_layered_pipeline_runs_by_hand_and_the_report_names_the_topmost_layer() {
    let _settings = SettingsHere::enter();
    let (mut w, held) = open("layers-run");
    let _firm = CompanyDirHere::enter(&held.firma);
    let _who = manager();
    let mut company = Pipeline::new("Firma", vec![step("pipes", Target::Group(Group::Pipes))]);
    company.triggers = vec![Trigger::Manual];
    std::fs::write(dirs(&w).file(Layer::Company).unwrap(), serde_json::to_string(&company).unwrap()).unwrap();
    let project = edit(&w, Layer::Project, |s| s.push(step("lose", Target::Rule(RuleId::DevLoose))));
    layers::save(&dirs(&w), Layer::Project, project).unwrap();
    let r = exec(&mut w, "check.pipeline");
    assert!(r.ok, "{}", r.message);
    let report = w.doc.check_runs().last().unwrap().clone();
    assert_eq!(report.layer, Layer::Project);
    assert_eq!(report.steps.iter().map(|s| s.status).collect::<Vec<_>>(), vec![StepStatus::Ran, StepStatus::Ran]);
    assert_eq!(report.steps.len(), 2, "the company's step and the project's");
}

#[test]
fn a_trial_run_gives_the_findings_of_each_step_and_keeps_nothing() {
    let _settings = SettingsHere::enter();
    let (mut w, held) = open("layers-trial");
    let _firm = CompanyDirHere::enter(&held.firma);
    let mut loose = step("lose", Target::Rule(RuleId::DevLoose));
    loose.severity = Some(Severity::Error);
    let mut off = step("rohre", Target::Group(Group::Pipes));
    off.enabled = false;
    let project = edit(&w, Layer::Project, |s| s.extend([step("verbindungen", Target::Group(Group::Connections)), loose, off]));
    layers::save(&dirs(&w), Layer::Project, project).unwrap();
    let dirty = w.info().dirty;
    let files = std::fs::read_dir(w.doc.pipeline_dir().unwrap()).unwrap().count();

    let report = w.doc.pipeline_trial(Layer::Project).unwrap();
    assert_eq!(report.layer, Layer::Project);
    assert_eq!(report.steps.len(), 3);
    let by = |name: &str| report.steps.iter().find(|s| s.name == name).unwrap();
    assert_eq!(by("connections").status, StepStatus::Ran);
    assert!(by("connections").counts.total() > 0, "the sample has findings of the connection rules");
    assert_eq!((by("Teilsymbol lose").counts.error, by("Teilsymbol lose").found.len()), (4, 4), "the severity of the step applies");
    assert_eq!((by("pipes").status, by("pipes").found.len()), (StepStatus::Off, 0));
    assert!(report.red, "four errors make the gate red");

    assert!(w.doc.check_runs().is_empty(), "a trial writes no history");
    assert_eq!(w.info().dirty, dirty, "a trial is no change of the project");
    assert_eq!(std::fs::read_dir(w.doc.pipeline_dir().unwrap()).unwrap().count(), files);
    assert!(w.doc.check_state().is_none());
    // the same pipeline run for real gives the same findings
    let kept = exec(&mut w, "check.pipeline");
    assert!(kept.ok, "{}", kept.message);
    let real = w.doc.check_runs().last().unwrap();
    assert_eq!(real.counts, report.counts);
}

#[test]
fn a_trial_without_an_open_project_says_so() {
    let _settings = SettingsHere::enter();
    let mut w = Workspace::default();
    let e = w.doc.pipeline_trial(Layer::Company).unwrap_err();
    assert_eq!(e, "Kein Schema geöffnet.");
}

#[test]
fn the_shipped_profile_runs_on_the_sample_project() {
    let _settings = SettingsHere::enter();
    let (w, held) = open("layers-profile-run");
    let _firm = CompanyDirHere::enter(&held.firma);
    let mut w = w;
    layers::set_profile(&dirs(&w), Layer::Project, "iec-basis").unwrap();
    let report = w.doc.pipeline_trial(Layer::Project).unwrap();
    assert_eq!(report.steps.len(), 6);
    assert!(report.steps.iter().all(|s| s.status == StepStatus::Ran), "{:?}", report.steps.iter().map(|s| (&s.name, s.status, &s.note)).collect::<Vec<_>>());
}

#[test]
fn every_step_kind_has_the_parameters_of_a_step_and_its_choices_read_back() {
    let kinds = step_kinds::all();
    assert_eq!(kinds.len(), Group::ALL.len() + kxmodel::norm::RULES.len(), "a kind for every group and every rule");
    for k in &kinds {
        let fields: Vec<Field> = k.params.iter().map(|p| p.field).collect();
        assert_eq!(fields, vec![Field::Enabled, Field::Name, Field::Severity, Field::Sheets], "{:?}", k.run);
        for p in &k.params {
            if let ParamKind::Choice { options } = &p.kind {
                for o in options.iter().filter(|o| !o.value.is_empty()) {
                    serde_json::from_value::<Severity>(json!(o.value)).unwrap_or_else(|_| panic!("{} is no severity", o.value));
                }
                assert_eq!(options.first().map(|o| o.value.as_str()), Some(""), "the first choice leaves the field unset");
            }
        }
        if let Target::Rule(r) = k.run {
            assert!(!k.clause.is_empty() && k.severity == Some(r.severity()), "{r:?}");
        }
    }
    let loose = kinds.iter().find(|k| k.run == Target::Rule(RuleId::DevLoose)).unwrap();
    let ParamKind::Choice { options } = &loose.params[2].kind else { panic!("severity is a choice") };
    assert_eq!(options[0].label, "Wie die Regel (warnung)");
}

#[test]
fn the_pipeline_file_of_a_project_without_layers_still_runs_as_before() {
    let _settings = SettingsHere::enter();
    let (mut w, _p) = open("layers-plain");
    put(&w, &Pipeline::new("Einfach", vec![Step::new(Target::Rule(RuleId::DevLoose)), Step::new(Target::Rule(RuleId::DevLoose))]));
    assert!(exec(&mut w, "check.pipeline").ok);
    assert_eq!(w.doc.check_runs().last().unwrap().steps.len(), 2, "two steps that run the same rule stay two steps");
    let v = w.doc.pipeline_view(Layer::Project).unwrap();
    assert_eq!(ids(&v), vec!["rule:dev_loose", "rule:dev_loose#2"]);
    assert!(dirs(&w).file(Layer::Project).unwrap().ends_with(FILE));
    assert_eq!(v.gate, Gate::default());
}

#[test]
fn release_profiles_follow_the_company_and_preserve_custom_triggers() {
    let _settings = SettingsHere::enter();
    let (mut w, held) = open("release-profiles");
    let _firm = CompanyDirHere::enter(&held.firma);
    let _who = manager();
    for id in ["release", "bern", "uzh"] {
        let view = layers::set_profile(&dirs(&w), Layer::Company, id).unwrap();
        assert!(view.triggers.contains(&Trigger::Release));
        let (_, p) = w.doc.pipeline().unwrap().unwrap();
        assert_eq!(p.profile, id);
        assert_eq!(p.steps.len(), 8);
        let report = w.doc.pipeline_trial(Layer::Project).unwrap();
        assert!(report.steps.iter().all(|step| step.status == StepStatus::Ran));
    }
    let mut custom = edit(&w, Layer::Company, |_| {});
    custom.triggers = vec![Trigger::Save];
    layers::save(&dirs(&w), Layer::Company, custom).unwrap();
    assert_eq!(layers::set_profile(&dirs(&w), Layer::Company, "bern").unwrap().triggers, [Trigger::Save]);
}

#[test]
fn company_script_findings_and_execution_errors_are_gated() {
    let _settings = SettingsHere::enter();
    let (mut w, held) = open("pipeline-scripts");
    let _firm = CompanyDirHere::enter(&held.firma);
    let folder = held.firma.join("Automationen");
    std::fs::create_dir_all(&folder).unwrap();
    let script = folder.join("Blatt.ts");
    let mut step = Step::new(Target::Rule(RuleId::CompanyScript));
    step.name = "Blatt".into();
    let mut p = Pipeline::new("Firma", vec![step]);
    let trial = |w: &mut Workspace, p: &Pipeline| w.doc.run_pipeline(p, Layer::Company, Trigger::Manual);
    std::fs::write(&script, "return [{page:kx.list_pages()[0].page,text:'Titel fehlt'}];").unwrap();
    let r = trial(&mut w, &p);
    assert!(r.red);
    assert_eq!(r.steps[0].found[0].text, "Titel fehlt");
    p.steps[0].severity = Some(Severity::Info);
    assert!(!trial(&mut w, &p).red);
    for invalid in ["return null;", "return kx.add_page({});", "return [{page:-9999,text:'Fehler'}];"] {
        std::fs::write(&script, invalid).unwrap();
        let r = trial(&mut w, &p);
        assert!(r.red);
        assert_eq!(r.steps[0].status, StepStatus::NotRun);
    }
    p.steps[0].name = "../Blatt".into();
    assert!(trial(&mut w, &p).red);
    p.steps[0].enabled = false;
    assert!(!trial(&mut w, &p).red);
}
