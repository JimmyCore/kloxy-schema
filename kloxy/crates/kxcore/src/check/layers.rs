//! The layers of a check pipeline on disk and the editor's view of them: the shipped profile, the file in the company
//! folder and the file beside the project, put together by `kxmodel::pipeline_layers`. A layer is written as what differs
//! from the layers below it, so a project that adds a step never touches the company file.

use crate::check::pipeline::{read, FILE};
use crate::check::profiles::{self, ProfileInfo};
use kxmodel::pipeline::{Gate, Layer, Pipeline, Step, Trigger};
use kxmodel::pipeline_layers::{layer_file, profile_id, resolve, Resolved, Want};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Where the files of the layers lie.
#[derive(Clone, Debug)]
pub struct Dirs {
    /// the folder of the project's own file; `None` = no project is open
    pub project: Option<PathBuf>,
    pub company: PathBuf,
}

impl Dirs {
    /// The file of a layer; `None` for the shipped profile and for a project that is not open.
    pub fn file(&self, layer: Layer) -> Option<PathBuf> {
        match layer {
            Layer::Project => self.project.as_ref().map(|d| d.join(FILE)),
            Layer::Company => Some(self.company.join(FILE)),
            Layer::Profile => None,
        }
    }
}

/// The files of the company and the project, as far as they exist.
#[derive(Clone, Debug, Default)]
pub struct Loaded {
    pub company: Option<Pipeline>,
    pub project: Option<Pipeline>,
}

fn read_layer(path: Option<PathBuf>) -> Result<Option<Pipeline>, String> {
    match path.filter(|p| p.is_file()) {
        Some(p) => read(&p).map(Some),
        None => Ok(None),
    }
}

/// Reads the files of the company and the project; a file that cannot be read is an error that names it.
pub fn load(dirs: &Dirs) -> Result<Loaded, String> {
    Ok(Loaded { company: read_layer(dirs.file(Layer::Company))?, project: read_layer(dirs.file(Layer::Project))? })
}

/// The shipped profile the files name; none when they name none, an error for one the program does not know.
fn profile_of(id: &str) -> Result<Option<Pipeline>, String> {
    if id.is_empty() {
        return Ok(None);
    }
    profiles::get(id).map(Some).ok_or_else(|| format!("Das Profil «{id}» kennt dieses Programm nicht."))
}

/// The pipeline the layers up to `scope` give. `Layer::Project` puts all layers together, `Company` the profile and the
/// company file, `Profile` the profile alone.
pub fn resolve_to(loaded: &Loaded, scope: Layer) -> Result<Resolved, String> {
    let company = (scope != Layer::Profile).then_some(loaded.company.as_ref()).flatten();
    let project = (scope == Layer::Project).then_some(loaded.project.as_ref()).flatten();
    let profile = profile_of(profile_id(company, project))?;
    Ok(resolve(profile.as_ref(), company, project))
}

/// The pipeline of a project as it runs: all layers put together. `None` when neither the company nor the project has a file.
pub fn resolve_all(loaded: &Loaded) -> Result<Option<Resolved>, String> {
    if loaded.company.is_none() && loaded.project.is_none() {
        return Ok(None);
    }
    resolve_to(loaded, Layer::Project).map(Some)
}

// ---------------------------------------------------------------- what the editor shows and sends

/// A step of the pipeline of a layer, with where it comes from.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StepView {
    pub id: String,
    pub step: Step,
    /// the layer that added it
    pub origin: Layer,
    /// the layers that changed its parameters
    pub overridden: Vec<Layer>,
}

/// The pipeline of one layer as the editor shows it: the steps of that layer and of the layers below.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PipelineView {
    pub scope: Layer,
    /// the file of the layer exists
    pub exists: bool,
    pub name: String,
    pub triggers: Vec<Trigger>,
    pub gate: Gate,
    /// the profile this layer's file names; empty = it follows the layer below
    pub profile: String,
    /// the profile that applies
    pub profile_in_use: String,
    pub profiles: Vec<ProfileInfo>,
    pub steps: Vec<StepView>,
    pub editable: bool,
    /// why it cannot be changed, for the person; empty when it can
    pub why_not: String,
    /// a project is open
    pub project_open: bool,
}

/// What the editor sends back to write a layer: the whole list of steps as the person sees it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PipelineEdit {
    pub name: String,
    pub triggers: Vec<Trigger>,
    pub gate: Gate,
    pub steps: Vec<Step>,
}

const DEFAULT_NAME: &str = "Prüfablauf";

/// Whether the layer may be written now, and if not why.
fn may_edit(dirs: &Dirs, scope: Layer) -> Result<(), String> {
    match scope {
        Layer::Profile => Err("Das Profil gehört zum Programm und lässt sich nicht ändern.".into()),
        Layer::Company if !crate::users::may(crate::users::Role::Standard) => Err("Den Prüfablauf der Firma ändert nur, wer den Firmenstandard pflegt.".into()),
        Layer::Project if dirs.project.is_none() => Err("Kein Projekt geöffnet.".into()),
        _ => Ok(()),
    }
}

/// The pipeline of a layer for the editor.
pub fn view(dirs: &Dirs, scope: Layer) -> Result<PipelineView, String> {
    if scope == Layer::Profile {
        return Err(may_edit(dirs, scope).unwrap_err());
    }
    let loaded = load(dirs)?;
    let own = if scope == Layer::Company { loaded.company.as_ref() } else { loaded.project.as_ref() };
    let r = resolve_to(&loaded, scope)?;
    let (editable, why_not) = match may_edit(dirs, scope) {
        Ok(()) => (true, String::new()),
        Err(why) => (false, why),
    };
    let project = (scope == Layer::Project).then_some(loaded.project.as_ref()).flatten();
    let steps = r.steps.iter().map(|s| StepView { id: s.id.clone(), step: s.step.clone(), origin: s.origin, overridden: s.overridden.clone() }).collect();
    Ok(PipelineView {
        scope,
        exists: own.is_some(),
        name: if r.name.trim().is_empty() { DEFAULT_NAME.to_string() } else { r.name.clone() },
        triggers: r.triggers.clone(),
        gate: r.gate,
        profile: own.map(|p| p.profile.clone()).unwrap_or_default(),
        profile_in_use: profile_id(loaded.company.as_ref(), project).to_string(),
        profiles: profiles::list(),
        steps,
        editable,
        why_not,
        project_open: dirs.project.is_some(),
    })
}

fn write(path: &Path, pipeline: &Pipeline) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(pipeline).map_err(|e| e.to_string())?;
    text.push('\n');
    kxkxp::io::write_if_changed(path, &text).map(|_| ()).map_err(|e| format!("{}: {e}", path.display()))
}

/// Starts the pipeline file of a company folder: it follows the shipped profile `profile` and adds no step of its own.
pub(crate) fn start_company(company: &Path, profile: &str) -> Result<(), String> {
    profile_of(profile)?;
    let mut file = Pipeline::new(DEFAULT_NAME, Vec::new());
    file.profile = profile.to_string();
    write(&company.join(FILE), &file)
}

/// Writes the layer so that it gives `edit` over the layers below, and shows the result.
pub fn save(dirs: &Dirs, scope: Layer, edit: PipelineEdit) -> Result<PipelineView, String> {
    may_edit(dirs, scope)?;
    let loaded = load(dirs)?;
    let own = if scope == Layer::Company { loaded.company.as_ref() } else { loaded.project.as_ref() };
    let profile = own.map(|p| p.profile.clone()).unwrap_or_default();
    // the layers below the one that is written
    let below = match scope {
        Layer::Company => resolve(profile_of(&profile)?.as_ref(), None, None),
        _ => {
            let company = loaded.company.as_ref();
            resolve(profile_of(profile_id(company, own))?.as_ref(), company, None)
        }
    };
    let name = if edit.name.trim().is_empty() { DEFAULT_NAME.to_string() } else { edit.name.trim().to_string() };
    let want = Want { name, triggers: edit.triggers, gate: edit.gate, steps: edit.steps };
    let file = layer_file(scope, &below.steps, &want, &profile);
    write(&dirs.file(scope).expect("an editable layer has a file"), &file)?;
    view(dirs, scope)
}

/// Names the shipped profile a layer builds on (empty: it follows the layer below). The layer's own steps stay.
pub fn set_profile(dirs: &Dirs, scope: Layer, profile: &str) -> Result<PipelineView, String> {
    may_edit(dirs, scope)?;
    let profile = profile.trim();
    let preset = profile_of(profile)?;
    let loaded = load(dirs)?;
    let own = if scope == Layer::Company { loaded.company } else { loaded.project };
    let mut file = own.unwrap_or_else(|| Pipeline::new(DEFAULT_NAME, Vec::new()));
    if let Some(template) = preset {
        let previous = profiles::get(&file.profile).unwrap_or_else(|| Pipeline::new(DEFAULT_NAME, Vec::new()));
        if file.triggers == previous.triggers {
            file.triggers = template.triggers;
        }
        if file.name == DEFAULT_NAME || file.name == previous.name {
            file.name = template.name;
        }
    }
    file.profile = profile.to_string();
    write(&dirs.file(scope).expect("an editable layer has a file"), &file)?;
    view(dirs, scope)
}

/// Deletes the file of a layer: the pipeline of that layer is what the layers below give.
pub fn clear(dirs: &Dirs, scope: Layer) -> Result<PipelineView, String> {
    may_edit(dirs, scope)?;
    let path = dirs.file(scope).expect("an editable layer has a file");
    if path.is_file() {
        std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    view(dirs, scope)
}
