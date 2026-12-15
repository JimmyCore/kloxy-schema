//! Tauri commands of the check pipeline editor: the pipeline of a layer (company or project), the step kinds with their
//! parameters, writing a layer, naming its profile, clearing it and the trial run. A thin shell around `kxcore::layers`.

use crate::kern::CoreHandle;
use kxcore::layers::{PipelineEdit, PipelineView};
use kxcore::step_kinds::StepKind;
use kxmodel::pipeline::{Layer, Report};
use tauri::State;

/// The pipeline of a layer: the steps of that layer and of those below, each with where it comes from.
#[tauri::command]
pub async fn pipeline_view(core: State<'_, CoreHandle>, scope: Layer) -> Result<PipelineView, String> {
    core.call_r(move |c| c.doc.pipeline_view(scope)).await
}

/// Every kind of step with its parameters; the same on every call.
#[tauri::command(async)]
pub fn pipeline_kinds() -> Vec<StepKind> {
    kxcore::step_kinds::all()
}

/// Writes a layer so that it gives the steps sent, over the layers below.
#[tauri::command]
pub async fn pipeline_save(core: State<'_, CoreHandle>, scope: Layer, edit: PipelineEdit) -> Result<PipelineView, String> {
    core.call_r(move |c| kxcore::layers::save(&c.doc.pipeline_dirs(), scope, edit)).await
}

/// Names the shipped profile a layer builds on; empty follows the layer below.
#[tauri::command]
pub async fn pipeline_profile(core: State<'_, CoreHandle>, scope: Layer, profile: String) -> Result<PipelineView, String> {
    core.call_r(move |c| kxcore::layers::set_profile(&c.doc.pipeline_dirs(), scope, &profile)).await
}

/// Takes the file of a layer away.
#[tauri::command]
pub async fn pipeline_clear(core: State<'_, CoreHandle>, scope: Layer) -> Result<PipelineView, String> {
    core.call_r(move |c| kxcore::layers::clear(&c.doc.pipeline_dirs(), scope)).await
}

/// Runs the pipeline of a layer over the open project; the report is not kept.
#[tauri::command]
pub async fn pipeline_trial(core: State<'_, CoreHandle>, scope: Layer) -> Result<Report, String> {
    core.call_r(move |c| c.doc.pipeline_trial(scope)).await
}
