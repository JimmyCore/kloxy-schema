//! A pipeline put together from layers: a shipped profile, the company file and the project file. Each file may add
//! steps, change those of the layers below (same id), take some out and set the sequence. The result remembers where
//! every step comes from, and a layer can be written back as what differs from the layers below, so a project file
//! never repeats the company's steps.

use crate::pipeline::{Gate, Layer, Pipeline, Step, Trigger};

/// A step of the put together pipeline with the layer it comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedStep {
    pub id: String,
    /// the step as it runs; its `id` is set
    pub step: Step,
    /// the layer that added the step
    pub origin: Layer,
    /// the layers above `origin` that changed its parameters, the lowest first
    pub overridden: Vec<Layer>,
}

/// The pipeline the layers give.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub profile: String,
    /// name, triggers and gate are those of the topmost file
    pub name: String,
    pub triggers: Vec<Trigger>,
    pub gate: Gate,
    /// the topmost layer that has a file; `None` = there is no file at all
    pub top: Option<Layer>,
    pub steps: Vec<ResolvedStep>,
}

impl Resolved {
    /// The pipeline the runner runs: the steps without the layers.
    pub fn pipeline(&self) -> Pipeline {
        let mut p = Pipeline::new(&self.name, self.steps.iter().map(|s| s.step.clone()).collect());
        p.profile.clone_from(&self.profile);
        p.triggers = self.triggers.clone();
        p.gate = self.gate;
        p
    }

    /// The ids of the steps in their order.
    pub fn ids(&self) -> Vec<&str> {
        self.steps.iter().map(|s| s.id.as_str()).collect()
    }
}

/// The profile a file builds on: the project's own choice, else the company's; empty = none.
pub fn profile_id<'a>(company: Option<&'a Pipeline>, project: Option<&'a Pipeline>) -> &'a str {
    [project, company].into_iter().flatten().map(|p| p.profile.trim()).find(|p| !p.is_empty()).unwrap_or("")
}

/// Puts the file of `layer` on the steps of the layers below.
fn apply(below: Vec<ResolvedStep>, file: &Pipeline, layer: Layer) -> Vec<ResolvedStep> {
    let mut list: Vec<ResolvedStep> = below.into_iter().filter(|s| !file.removed.iter().any(|r| r.trim() == s.id)).collect();
    for (id, step) in file.step_ids().into_iter().zip(&file.steps) {
        let mut step = step.clone();
        step.id = id.clone();
        match list.iter_mut().find(|s| s.id == id) {
            Some(own) => {
                if own.step != step {
                    own.step = step;
                    own.overridden.push(layer);
                }
            }
            None => list.push(ResolvedStep { id, step, origin: layer, overridden: Vec::new() }),
        }
    }
    if !file.order.is_empty() {
        let rank = |id: &str| file.order.iter().position(|o| o.trim() == id).unwrap_or(usize::MAX);
        list.sort_by_key(|s| rank(&s.id));
    }
    list
}

/// Puts the layers together; a missing layer adds nothing.
pub fn resolve(profile: Option<&Pipeline>, company: Option<&Pipeline>, project: Option<&Pipeline>) -> Resolved {
    let mut steps = Vec::new();
    let layers = [(Layer::Profile, profile), (Layer::Company, company), (Layer::Project, project)];
    for (layer, file) in layers {
        if let Some(file) = file {
            steps = apply(steps, file, layer);
        }
    }
    match layers.iter().rev().find_map(|(layer, file)| file.map(|f| (*layer, f))) {
        Some((top, file)) => Resolved { profile: profile_id(company, project).into(), name: file.name.clone(), triggers: file.triggers.clone(), gate: file.gate, top: Some(top), steps },
        None => Resolved { profile: String::new(), name: String::new(), triggers: vec![Trigger::Manual], gate: Gate::default(), top: None, steps },
    }
}

/// What a person wants a layer's pipeline to be: the whole list of steps as the layer shows it, with ids.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub name: String,
    pub triggers: Vec<Trigger>,
    pub gate: Gate,
    pub steps: Vec<Step>,
}

/// The file of `layer` that gives `want` when it is put on `below` (the steps of the layers below it): the steps `below`
/// has and `want` lacks go to `removed`, new steps and changed ones stay in `steps`, and `order` is set only when the
/// sequence needs it. `profile` is written as it is.
pub fn layer_file(layer: Layer, below: &[ResolvedStep], want: &Want, profile: &str) -> Pipeline {
    let mut ids = Pipeline::new("", want.steps.clone());
    let want_ids = ids.step_ids();
    ids.steps.iter_mut().zip(&want_ids).for_each(|(s, id)| s.id = id.clone());
    let mut file = Pipeline::new(&want.name, Vec::new());
    file.triggers = want.triggers.clone();
    file.gate = want.gate;
    file.profile = profile.trim().to_string();
    file.removed = below.iter().filter(|b| !want_ids.contains(&b.id)).map(|b| b.id.clone()).collect();
    for step in ids.steps {
        let same = below.iter().find(|b| b.id == step.id).is_some_and(|b| b.step == step);
        if !same {
            file.steps.push(step);
        }
    }
    let got: Vec<String> = apply(below.to_vec(), &file, layer).into_iter().map(|s| s.id).collect();
    if got != want_ids {
        file.order = want_ids;
    }
    file
}

#[cfg(test)]
#[path = "pipeline_layers_tests.rs"]
mod tests;
