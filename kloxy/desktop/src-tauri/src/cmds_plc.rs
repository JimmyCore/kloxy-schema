//! Tauri commands for the PLC hardware (tabs "Steuerung", "SPS-Katalog", "SPS-Datenpunkte", "SPS-Prüfung"). Read only:
//! changes go through `exec_arg` with `plc.*` (one undo step per command).

use crate::kern::CoreHandle;
use kxcore::plc;
use kxplant::plc::view::{ModuleSummary, PlcOverview};
use tauri::State;

/// Stations with slots, modules, channels and assignment, plus findings and the data points of the plant model.
#[tauri::command]
pub async fn plc_overview(core: State<'_, CoreHandle>) -> Result<PlcOverview, String> {
    core.call(|c| {
        // load the principle pages: the overview reports PLC symbols placed there (they are no devices)
        plc::load_principle(c);
        plc::overview(c)
    })
    .await
}

/// Search in the module catalog (shipped manufacturer data and `<company>/SPS`).
#[tauri::command]
pub async fn plc_catalog(query: String, family: Option<String>, kind: Option<String>, class: Option<String>, signal: Option<String>, with_old: Option<bool>) -> Result<Vec<ModuleSummary>, String> {
    Ok(plc::catalog_search(&query, family.as_deref(), kind.as_deref(), class.as_deref(), signal.as_deref(), with_old.unwrap_or(false)))
}

/// The company's page templates as a tree (folders, templates).
#[tauri::command]
pub async fn templates_tree() -> Result<Vec<kxcore::templates::TemplateNode>, String> {
    Ok(kxcore::templates::tree())
}

/// A model with all data (terminals, channels, settings, source).
#[tauri::command]
pub async fn plc_module(typ: String) -> Result<Option<kxplc::ModuleType>, String> {
    Ok(plc::module_detail(&typ))
}
