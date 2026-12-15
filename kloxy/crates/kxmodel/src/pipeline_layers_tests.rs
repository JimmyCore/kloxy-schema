use super::*;
use crate::norm::{Group, RuleId, Severity};
use crate::pipeline::Target;

fn step(id: &str, run: Target) -> Step {
    let mut s = Step::new(run);
    s.id = id.to_string();
    s
}

fn file(name: &str, steps: Vec<Step>) -> Pipeline {
    Pipeline::new(name, steps)
}

fn profile() -> Pipeline {
    file("Profil", vec![step("verbindungen", Target::Group(Group::Connections)), step("rohre", Target::Group(Group::Pipes)), step("lose", Target::Rule(RuleId::DevLoose))])
}

fn ids(r: &Resolved) -> Vec<&str> {
    r.ids()
}

fn origins(r: &Resolved) -> Vec<(&str, Layer)> {
    r.steps.iter().map(|s| (s.id.as_str(), s.origin)).collect()
}

#[test]
fn a_step_without_an_id_is_named_by_what_it_runs_and_a_second_one_is_counted() {
    let p = file("p", vec![Step::new(Target::Rule(RuleId::DevLoose)), Step::new(Target::Group(Group::Pipes)), Step::new(Target::Rule(RuleId::DevLoose))]);
    assert_eq!(p.step_ids(), vec!["rule:dev_loose", "group:pipes", "rule:dev_loose#2"]);
    assert_eq!(Target::Rule(RuleId::ConnShortCircuit).key(), "rule:conn_short_circuit");
}

#[test]
fn a_step_id_that_is_named_twice_in_a_file_is_refused() {
    let p = file("p", vec![step("a", Target::Group(Group::Pipes)), step("a", Target::Group(Group::Texts))]);
    assert!(p.validate().unwrap_err().contains("«a» kommt zweimal vor"));
    assert!(file("p", vec![Step::new(Target::Group(Group::Pipes)), Step::new(Target::Group(Group::Pipes))]).validate().is_ok());
}

#[test]
fn the_layers_add_to_each_other_and_every_step_keeps_the_layer_it_came_from() {
    let company = file("Firma", vec![step("texte", Target::Group(Group::Texts))]);
    let project = file("Projekt", vec![step("geraete", Target::Group(Group::Devices))]);
    let r = resolve(Some(&profile()), Some(&company), Some(&project));
    assert_eq!(ids(&r), vec!["verbindungen", "rohre", "lose", "texte", "geraete"]);
    assert_eq!(origins(&r), vec![("verbindungen", Layer::Profile), ("rohre", Layer::Profile), ("lose", Layer::Profile), ("texte", Layer::Company), ("geraete", Layer::Project)]);
    assert_eq!((r.name.as_str(), r.top), ("Projekt", Some(Layer::Project)));
    let without_project = resolve(Some(&profile()), Some(&company), None);
    assert_eq!((without_project.name.as_str(), without_project.top, without_project.steps.len()), ("Firma", Some(Layer::Company), 4));
    assert_eq!(resolve(None, None, None).top, None);
}

#[test]
fn a_layer_changes_a_step_of_the_layer_below_by_its_id_and_keeps_its_place_and_origin() {
    let mut louder = step("lose", Target::Rule(RuleId::DevLoose));
    louder.severity = Some(Severity::Error);
    let mut off = step("rohre", Target::Group(Group::Pipes));
    off.enabled = false;
    let company = file("Firma", vec![louder.clone()]);
    let project = file("Projekt", vec![off.clone()]);
    let r = resolve(Some(&profile()), Some(&company), Some(&project));
    assert_eq!(ids(&r), vec!["verbindungen", "rohre", "lose"]);
    let by = |id: &str| r.steps.iter().find(|s| s.id == id).unwrap();
    assert_eq!((by("lose").step.severity, by("lose").origin, by("lose").overridden.clone()), (Some(Severity::Error), Layer::Profile, vec![Layer::Company]));
    assert_eq!((by("rohre").step.enabled, by("rohre").overridden.clone()), (false, vec![Layer::Project]));
    assert!(by("verbindungen").overridden.is_empty());
    let unchanged = resolve(Some(&profile()), Some(&file("Firma", vec![step("lose", Target::Rule(RuleId::DevLoose))])), None);
    assert!(unchanged.steps.iter().all(|s| s.overridden.is_empty()), "a step equal to the one below changes nothing");
}

#[test]
fn a_layer_takes_steps_of_the_layers_below_out_and_sets_the_sequence() {
    let mut company = file("Firma", vec![step("texte", Target::Group(Group::Texts))]);
    company.removed = vec!["rohre".into(), "no_such_step".into()];
    company.order = vec!["texte".into(), "lose".into()];
    let r = resolve(Some(&profile()), Some(&company), None);
    assert_eq!(ids(&r), vec!["texte", "lose", "verbindungen"], "the named steps first in the named order, the others after in theirs");
    let mut project = file("Projekt", vec![]);
    project.removed = vec!["texte".into()];
    assert_eq!(ids(&resolve(Some(&profile()), Some(&company), Some(&project))), vec!["lose", "verbindungen"]);
}

#[test]
fn the_profile_comes_from_the_project_else_the_company() {
    let mut company = file("Firma", vec![]);
    let mut project = file("Projekt", vec![]);
    assert_eq!(profile_id(Some(&company), Some(&project)), "");
    company.profile = "iec".into();
    assert_eq!(profile_id(Some(&company), Some(&project)), "iec");
    project.profile = "aks".into();
    assert_eq!(profile_id(Some(&company), Some(&project)), "aks");
    assert_eq!(profile_id(None, None), "");
}

fn want_of(r: &Resolved) -> Want {
    Want { name: r.name.clone(), triggers: r.triggers.clone(), gate: r.gate, steps: r.steps.iter().map(|s| s.step.clone()).collect() }
}

/// The layer file written for `want` gives `want` again when it is put on the layers below.
fn round_trip(layer: Layer, below: &Resolved, want: &Want) -> Pipeline {
    let written = layer_file(layer, &below.steps, want, "");
    let (profile, company, project) = match layer {
        Layer::Company => (Some(profile()), Some(written.clone()), None),
        _ => (Some(profile()), Some(file("Firma", vec![step("texte", Target::Group(Group::Texts))])), Some(written.clone())),
    };
    let again = resolve(profile.as_ref(), company.as_ref(), project.as_ref());
    assert_eq!(again.steps.iter().map(|s| &s.step).collect::<Vec<_>>(), want.steps.iter().collect::<Vec<_>>(), "steps of {written:?}");
    written
}

#[test]
fn a_layer_file_is_written_as_what_differs_from_the_layers_below() {
    let company = file("Firma", vec![step("texte", Target::Group(Group::Texts))]);
    let below = resolve(Some(&profile()), Some(&company), None);

    // nothing changed: the project file holds no step at all
    let same = round_trip(Layer::Project, &below, &want_of(&below));
    assert!(same.steps.is_empty() && same.removed.is_empty() && same.order.is_empty(), "{same:?}");

    // a step added at the end
    let mut want = want_of(&below);
    want.steps.push(step("geraete", Target::Group(Group::Devices)));
    let added = round_trip(Layer::Project, &below, &want);
    assert_eq!(added.steps.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["geraete"]);
    assert!(added.removed.is_empty() && added.order.is_empty());

    // a step removed, one switched off, one with a severity, one moved, one added in front
    let mut want = want_of(&below);
    want.steps.retain(|s| s.id != "rohre");
    want.steps.iter_mut().find(|s| s.id == "lose").unwrap().enabled = false;
    want.steps.iter_mut().find(|s| s.id == "texte").unwrap().severity = Some(Severity::Info);
    let moved = want.steps.remove(0);
    want.steps.push(moved);
    want.steps.insert(0, step("geraete", Target::Group(Group::Devices)));
    let changed = round_trip(Layer::Project, &below, &want);
    assert_eq!(changed.removed, vec!["rohre".to_string()]);
    assert_eq!(changed.steps.len(), 3, "the new step and the two changed ones, not the unchanged: {changed:?}");
    assert!(!changed.order.is_empty());
}

#[test]
fn the_company_layer_is_written_over_the_profile_alone() {
    let below = resolve(Some(&profile()), None, None);
    let mut want = want_of(&below);
    want.name = "Firma".into();
    want.triggers = vec![Trigger::Manual, Trigger::Release];
    want.gate = Gate { red_from: Some(Severity::Warning) };
    want.steps.push(step("texte", Target::Group(Group::Texts)));
    want.steps.swap(0, 1);
    let written = layer_file(Layer::Company, &below.steps, &want, "iec");
    assert_eq!((written.name.as_str(), written.profile.as_str(), written.triggers.clone(), written.gate), ("Firma", "iec", want.triggers.clone(), want.gate));
    let again = resolve(Some(&profile()), Some(&written), None);
    assert_eq!(ids(&again), vec!["rohre", "verbindungen", "lose", "texte"]);
    assert_eq!(again.steps.last().unwrap().origin, Layer::Company);
}

#[test]
fn a_new_step_with_the_id_of_a_removed_one_takes_its_place_again() {
    let below = resolve(Some(&profile()), None, None);
    let mut want = want_of(&below);
    want.steps.retain(|s| s.id != "rohre");
    let removed = layer_file(Layer::Company, &below.steps, &want, "");
    assert_eq!(removed.removed, vec!["rohre".to_string()]);
    let back = layer_file(Layer::Company, &below.steps, &want_of(&below), "");
    assert!(back.removed.is_empty() && back.steps.is_empty());
}
