//! Tauri-Befehle für Einstellungen, Kontextmenü, Typical, Aggregat umbenennen und den Ordnerbaum der Blätter.
//! Dünne Hülle um `kxcore::{settings, context, plantcmd}`. Geändert wird über die Kernbefehle (`exec_arg`: `app.settings`,
//! `pr.typical`, `pr.rename`, `proj.folders`, `pr.assign` …); hier steht nur, was die Fenster lesen. Die Einstellungen
//! selbst ändert `settings_set` (ein Teilobjekt in der Form von `Settings`); API-Schlüssel gehören nie dorthin.

use crate::kern::CoreHandle;
use kxcore::context::ContextMenu;
use kxcore::plantcmd::{FolderTree, RenameInfo, RenamePreview, TypicalList};
use kxcore::settings::{self, Resolved, Settings};
use tauri::State;

/// Der aktuelle Stand der Einstellungen.
#[tauri::command(async)]
pub fn settings_get() -> Settings {
    settings::current()
}

/// Ordner, die wirklich gelten (leere Einträge = Vorgabe), und der Ort der Einstellungsdatei.
#[tauri::command(async)]
pub fn settings_resolved() -> Resolved {
    settings::resolved()
}

/// Einstellungen ändern: `patch` ist ein Teilobjekt (`{"sheet": {"grid": 5}}`). Liefert den neuen Stand; ein Fehler beim
/// Schreiben der Datei wird gemeldet (die Änderung gilt dann bis zum Ende der Sitzung). Die Fang-Spur wirkt im Kern sofort.
#[tauri::command]
pub async fn settings_set(core: State<'_, CoreHandle>, patch: serde_json::Value) -> Result<Settings, String> {
    let s = settings::update(&patch)?;
    let track = s.sheet.track;
    core.call(move |c| c.set_track(track)).await?;
    Ok(s)
}

/// „Anschlusspunkte immer anzeigen“: alle Anschlusspunkte des Blatts (frei/belegt) für das Overlay; leer, solange die
/// Einstellung `sheet.pins_always` aus ist. Die Oberfläche fragt bei Blattwechsel, Änderung (`gen`) und Einstellungswechsel.
#[tauri::command]
pub async fn pin_overlay(core: State<'_, CoreHandle>, page: i64) -> Result<Vec<settings::PinDot>, String> {
    core.call(move |c| c.pin_overlay(page)).await
}

/// Was unter dem Zeiger liegt (wählt es) und die Einträge des Kontextmenüs dazu.
#[tauri::command]
pub async fn context_items(core: State<'_, CoreHandle>, page: i64, x: f64, y: f64, tol: f64) -> Result<ContextMenu, String> {
    core.call(move |c| c.context_items(page, [x, y], tol)).await
}

/// Fenster „Typical einfügen“: die Typicals, Anlagen und das gezeigte Blatt.
#[tauri::command]
pub async fn typical_list(core: State<'_, CoreHandle>) -> Result<TypicalList, String> {
    core.call(|c| c.typical_list()).await
}

/// Fenster „Aggregat umbenennen“: die Aggregate des Projekts.
#[tauri::command]
pub async fn rename_info(core: State<'_, CoreHandle>) -> Result<RenameInfo, String> {
    core.call(|c| c.rename_info()).await
}

/// Was die Umbenennung ändern würde (ändert nichts).
#[tauri::command]
pub async fn rename_preview(core: State<'_, CoreHandle>, id: u32, num: Option<String>, name: Option<String>) -> Result<RenamePreview, String> {
    core.call(move |c| c.rename_preview(id, num, name)).await
}

/// Ordnerbaum der Blätter (abgeglichen mit den Blättern des Schemas).
#[tauri::command]
pub async fn folders_tree(core: State<'_, CoreHandle>) -> Result<FolderTree, String> {
    core.call(|c| c.doc.folders_tree()).await
}
