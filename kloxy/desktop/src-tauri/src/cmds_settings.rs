//! Desktop commands for settings, context menus, typicals and sheet folders.

use crate::kern::CoreHandle;
use kxcore::context::ContextMenu;
use kxcore::plantcmd::{FolderTree, RenameInfo, RenamePreview, TypicalList};
use kxcore::settings::{self, Resolved, Settings};
use serde::Serialize;
use tauri::State;

/// Registry metadata travels with the UI snapshot and stays out of the settings file.
#[derive(Serialize)]
pub struct SettingsView {
    #[serde(flatten)]
    values: Settings,
    choices: &'static settings::ChoiceRegistry,
    numbers: &'static settings::NumberRegistry,
}

impl From<Settings> for SettingsView {
    fn from(values: Settings) -> Self {
        Self { values, choices: &settings::CHOICES, numbers: &settings::NUMBERS }
    }
}

#[tauri::command(async)]
pub fn settings_get() -> SettingsView {
    settings::current().into()
}

/// Effective folders and the location of the user settings file.
#[tauri::command(async)]
pub fn settings_resolved() -> Resolved {
    settings::resolved()
}

/// Apply a partial update and synchronise snap tracking with the core.
#[tauri::command]
pub async fn settings_set(core: State<'_, CoreHandle>, patch: serde_json::Value) -> Result<SettingsView, String> {
    let company_changed = patch.get("paths").is_some_and(|paths| paths.get("company_dir").is_some());
    let s = settings::update(&patch)?;
    let track = s.sheet.track;
    core.call_r(move |c| {
        c.set_track(track);
        if company_changed {
            c.doc.terminal_numbering()?;
        }
        Ok(())
    })
    .await?;
    Ok(s.into())
}

#[tauri::command]
pub async fn terminal_numbering_get(core: State<'_, CoreHandle>) -> Result<settings::TerminalNumbering, String> {
    core.call_r(|c| c.doc.terminal_numbering()).await
}

#[tauri::command]
pub async fn terminal_numbering_set(core: State<'_, CoreHandle>, project: std::path::PathBuf, value: Option<kxmodel::placing::TerminalInsert>) -> Result<kxcore::CommandOut, String> {
    core.call(move |c| c.set_terminal_numbering(&project, value)).await
}

/// Connection points for the overlay when enabled.
#[tauri::command]
pub async fn pin_overlay(core: State<'_, CoreHandle>, page: i64) -> Result<Vec<settings::PinDot>, String> {
    core.call(move |c| c.pin_overlay(page)).await
}

/// Select the object under the pointer and return its context menu.
#[tauri::command]
pub async fn context_items(core: State<'_, CoreHandle>, page: i64, x: f64, y: f64, tol: f64) -> Result<ContextMenu, String> {
    core.call(move |c| c.context_items(page, [x, y], tol)).await
}

/// Typicals for the current plant and page.
#[tauri::command]
pub async fn typical_list(core: State<'_, CoreHandle>) -> Result<TypicalList, String> {
    core.call(|c| c.typical_list()).await
}

/// Project aggregates for the rename dialog.
#[tauri::command]
pub async fn rename_info(core: State<'_, CoreHandle>) -> Result<RenameInfo, String> {
    core.call(|c| c.rename_info()).await
}

/// Preview the effects of a rename.
#[tauri::command]
pub async fn rename_preview(core: State<'_, CoreHandle>, id: u32, num: Option<String>, name: Option<String>) -> Result<RenamePreview, String> {
    core.call(move |c| c.rename_preview(id, num, name)).await
}

/// Sheet folders reconciled with the project pages.
#[tauri::command]
pub async fn folders_tree(core: State<'_, CoreHandle>) -> Result<FolderTree, String> {
    core.call(|c| c.doc.folders_tree()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn desktop_snapshot_adds_registry_to_persisted_values() {
        let _profile = settings::SettingsHere::enter();
        let values = settings::update(&json!({ "sheet": { "grid_style": "linien" } })).unwrap();
        let persisted = serde_json::to_value(values).unwrap();
        let mut view = serde_json::to_value(settings_get()).unwrap();
        let choices = view.as_object_mut().unwrap().remove("choices").unwrap();
        let numbers = view.as_object_mut().unwrap().remove("numbers").unwrap();
        assert_eq!(numbers["sheet.grid"]["automatic"]["value"], 0.0);
        assert_eq!(numbers["sheet.snap_radius_px"]["unit"], "px");
        assert_eq!(view, persisted);
        assert_eq!(view["sheet"]["grid_style"], "linien");
        assert!(choices["sheet.grid_style"]["options"].as_array().unwrap().iter().any(|option| option["value"] == "linien"));
    }
}
