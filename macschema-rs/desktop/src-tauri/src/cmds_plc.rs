//! Tauri-Befehle für die SPS-Hardware (Reiter „Steuerung“, „SPS-Katalog“, „SPS-Datenpunkte“, „SPS-Prüfung“). Nur Lesen:
//! geändert wird über `exec_arg` mit `plc.*` (ein Rückgängig-Schritt je Befehl).

use crate::kern::CoreHandle;
use mscore::plc::{self, ModuleSummary, PlcOverview};
use tauri::State;

/// Stationen mit Steckplätzen, Modulen, Kanälen und Belegung, dazu Befunde und die Datenpunkte des Anlagenmodells.
#[tauri::command]
pub async fn plc_overview(core: State<'_, CoreHandle>) -> Result<PlcOverview, String> {
    core.call(|c| {
        // Prinzipblätter laden: dort gesetzte SPS-Symbole meldet die Übersicht (sie sind keine Geräte)
        plc::load_principle(c);
        plc::overview(c)
    })
    .await
}

/// Suche im Modulkatalog (mitgelieferte Herstellerdaten und `<Firma>/SPS`).
#[tauri::command]
pub async fn plc_catalog(query: String, family: Option<String>, kind: Option<String>, class: Option<String>, signal: Option<String>, with_old: Option<bool>) -> Result<Vec<ModuleSummary>, String> {
    Ok(plc::catalog_search(&query, family.as_deref(), kind.as_deref(), class.as_deref(), signal.as_deref(), with_old.unwrap_or(false)))
}

/// Blattvorlagen der Firma als Baum (Ordner, Vorlagen).
#[tauri::command]
pub async fn templates_tree() -> Result<Vec<mscore::templates::TemplateNode>, String> {
    Ok(mscore::templates::tree())
}

/// Ein Modell mit allen Daten (Klemmen, Kanäle, Stellungen, Quelle).
#[tauri::command]
pub async fn plc_module(typ: String) -> Result<Option<msplc::ModuleType>, String> {
    Ok(plc::module_detail(&typ))
}
