//! Tauri commands for plant, page and inspector: new plant, change plant/place, levels, page properties,
//! page kind, save template, recently opened projects, inspector of the selection, device tree and object list.
//! Thin shell around `kxcore::{structure, inspector, devtree}` and `kxplant::structure`. Changes to the schematic
//! return `StructOut` with the new page list (with revision and flags), so the UI follows.

use crate::kern::CoreHandle;
use kxcore::devtree::{DevTree, PageObjects};
use kxcore::structure::{Recent, StructOut};
use kxcore::Inspect;
use kxplant::structure::{LevelsInfo, PagePatch, PageProps, PlaceLevel, PlantLevel, PlantNew, StructureInfo};
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub async fn structure_info(core: State<'_, CoreHandle>) -> Result<StructureInfo, String> {
    core.call(|c| c.doc.structure_info()).await
}

#[tauri::command]
pub async fn plant_new(core: State<'_, CoreHandle>, plant: PlantNew) -> Result<StructOut, String> {
    core.call_r(move |c| c.plant_new(plant)).await
}

#[tauri::command]
pub async fn plant_change(core: State<'_, CoreHandle>, from: i64, to: i64, anl: Option<String>, ort: Option<String>) -> Result<StructOut, String> {
    core.call_r(move |c| c.plant_change(from, to, anl, ort)).await
}

#[tauri::command]
pub async fn levels(core: State<'_, CoreHandle>) -> Result<LevelsInfo, String> {
    core.call(|c| c.doc.levels()).await
}

#[tauri::command]
pub async fn levels_set(core: State<'_, CoreHandle>, plants: Vec<PlantLevel>, places: Vec<PlaceLevel>) -> Result<String, String> {
    core.call_r(move |c| c.doc.levels_set(&plants, &places)).await
}

#[tauri::command]
pub async fn page_props(core: State<'_, CoreHandle>, num: i64) -> Result<Option<PageProps>, String> {
    core.call(move |c| c.doc.page_props(num)).await
}

#[tauri::command]
pub async fn page_props_set(core: State<'_, CoreHandle>, num: i64, patch: PagePatch) -> Result<StructOut, String> {
    core.call_r(move |c| c.page_props_set(num, &patch)).await
}

#[tauri::command]
pub async fn sheet_kind_set(core: State<'_, CoreHandle>, num: i64, kind: String) -> Result<StructOut, String> {
    core.call_r(move |c| c.sheet_kind_set(num, &kind)).await
}

/// Saves the page as a template (`.ewd`); returns the written path.
#[tauri::command]
pub async fn page_template_save(core: State<'_, CoreHandle>, num: i64, path: String) -> Result<String, String> {
    core.call_r(move |c| c.doc.save_template(num, &PathBuf::from(path)).map(|p| p.display().to_string())).await
}

#[tauri::command(async)]
pub fn recent_list() -> Vec<Recent> {
    kxcore::structure::recent_list()
}

/// Takes an entry out of the list (without a path: clears the whole list).
#[tauri::command(async)]
pub fn recent_remove(path: Option<String>) -> Result<Vec<Recent>, String> {
    kxcore::structure::recent_remove(path.as_deref())?;
    Ok(kxcore::structure::recent_list())
}

/// Inspector of the selection with all sections (`detail`).
#[tauri::command]
pub async fn inspect_full(core: State<'_, CoreHandle>) -> Result<Inspect, String> {
    core.call(kxcore::inspector::inspect_full).await
}

#[tauri::command]
pub async fn device_tree(core: State<'_, CoreHandle>) -> Result<DevTree, String> {
    core.call(|c| c.doc.device_tree()).await
}

#[tauri::command]
pub async fn page_objects(core: State<'_, CoreHandle>, page: i64) -> Result<PageObjects, String> {
    core.call(move |c| c.doc.page_objects(page)).await
}
