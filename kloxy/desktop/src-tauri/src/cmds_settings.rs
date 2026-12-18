//! Desktop commands for settings, context menus, typicals and sheet folders.

use crate::kern::CoreHandle;
use kxcore::context::ContextMenu;
use kxcore::plantcmd::{FolderTree, RenameInfo, RenamePreview, TypicalList};
use kxcore::settings::admin::{self, Created, Imported, Manifest, NewCompany, Overview, StandardDiff, StandardStatus};
use kxcore::settings::{self, Cx, EffectPreview, Existing, Level, Scope, SettingView};
use serde::Serialize;
use tauri::State;

/// What the settings window reads: the user's values shaped like the settings file, and every setting with its definition
/// and where its value comes from. Definitions travel with the snapshot and stay out of the settings file.
#[derive(Serialize)]
pub struct SettingsView {
    #[serde(flatten)]
    values: serde_json::Value,
    definitions: Vec<SettingView>,
}

fn snapshot() -> SettingsView {
    SettingsView { values: settings::user_values(), definitions: settings::view(&Cx::program(), None, "") }
}

#[tauri::command(async)]
pub fn settings_get() -> SettingsView {
    snapshot()
}

/// Apply a partial update and synchronise snap tracking with the core.
#[tauri::command]
pub async fn settings_set(core: State<'_, CoreHandle>, patch: serde_json::Value) -> Result<SettingsView, String> {
    let company_changed = patch.get("paths").is_some_and(|paths| paths.get("company_dir").is_some());
    let s = settings::apply_patch(&patch)?;
    let track = s.sheet.track;
    core.call_r(move |c| {
        c.set_track(track);
        if company_changed {
            c.doc.terminal_numbering()?;
        }
        Ok(())
    })
    .await?;
    Ok(snapshot())
}

/// The settings with their values in the layers of the open project. `simple` shows only the basic ones; a search finds
/// every setting.
#[tauri::command]
pub async fn setting_list(core: State<'_, CoreHandle>, simple: bool, query: String) -> Result<Vec<SettingView>, String> {
    core.call(move |c| c.setting_view(simple.then_some(Level::Basis), &query)).await
}

/// Sets a setting in one layer, or takes the value away (`value` empty).
#[tauri::command]
pub async fn setting_set(core: State<'_, CoreHandle>, key: String, scope: Scope, value: Option<serde_json::Value>, note: String) -> Result<kxcore::CommandOut, String> {
    core.call(move |c| c.setting_set(&key, scope, value, &note)).await
}

/// What a value of a project setting would touch in the sheets that exist; nothing is changed. Empty for a setting that
/// touches none.
#[tauri::command]
pub async fn setting_effect(core: State<'_, CoreHandle>, key: String, value: Option<serde_json::Value>) -> Result<Option<EffectPreview>, String> {
    core.call_r(move |c| c.setting_effect(&key, value)).await
}

/// Sets a project setting that touches the sheets that exist: they follow it in one undo step, or stay as they are.
#[tauri::command]
pub async fn setting_apply(core: State<'_, CoreHandle>, key: String, value: Option<serde_json::Value>, existing: Existing) -> Result<kxcore::CommandOut, String> {
    core.call(move |c| c.setting_apply(&key, value, existing)).await
}

/// Fixes a value for the company's projects or frees it again.
#[tauri::command]
pub async fn setting_lock(core: State<'_, CoreHandle>, key: String, on: bool) -> Result<kxcore::CommandOut, String> {
    core.call(move |c| c.setting_lock(&key, on)).await
}

/// The version of the company standard, its log and who may change it.
#[tauri::command]
pub async fn standard_overview(core: State<'_, CoreHandle>) -> Result<Overview, String> {
    core.call_r(|_| admin::overview()).await
}

/// Which version of the company standard the open project follows and what the company folder has.
#[tauri::command]
pub async fn standard_status(core: State<'_, CoreHandle>) -> Result<StandardStatus, String> {
    core.call(|c| c.standard_status()).await
}

/// What differs between the version the open project follows and the company folder; nothing is changed.
#[tauri::command]
pub async fn standard_diff(core: State<'_, CoreHandle>) -> Result<StandardDiff, String> {
    core.call_r(|c| c.standard_diff()).await
}

/// The project takes over the version the company folder has now: one undo step.
#[tauri::command]
pub async fn standard_update(core: State<'_, CoreHandle>, existing: Existing) -> Result<kxcore::CommandOut, String> {
    core.call(move |c| c.standard_update(existing)).await
}

/// The project keeps the version it follows and is not offered the newer one again.
#[tauri::command]
pub async fn standard_decline(core: State<'_, CoreHandle>) -> Result<kxcore::CommandOut, String> {
    core.call(|c| c.standard_decline()).await
}

/// Writes the company standard to a file.
#[tauri::command]
pub async fn standard_export(core: State<'_, CoreHandle>, path: String) -> Result<Manifest, String> {
    core.call_r(move |_| admin::export_to(std::path::Path::new(&path))).await
}

/// Takes a standard file into the company folder as a new version.
#[tauri::command]
pub async fn standard_import(core: State<'_, CoreHandle>, path: String) -> Result<Imported, String> {
    core.call_r(move |_| admin::import_from(std::path::Path::new(&path))).await
}

/// Makes a new company folder from the answers of the setup assistant.
#[tauri::command]
pub async fn company_setup(core: State<'_, CoreHandle>, spec: NewCompany) -> Result<Created, String> {
    core.call_r(move |_| admin::set_up_company(&spec)).await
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
    fn desktop_snapshot_reads_the_registry() {
        let _profile = settings::SettingsHere::enter();
        settings::apply_patch(&json!({ "sheet": { "grid_style": "linien" } })).unwrap();
        let view = serde_json::to_value(settings_get()).unwrap();
        assert_eq!(view["sheet"]["grid_style"], "linien");
        let find = |key: &str| view["definitions"].as_array().unwrap().iter().find(|d| d["key"] == key).cloned().unwrap_or_else(|| panic!("{key}"));
        let grid = find("sheet.grid");
        assert_eq!((grid["kind"]["automatic"]["value"].as_f64(), grid["unit"].as_str(), grid["level"].as_str()), (Some(0.0), Some("pt"), Some("basis")));
        assert!(find("sheet.grid_style")["kind"]["options"].as_array().unwrap().iter().any(|o| o["value"] == "linien"));
        assert_eq!(find("sheet.grid_style")["origin"], "user");
        assert!(view["definitions"].as_array().unwrap().iter().all(|d| d["key"] != "symbols.favs"), "state kept for the program is not shown");
    }

    /// The definitions as the window gets them, without the values of this machine: what the window tests in TypeScript read.
    fn registry_fixture() -> String {
        let mut lines = Vec::new();
        for mut def in serde_json::to_value(settings::view(&Cx::program(), None, "")).unwrap().as_array().cloned().unwrap() {
            for field in ["default", "value", "company", "followed", "project", "effective"] {
                def[field] = serde_json::Value::Null;
            }
            def["missing"] = false.into();
            lines.push(format!("  {def}"));
        }
        format!("[\n{}\n]\n", lines.join(",\n"))
    }

    #[test]
    fn the_window_tests_read_the_registry_as_it_is() {
        let _profile = settings::SettingsHere::enter();
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/registry.json");
        let now = registry_fixture();
        if std::env::var_os("KLOXY_BLESS").is_some() {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, &now).unwrap();
        }
        let saved = std::fs::read_to_string(&file).unwrap_or_default().replace("\r\n", "\n");
        assert!(saved == now, "{} is out of date: run `KLOXY_BLESS=1 cargo test -p kxdesk the_window_tests_read` and commit it", file.display());
    }
}

#[tauri::command]
pub fn setting_profiles() -> Result<Vec<settings::profiles::Profile>, String> {
    settings::profiles::shipped()
}
#[tauri::command]
pub async fn profile_preview(core: State<'_, CoreHandle>, id: String) -> Result<settings::profiles::Preview, String> {
    core.call_r(move |w| w.profile_preview(&id)).await
}
#[tauri::command]
pub async fn profile_apply(core: State<'_, CoreHandle>, preview: settings::profiles::Preview, clear: bool, confirm_lock: bool) -> Result<kxcore::CommandOut, String> {
    core.call(move |w| w.profile_apply(preview, clear, confirm_lock)).await
}

#[tauri::command]
pub async fn company_profile_set(core: State<'_, CoreHandle>, preview: settings::profiles::Preview) -> Result<kxcore::CommandOut, String> {
    core.call(move |w| w.company_profile_set(preview)).await
}
