//! Tauri-Befehle des Chats: Anhänge, Wahl für die Sitzung (Modell, Denkstufe, Internet), Quellen öffnen und Sprache.
//! Dünne Hülle um `mscore::ai::chat` und `mscore::ai::voice`; Regeln, Grenzen und Fehlertexte stehen im Kern.
//! Das Mikrofon (cpal) liegt in `voice_rec.rs`. Schlüssel kommen hier nie vor (Schlüsselbund, im Kern aufgelöst).

use crate::kern::CoreHandle;
use crate::voice_rec::Recorder;
use mscore::ai::chat::{ChatChoice, ChatOptions, FileInfo};
use mscore::ai::voice::{self as kvoice, VoiceConfig, VoiceInfo};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::State;

// ---------------------------------------------------------------- Anhänge

/// Ergebnis beim Anhängen mehrerer Dateien: was gelungen ist und was nicht (mit Grund).
#[derive(Serialize)]
pub struct AttachResult {
    pub files: Vec<FileInfo>,
    pub errors: Vec<String>,
}

/// Dateien von der Platte anhängen (Dateidialog, Ziehen ins Fenster). Jede Datei einzeln: eine schlechte stoppt die anderen nicht.
#[tauri::command]
pub async fn chat_attach_paths(core: State<'_, CoreHandle>, session: u64, paths: Vec<String>) -> Result<AttachResult, String> {
    core
        .call(move |c| {
            let mut out = AttachResult { files: Vec::new(), errors: Vec::new() };
            for p in paths {
                match c.ai_attach_path(session, &PathBuf::from(p)) {
                    Ok(f) => out.files.push(f),
                    Err(e) => out.errors.push(e),
                }
            }
            out
        })
        .await
}

/// Rohe Bytes anhängen (Einfügen aus der Zwischenablage): Rumpf = Datei, Kopf `x-session` = Sitzung, `x-name` = Name (URL-codiert).
#[tauri::command]
pub async fn chat_attach_bytes(core: State<'_, CoreHandle>, request: Request<'_>) -> Result<FileInfo, String> {
    let header = |n: &str| request.headers().get(n).and_then(|v| v.to_str().ok()).map(str::to_string);
    let session: u64 = header("x-session").and_then(|v| v.parse().ok()).ok_or("Sitzung fehlt.")?;
    let name = header("x-name").map(|v| percent_decode(&v)).unwrap_or_else(|| "Datei".into());
    let InvokeBody::Raw(data) = request.body() else { return Err("Rohdaten erwartet.".into()) };
    let data = data.clone();
    core.call_r(move |c| c.ai_attach_bytes(session, &name, &data)).await
}

#[tauri::command]
pub async fn chat_detach(core: State<'_, CoreHandle>, session: u64, index: usize) -> Result<(), String> {
    core.call_r(move |c| c.ai_detach(session, index)).await
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

// ---------------------------------------------------------------- Wahl für die Sitzung, Quellen

#[tauri::command]
pub async fn chat_options(core: State<'_, CoreHandle>, session: u64) -> Result<ChatOptions, String> {
    core.call_r(move |c| c.ai_chat_options(session)).await
}

#[tauri::command]
pub async fn chat_set(core: State<'_, CoreHandle>, session: u64, choice: ChatChoice) -> Result<(), String> {
    core.call_r(move |c| c.ai_chat_set(session, choice)).await
}

/// Eine Quelle im Browser öffnen. Nur Webadressen (http, https), nie Dateien oder Programme.
#[tauri::command(async)]
pub fn chat_open_url(url: String) -> Result<(), String> {
    // dieselbe Prüfung wie bei `open_url` (nur http und https, Länge, keine Steuer- und Leerzeichen); das Betriebssystem
    // bekommt die Adresse als ein Argument
    crate::cmds_edit::open_url(url)
}

// ---------------------------------------------------------------- Sprache

/// Die laufende Aufnahme (höchstens eine).
static REC: Mutex<Option<Recorder>> = Mutex::new(None);

#[derive(Serialize)]
pub struct RecStatus {
    pub recording: bool,
    /// Pegel 0 … 1 (dB-Skala, leise Sprache bleibt sichtbar)
    pub level: f32,
    pub seconds: f32,
    /// Höchstdauer erreicht oder Gerätefehler: die Oberfläche beendet die Aufnahme
    pub full: bool,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn voice_info(core: State<'_, CoreHandle>) -> Result<VoiceInfo, String> {
    core.call(|c| c.voice_info()).await
}

#[tauri::command]
pub async fn voice_set(core: State<'_, CoreHandle>, config: VoiceConfig) -> Result<(), String> {
    core.call_r(move |c| c.voice_set(config)).await
}

/// Aufnahme beginnen. Vorher wird geprüft, ob die Erkennung einsatzbereit ist (sonst gleich ein Hinweis statt einer Aufnahme ins Leere).
#[tauri::command]
pub async fn voice_start(core: State<'_, CoreHandle>) -> Result<(), String> {
    core.call_r(|c| c.voice_stt_job().map(|_| ())).await?;
    tauri::async_runtime::spawn_blocking(|| {
        let mut slot = REC.lock().map_err(|_| "Aufnahme nicht verfügbar.".to_string())?;
        if slot.is_some() {
            return Ok(());
        }
        *slot = Some(Recorder::start(kvoice::MAX_SECONDS)?);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(async)]
pub fn voice_status() -> RecStatus {
    let slot = REC.lock().ok();
    match slot.as_deref().and_then(|s| s.as_ref()) {
        Some(r) => {
            let error = r.error();
            RecStatus { recording: true, level: kvoice::level_unit(r.level()), seconds: r.recorded_seconds(), full: r.is_full() || error.is_some(), error }
        }
        None => RecStatus { recording: false, level: 0.0, seconds: 0.0, full: false, error: None },
    }
}

/// Aufnahme beenden und erkennen: der Text, oder ein fertiger deutscher Satz als Fehler.
#[tauri::command]
pub async fn voice_stop(core: State<'_, CoreHandle>) -> Result<String, String> {
    let rec = REC.lock().ok().and_then(|mut s| s.take()).ok_or("Es läuft keine Aufnahme.")?;
    let job = core.call_r(|c| c.voice_stt_job()).await?;
    tauri::async_runtime::spawn_blocking(move || job.run(rec.finish())).await.map_err(|e| e.to_string())?
}

/// Aufnahme verwerfen.
#[tauri::command(async)]
pub fn voice_cancel() {
    if let Some(r) = REC.lock().ok().and_then(|mut s| s.take()) {
        r.cancel();
    }
}

/// Wie eine Antwort gesprochen wird: Abschnitte, und ob die KI-Stimme (sonst die Systemstimme der Oberfläche) spricht.
#[derive(Serialize)]
pub struct SpeakPlan {
    pub chunks: Vec<String>,
    pub ai_voice: bool,
    pub language: String,
    /// Problem mit der KI-Stimme (fehlender Schlüssel …): dann spricht die Systemstimme, die Meldung erscheint einmal
    pub problem: String,
    /// Klang der KI-Stimme (`futur` oder leer), siehe `VoiceConfig::tts_fx`
    pub fx: String,
}

#[tauri::command]
pub async fn voice_plan(core: State<'_, CoreHandle>, text: String) -> Result<SpeakPlan, String> {
    core
        .call(move |c| {
            let (ai, problem) = match c.voice_tts_job() {
                Ok(j) => (j.is_some(), String::new()),
                Err(e) => (false, e),
            };
            SpeakPlan { chunks: kvoice::voice_chunks(&text), ai_voice: ai, language: c.ai.config.voice.language.clone(), problem, fx: c.ai.config.voice.tts_fx.clone() }
        })
        .await
}

/// Ein Abschnitt mit der KI-Stimme als WAV; mit `config` (Probehören) nach dem Entwurf des Dialogs statt der gespeicherten Einstellung.
#[tauri::command]
pub async fn voice_wav(core: State<'_, CoreHandle>, text: String, config: Option<VoiceConfig>) -> Result<Response, String> {
    let job = core
        .call_r(move |c| match config {
            Some(cfg) => c.voice_tts_job_with(&cfg),
            None => c.voice_tts_job(),
        })
        .await?
        .ok_or("Die KI-Stimme ist ausgeschaltet.")?;
    let wav = tauri::async_runtime::spawn_blocking(move || job.wav(&text)).await.map_err(|e| e.to_string())??;
    Ok(Response::new(wav))
}

// ---------------------------------------------------------------- Echtzeit-Gespräch und Zentrale

/// Echtzeit-Gespräch verbinden: Angebot der Oberfläche (WebRTC-SDP) → Antwort. Anweisung und Werkzeuge der Zentrale
/// kommen aus dem Kern, der Schlüssel bleibt im Kern.
#[tauri::command]
pub async fn voice_realtime(core: State<'_, CoreHandle>, offer: String) -> Result<String, String> {
    let job = core.call_r(|c| c.voice_realtime_job()).await?;
    tauri::async_runtime::spawn_blocking(move || job.connect(&offer)).await.map_err(|e| e.to_string())?
}

/// Werkzeug der Zentrale aus dem Echtzeit-Gespräch; Ergebnis als JSON-Text für das Sprachmodell.
#[tauri::command]
pub async fn ai_dispatch_call(core: State<'_, CoreHandle>, name: String, input: serde_json::Value) -> Result<String, String> {
    core.call(move |c| match c.ai_dispatch_call(&name, &input) {
        Ok(v) => v.to_string(),
        Err(e) => serde_json::json!({ "error": e }).to_string(),
    })
    .await
}

/// Gesagtes ins Gespräch der Zentrale schreiben (`user` = der Nutzer, sonst kloxy).
#[tauri::command]
pub async fn ai_dispatch_log(core: State<'_, CoreHandle>, user: bool, text: String) -> Result<(), String> {
    core.call_r(move |c| c.ai_dispatch_log(user, &text)).await
}

/// Gesprächsauftrag der Zentrale (für die Anzeige im Chat).
#[tauri::command]
pub async fn ai_dispatch_session(core: State<'_, CoreHandle>) -> Result<u64, String> {
    core.call_r(|c| c.ai_dispatch_session().ok_or_else(|| "Die Zentrale „kloxy“ fehlt in der Agentenliste.".to_string())).await
}

/// Echtzeit-Gespräch an oder aus (Meldungen der Zentrale gehen dann an die Oberfläche).
#[tauri::command]
pub async fn ai_voice_live(core: State<'_, CoreHandle>, on: bool) -> Result<(), String> {
    core.call(move |c| c.ai_voice_live(on)).await
}
