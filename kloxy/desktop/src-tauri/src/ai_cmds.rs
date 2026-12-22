//! Befehle der KI: Anbieter und Schlüssel, Sitzungen, Vorschläge.

use crate::kern::CoreHandle;
use crate::startup::DevMode;
use tauri::State;

/// KI-Anbieter mit Herkunft des Schlüssels.
#[tauri::command]
pub async fn ai_providers(core: State<'_, CoreHandle>) -> Result<Vec<kxagents::access::ProviderInfo>, String> {
    core.call(|c| c.ai_providers()).await
}

/// Schlüssel eines Anbieters im Schlüsselbund speichern.
#[tauri::command]
pub async fn ai_set_key(core: State<'_, CoreHandle>, provider: String, key: String) -> Result<(), String> {
    core.call_r(move |c| c.ai_set_key(&provider, &key)).await
}

/// Schlüssel eines Anbieters aus dem Schlüsselbund löschen.
#[tauri::command]
pub async fn ai_remove_key(core: State<'_, CoreHandle>, provider: String) -> Result<(), String> {
    core.call_r(move |c| c.ai_remove_key(&provider)).await
}

/// Neuer Anbieter (`Anthropic`, `OpenAi`, `OpenAiCompatible`); liefert seine id.
#[tauri::command]
pub async fn ai_provider_add(core: State<'_, CoreHandle>, kind: kxagents::access::ProviderKind) -> Result<String, String> {
    core.call_r(move |c| c.ai_provider_add(kind)).await
}

/// Anbieter samt Schlüssel entfernen.
#[tauri::command]
pub async fn ai_provider_remove(core: State<'_, CoreHandle>, id: String) -> Result<(), String> {
    core.call_r(move |c| c.ai_provider_remove(&id)).await
}

/// Anbieter für Agenten ohne eigenen Anbieter.
#[tauri::command]
pub async fn ai_provider_default(core: State<'_, CoreHandle>, id: String) -> Result<(), String> {
    core.call_r(move |c| c.ai_provider_default(&id)).await
}

/// Name, Adresse, ein/aus oder starkes Modell eines Anbieters ändern.
#[tauri::command]
pub async fn ai_provider_update(core: State<'_, CoreHandle>, id: String, patch: kxagents::access::ProviderPatch) -> Result<(), String> {
    core.call_r(move |c| c.ai_provider_update(&id, patch)).await
}

/// Verbindung prüfen (Modellliste abfragen, kostet nichts); merkt sich die Modelle für die Auswahl.
#[tauri::command]
pub async fn ai_provider_test(core: State<'_, CoreHandle>, id: String) -> Result<kxagents::access::ProviderTest, String> {
    let pid = id.clone();
    let job = core.call_r(move |c| c.ai_provider_test_job(&pid)).await?;
    let (test, models) = tauri::async_runtime::spawn_blocking(move || job.run()).await.map_err(|e| e.to_string())?;
    if test.ok {
        core.call_r(move |c| c.ai_provider_models(&id, models)).await?;
    }
    Ok(test)
}

// ---------------------------------------------------------------- KI

/// Zustandsbild der KI (Agenten, Sitzungen, Vorschlag); holt auch die geänderten Blätter ab.
#[tauri::command]
pub async fn ai_snapshot(core: State<'_, CoreHandle>) -> Result<kxcore::ai::snapshot::AiSnapshot, String> {
    core.call(|c| c.ai_snapshot()).await
}

/// Sitzung eines Agenten (wird angelegt, falls es noch keine gibt).
#[tauri::command]
pub async fn ai_session(core: State<'_, CoreHandle>, agent: u64) -> Result<u64, String> {
    core.call(move |c| c.ai_session_for(agent)).await?.ok_or_else(|| "Agent gibt es nicht.".to_string())
}

/// Neuer Auftrag für einen Agenten (der jüngste leere wird wiederverwendet).
#[tauri::command]
pub async fn ai_new_task(core: State<'_, CoreHandle>, agent: u64) -> Result<u64, String> {
    core.call(move |c| c.ai_new_task(agent)).await?.ok_or_else(|| "Agent gibt es nicht.".to_string())
}

/// Gespeicherten Auftrag öffnen (in den Speicher laden).
#[tauri::command]
pub async fn ai_open_task(core: State<'_, CoreHandle>, id: u64) -> Result<u64, String> {
    core.call_r(move |c| c.ai_open_task(id)).await
}

#[tauri::command]
pub async fn ai_task_rename(core: State<'_, CoreHandle>, id: u64, title: String) -> Result<(), String> {
    core.call_r(move |c| c.ai_task_rename(id, &title)).await
}

#[tauri::command]
pub async fn ai_task_pin(core: State<'_, CoreHandle>, id: u64, pinned: bool) -> Result<(), String> {
    core.call_r(move |c| c.ai_task_pin(id, pinned)).await
}

/// Drops open requested items of a task (all open ones without keys), or takes dropping back.
#[tauri::command]
pub async fn ai_task_drop_items(core: State<'_, CoreHandle>, id: u64, keys: Vec<String>, restore: bool) -> Result<String, String> {
    core.call_r(move |c| c.ai_task_drop_items(id, &keys, restore)).await
}

#[tauri::command]
pub async fn ai_task_delete(core: State<'_, CoreHandle>, id: u64) -> Result<(), String> {
    core.call_r(move |c| c.ai_task_delete(id)).await
}

/// Modus eines Auftrags: `fragen`, `planen`, `freigabe`, `automatisch`.
#[tauri::command]
pub async fn ai_set_mode(core: State<'_, CoreHandle>, session: u64, mode: String) -> Result<(), String> {
    core.call_r(move |c| c.ai_set_mode(session, &mode)).await
}

/// Kostengrenze eines Auftrags in Dollar (0 = keine).
#[tauri::command]
pub async fn ai_set_limit(core: State<'_, CoreHandle>, session: u64, limit: f64) -> Result<(), String> {
    core.call_r(move |c| c.ai_set_limit(session, limit)).await
}

/// Versatz der Ortszeit zur UTC in Minuten (Tagessumme beginnt um Mitternacht Ortszeit).
#[tauri::command]
pub async fn ai_set_clock(core: State<'_, CoreHandle>, tz_min: i32) -> Result<(), String> {
    core.call(move |c| c.ai_set_clock(tz_min)).await
}

/// Windows-Benachrichtigung „Auftrag fertig / braucht dich“ (die Oberfläche entscheidet, wann: Fenster nicht vorne,
/// Einstellung an). Ohne Erfolg still: dann blinkt nur das Taskleistensymbol.
#[tauri::command]
pub fn ai_notify(app: tauri::AppHandle, title: String, body: String) -> Result<(), String> {
    use tauri::Manager;
    use tauri_plugin_notification::NotificationExt;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
    app.notification().builder().title(title).body(body).show().map_err(|e| e.to_string())
}

/// Vorgemerkte Nachricht aus der Warteschlange nehmen; liefert ihren Text.
#[tauri::command]
pub async fn ai_queue_remove(core: State<'_, CoreHandle>, session: u64, index: usize) -> Result<String, String> {
    core.call_r(move |c| c.ai_queue_remove(session, index)).await
}

/// Antwort auf die offene Karte (Rückfrage, Plan, Kostengrenze).
#[tauri::command]
pub async fn ai_answer(core: State<'_, CoreHandle>, session: u64, answer: kxagents::flow::Answer, page: i64) -> Result<(), String> {
    core.call_r(move |c| c.ai_answer(session, answer, page)).await
}

#[tauri::command]
pub async fn ai_send(core: State<'_, CoreHandle>, session: u64, text: String, page: i64) -> Result<(), String> {
    core.call_r(move |c| c.ai_send(session, &text, page)).await
}

#[tauri::command]
pub async fn ai_stop(core: State<'_, CoreHandle>, session: u64) -> Result<(), String> {
    core.call(move |c| c.ai_stop(session)).await?;
    Ok(())
}

#[tauri::command]
pub async fn ai_reset(core: State<'_, CoreHandle>, session: u64) -> Result<(), String> {
    core.call(move |c| c.ai_reset(session)).await?;
    Ok(())
}

/// Vorschlag übernehmen (`true`) oder verwerfen (`false`); Text für die Befehlszeile.
#[tauri::command]
pub async fn ai_decide(core: State<'_, CoreHandle>, revision: String, accept: bool, force: Option<bool>) -> Result<String, String> {
    core.call_r(move |c| c.decide_reviewed_proposal(&revision, accept, force.unwrap_or(false))).await
}

#[tauri::command]
pub async fn ai_repair_proposal(core: State<'_, CoreHandle>, revision: String, reference: String) -> Result<String, String> {
    core.call_r(move |c| c.repair_reviewed_proposal(&revision, &reference)).await
}

/// Nur für Prüfstand-Läufe (`--top`): ein Werkzeug des Agenten ohne Modell ausführen, wie in den Kerntests.
#[tauri::command]
pub async fn ai_tool_dev(core: State<'_, CoreHandle>, dev: State<'_, DevMode>, session: u64, page: i64, name: String, input: String) -> Result<String, String> {
    if !dev.0 {
        return Err("nur im Prüfstand".into());
    }
    let input: serde_json::Value = serde_json::from_str(&input).map_err(|e| e.to_string())?;
    core.call_r(move |c| {
        c.ai.set_ctx_page(session, page);
        c.ai_tool(session, &name, &input).map(|(v, l)| format!("{l} {v}"))
    })
    .await
}

#[tauri::command]
pub async fn ai_point_examples(core: State<'_, CoreHandle>, session: u64, request: String) -> Result<String, String> {
    core.call_r(move |c| c.ai_point_examples(session, &request)).await
}

#[tauri::command]
pub async fn ai_draft_review(core: State<'_, CoreHandle>, session: u64, brief: String, approval: Option<String>) -> Result<String, String> {
    core.call_r(move |c| c.ai_draft_review(session, &brief, approval)).await
}
