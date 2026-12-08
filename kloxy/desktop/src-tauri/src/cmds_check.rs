//! Tauri-Befehle für Prüfen und Simulation: Kennbuchstaben, Firmenstandard, Kanaltexte, Rohrnetz, Schema einschalten,
//! Revisionen auf dem Blatt (Marken, Vergleich, Rückfrage), Revisions-PDF und SVG. Dünne Hülle um `kxcore::{checks,
//! standard, sim, revview}`; Änderungen am Schema laufen über die Kernbefehle (`proj.designations.apply`, …) oder liefern
//! ein `CommandOut` mit Stand und Flags, damit die Oberfläche Blätter nachführt.

use crate::kern::CoreHandle;
use kxcore::checks::{DesigOut, Findings};
use kxcore::revview::{RevCompare, RevMarks, RevOpenAsk};
use kxcore::sim::{SimClick, SimDevice, SimTimer, SimView};
use kxcore::standard::{StdEdit, StdInfo, StdRun};
use kxcore::CommandOut;
use kxsdk::standard::drawing::Standard;
use serde::Serialize;
use std::path::Path;
use tauri::ipc::Response;
use tauri::State;

// ---------------------------------------------------------------- Kennbuchstaben, Kanaltexte, Rohrnetz

#[tauri::command]
pub async fn designation_check(core: State<'_, CoreHandle>, profile: Option<String>) -> Result<DesigOut, String> {
    core.call(move |c| c.designation_check(profile.as_deref())).await
}

#[tauri::command]
pub async fn chan_check(core: State<'_, CoreHandle>) -> Result<Findings, String> {
    core.call_r(|c| c.chan_check()).await
}

#[tauri::command]
pub async fn chan_fix(core: State<'_, CoreHandle>, gen: u64, idx: Option<usize>) -> Result<CommandOut, String> {
    core.call(move |c| c.chan_fix(gen, idx)).await
}

#[tauri::command]
pub async fn pipe_check(core: State<'_, CoreHandle>) -> Result<Findings, String> {
    core.call_r(|c| c.pipe_check()).await
}

// ---------------------------------------------------------------- Firmenstandard

#[tauri::command]
pub async fn std_info(core: State<'_, CoreHandle>) -> Result<StdInfo, String> {
    core.call(|c| c.std_info()).await
}

#[tauri::command]
pub async fn std_run(core: State<'_, CoreHandle>) -> Result<StdRun, String> {
    core.call_r(|c| c.std_run()).await
}

#[tauri::command]
pub async fn std_fix(core: State<'_, CoreHandle>, gen: u64, idx: Option<usize>) -> Result<CommandOut, String> {
    core.call(move |c| c.std_fix(gen, idx)).await
}

#[tauri::command]
pub async fn std_get(core: State<'_, CoreHandle>) -> Result<StdEdit, String> {
    core.call(|c| c.std_get()).await
}

#[tauri::command]
pub async fn std_save(core: State<'_, CoreHandle>, standard: Standard, note: String) -> Result<StdEdit, String> {
    core.call_r(move |c| c.std_save(standard, &note)).await
}

#[tauri::command]
pub async fn std_learn(core: State<'_, CoreHandle>, standard: Standard) -> Result<Standard, String> {
    core.call_r(move |c| c.std_learn(standard)).await
}

// ---------------------------------------------------------------- Schema einschalten

/// Klick und danach der neue Stand der Färbung in einer Antwort.
#[derive(Serialize)]
pub struct SimOut {
    click: SimClick,
    view: SimView,
}

#[tauri::command]
pub async fn sim_set(core: State<'_, CoreHandle>, on: bool) -> Result<SimView, String> {
    core.call_r(move |c| c.sim_set(on).and_then(|_| c.sim_view())).await
}

#[tauri::command]
pub async fn sim_view(core: State<'_, CoreHandle>) -> Result<SimView, String> {
    core.call_r(|c| c.sim_view()).await
}

#[tauri::command]
pub async fn sim_reset(core: State<'_, CoreHandle>) -> Result<SimView, String> {
    core.call_r(|c| -> Result<SimView, String> {
        c.sim_reset();
        c.sim_view()
    })
    .await
}

/// Klick aufs Blatt bei eingeschaltetem Schema (Gerät bedienen oder Potential wählen).
#[tauri::command]
pub async fn sim_pointer(core: State<'_, CoreHandle>, page: i64, x: f64, y: f64, tol: f64, force: bool) -> Result<SimOut, String> {
    core.call_r(move |c| -> Result<SimOut, String> {
        let click = c.sim_pointer(page, x, y, tol, force)?;
        Ok(SimOut { click, view: c.sim_view()? })
    })
    .await
}

/// Gerät aus der Liste bedienen.
#[tauri::command]
pub async fn sim_operate(core: State<'_, CoreHandle>, sym: kxmodel::PlacementId, page: i64, force: bool) -> Result<SimOut, String> {
    core.call_r(move |c| -> Result<SimOut, String> {
        let click = c.sim_operate(sym, page, force)?;
        Ok(SimOut { click, view: c.sim_view()? })
    })
    .await
}

#[tauri::command]
pub async fn sim_devices(core: State<'_, CoreHandle>, page: i64, area: Option<[f64; 4]>) -> Result<Vec<SimDevice>, String> {
    core.call_r(move |c| c.sim_devices(page, area)).await
}

#[tauri::command]
pub async fn sim_timers(core: State<'_, CoreHandle>) -> Result<Vec<SimTimer>, String> {
    core.call_r(|c| c.sim_timers()).await
}

#[tauri::command]
pub async fn sim_timer_elapsed(core: State<'_, CoreHandle>, sym: kxmodel::PlacementId) -> Result<SimView, String> {
    core.call_r(move |c| c.sim_timer_elapsed(sym).and_then(|_| c.sim_view())).await
}

/// Der Bereich der Auswahl (Blatt und Rahmen) für „Bereich prüfen“.
#[tauri::command]
pub async fn sim_area(core: State<'_, CoreHandle>) -> Result<Option<(i64, [f64; 4])>, String> {
    core.call(|c| c.sim_area_of_selection()).await
}

// ---------------------------------------------------------------- Revisionen auf dem Blatt

#[tauri::command]
pub async fn rev_marks(core: State<'_, CoreHandle>, id: Option<String>) -> Result<RevMarks, String> {
    core.call(move |c| c.rev_marks(id.as_deref())).await
}

#[tauri::command]
pub async fn rev_compare(core: State<'_, CoreHandle>, id: String, page: i64) -> Result<RevCompare, String> {
    core.call_r(move |c| c.rev_compare(&id, page)).await
}

/// Das Blatt im Stand einer freigegebenen Revision als Zeichenliste (wie `page`, mit Zeitangabe am Ende).
#[tauri::command]
pub async fn rev_old_page(core: State<'_, CoreHandle>, id: String, page: i64) -> Result<Response, String> {
    let mut bytes = core.call_r(move |c| c.rev_old_page_bytes(&id, page)).await?;
    bytes.extend_from_slice(&0u64.to_le_bytes());
    Ok(Response::new(bytes))
}

#[tauri::command]
pub async fn rev_open_ask(core: State<'_, CoreHandle>) -> Result<RevOpenAsk, String> {
    core.call(|c| c.rev_open_ask()).await
}

#[tauri::command]
pub async fn rev_pdf_name(core: State<'_, CoreHandle>, id: Option<String>) -> Result<String, String> {
    core.call(move |c| c.rev_pdf_name(id.as_deref())).await
}

/// Revisions-PDF schreiben; liefert Seitenzahl und Index.
#[tauri::command]
pub async fn export_rev_pdf(core: State<'_, CoreHandle>, path: String, id: Option<String>) -> Result<(usize, String), String> {
    core.call_r(move |c| c.rev_pdf(Path::new(&path), id.as_deref())).await
}

/// Blatt als SVG schreiben.
#[tauri::command]
pub async fn export_svg(core: State<'_, CoreHandle>, path: String, page: i64) -> Result<(), String> {
    core.call_r(move |c| c.export_svg(Path::new(&path), page)).await
}
