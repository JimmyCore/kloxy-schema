//! Tauri-Befehle des Fensters „Agenten“: anlegen, ändern, duplizieren, löschen, ordnen. Dünne Hülle um
//! `kxcore::ai::agents`; Prüfung, Speichern und Regeln (nicht den letzten, nicht während der Arbeit) stehen im Kern.
//! Schlüssel kommen hier nie vor: sie liegen im Schlüsselbund (`ai_set_key`).

use crate::kern::CoreHandle;
use kxcore::ai::agents::{Agent, AgentsOverview};
use tauri::State;

/// Alle Agenten mit Modell, Zustand und Löschgrund, dazu die Anbieter für die Modellwahl.
#[tauri::command]
pub async fn agents_overview(core: State<'_, CoreHandle>) -> Result<AgentsOverview, String> {
    core.call(|c| c.agents_overview()).await
}

/// Neuer Agent aus dem Entwurf; liefert seine id.
#[tauri::command]
pub async fn agent_create(core: State<'_, CoreHandle>, agent: Agent) -> Result<u64, String> {
    core.call_r(move |c| c.agent_create(agent)).await
}

#[tauri::command]
pub async fn agent_update(core: State<'_, CoreHandle>, agent: Agent) -> Result<(), String> {
    core.call_r(move |c| c.agent_update(agent)).await
}

#[tauri::command]
pub async fn agent_duplicate(core: State<'_, CoreHandle>, id: u64) -> Result<u64, String> {
    core.call_r(move |c| c.agent_duplicate(id)).await
}

#[tauri::command]
pub async fn agent_delete(core: State<'_, CoreHandle>, id: u64) -> Result<(), String> {
    core.call_r(move |c| c.agent_delete(id)).await
}

/// Agent an die Stelle `to` der Reihenfolge schieben (0 = oben).
#[tauri::command]
pub async fn agent_move(core: State<'_, CoreHandle>, id: u64, to: usize) -> Result<(), String> {
    core.call_r(move |c| c.agent_move(id, to)).await
}

/// Gelöschte mitgelieferte Agenten zurückholen; liefert ihre Anzahl.
#[tauri::command]
pub async fn agents_restore_standard(core: State<'_, CoreHandle>) -> Result<usize, String> {
    core.call_r(|c| c.agents_restore_standard()).await
}
