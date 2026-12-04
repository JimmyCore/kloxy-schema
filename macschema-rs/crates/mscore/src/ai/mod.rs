//! KI im Kern (T5). Agenten, Systemprompt und Plan stammen aus msedit (UI-frei übernommen); die Agentenschleife ist neu:
//! ereignisgetrieben statt pro Bildschirmbild abgefragt. Der Kern-Thread ruft `poll_ai` alle paar Millisekunden auf,
//! solange eine Anfrage läuft, und meldet jede Änderung über den Zähler `rev` (die Oberfläche holt dann das Zustandsbild).
//!
//! Agenten verwalten (anlegen, ändern, duplizieren, löschen, ordnen, speichern): `agents.rs`. Agenten-Zeiger (Orte der Werkzeugaufrufe): `pointer.rs`.
//!
//! Chat der Spalte (Anhänge, Modellwahl, Internet, Quellen): `chat.rs`. Sprache (Aufnahme-Rechnung, Erkennung, Sprechtext): `voice.rs`.
//!
//! Nicht dabei (T5): Delegieren an parallele Helfer.

pub mod access;
pub mod agents;
pub mod brief;
pub mod chat;
pub mod commands;
pub mod day;
pub mod dispatch;
pub mod flow;
pub mod plan;
pub mod pointer;
pub mod prompt;
pub mod runner;
pub mod snapshot;
pub mod tasks;
pub mod team;
pub mod typicals;
pub mod voice;

pub(crate) mod parallel {
    /// Was ein Helfer darf: lesen und hinzufügen (nur der Systemprompt-Teil „Helfer“ nutzt das).
    pub(crate) const HELPER_TOOLS: [&str; 12] = ["get_page", "search_symbols", "get_symbol", "place_symbol", "draw_wire", "add_junction", "add_text", "add_link", "set_device_tag", "list_field_devices", "place_field_feeder", "check_standard"];
}

use agents::{ChatSession, Store};
use msproject::agent_tools::Proposal;
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

/// Zustand der KI eines Dokuments.
pub struct AiRuntime {
    pub agents: Store,
    pub config: msai::AiConfig,
    /// Schlüssel aus alten Einstellungen, falls der Schlüsselbund keinen hat
    pub legacy_key: String,
    pub sessions: Vec<ChatSession>,
    pub next_session_id: u64,
    /// offener Vorschlag eines Agenten (höchstens einer)
    pub proposal: Option<Proposal>,
    /// zählt jede sichtbare Änderung; die Oberfläche holt bei neuem Stand das Zustandsbild
    pub rev: u64,
    /// Blätter, die ein Werkzeug des Agenten geändert hat, seit die Oberfläche zuletzt fragte
    pub changed_pages: BTreeSet<i64>,
    /// Datei, in der die Agenten gespeichert werden (APPDATA, Ordner kloxy.ai, agenten.json); `None` = nicht speichern
    pub store_path: Option<PathBuf>,
    /// Datei der Spracheinstellung (APPDATA, Ordner kloxy.ai, sprache.json); `None` = nicht speichern
    pub voice_path: Option<PathBuf>,
    /// Datei der KI-Anbieter (APPDATA, Ordner kloxy.ai, anbieter.json); `None` = nicht speichern
    pub providers_path: Option<PathBuf>,
    /// Ablage der Aufträge (APPDATA, kloxy.aiuftraege); `None` = nicht speichern
    pub tasks_dir: Option<PathBuf>,
    /// gelesene Listen je Projektordner (`tasks::project_folder`)
    pub task_index: HashMap<String, Vec<tasks::TaskSummary>>,
    /// Fingerabdruck je Auftrag beim letzten Speichern
    pub saved_fp: HashMap<u64, u64>,
    /// Projektordner, deren Liste neu geschrieben werden muss
    pub index_dirty: BTreeSet<String>,
    /// Tagessumme der Kosten (K4)
    pub day: day::Ledger,
    /// das Echtzeit-Gespräch läuft: Meldungen der Zentrale gehen an die Oberfläche (`dispatch.rs`)
    pub voice_live: bool,
    /// Meldungen für das Echtzeit-Gespräch, bis die Oberfläche sie abholt
    pub voice_notes: Vec<String>,
    /// die Zentrale will dem Nutzer ein Blatt zeigen (einmal abgeholt)
    pub goto: Option<i64>,
    /// Blätter angelegt, kopiert oder gelöscht: die Oberfläche lädt die Blattliste neu (einmal)
    pub pages_dirty: bool,
    /// Löschen, das kloxy angekündigt hat: Blätter und wann (erst nach einer Antwort des Nutzers ausgeführt)
    pub pending_delete: Option<(Vec<i64>, std::time::Instant)>,
    /// Blattaufbau des Projekts (Schlüssel = Projektpfad), einmal abgelesen (`brief.rs`)
    pub layout: Option<(Option<String>, msproject::aufbau::Aufbau)>,
}

#[derive(Deserialize, Default)]
struct Settings2 {
    #[serde(default)]
    ai: AiSection,
}

#[derive(Deserialize, Default)]
struct AiSection {
    #[serde(default)]
    config: Option<msai::AiConfig>,
    #[serde(default)]
    api_key: String,
}

/// Die bisherigen Einstellungen der egui-App (nur lesen, E9): KI-Zugang und selbst angelegte Agenten.
pub fn load_user_settings() -> (Option<msai::AiConfig>, String, Option<Store>) {
    let Some(app) = std::env::var_os("APPDATA") else { return (None, String::new(), None) };
    let path: PathBuf = PathBuf::from(app).join("Schema-Editor").join("data").join("app.ron");
    let Ok(text) = std::fs::read_to_string(&path) else { return (None, String::new(), None) };
    let Ok(map) = ron::from_str::<HashMap<String, String>>(&text) else { return (None, String::new(), None) };
    let s2 = map.get("settings_v2").and_then(|s| ron::from_str::<Settings2>(s).ok()).unwrap_or_default();
    let mut store = map.get("agents").and_then(|s| ron::from_str::<Store>(s).ok());
    if let Some(s) = store.as_mut() {
        s.migrate();
    }
    (s2.ai.config, s2.ai.api_key, store)
}

/// Eigene Datei der Agentenverwaltung. Die alte `app.ron` bleibt unberührt (die egui-App schreibt sie selbst).
pub fn agents_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("SchemaGPT").join("agenten.json"))
}

#[derive(serde::Serialize, Deserialize)]
struct AgentsFile {
    format: u32,
    store: Store,
}

/// Gespeicherte Agenten lesen (und auf den neuesten Stand bringen); `None`, wenn es die Datei nicht gibt oder sie defekt ist.
pub fn load_agents_file(path: &std::path::Path) -> Option<Store> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut f: AgentsFile = serde_json::from_str(&text).ok()?;
    f.store.migrate();
    Some(f.store)
}

/// Agenten speichern. Nie ein Schlüssel: `Agent` kennt nur Anbieter-ids und Modellnamen, die Schlüssel liegen im Schlüsselbund.
pub fn save_agents_file(path: &std::path::Path, store: &Store) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(&AgentsFile { format: 1, store: store.clone() }).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{} nicht beschreibbar: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{} nicht ersetzbar: {e}", path.display()))
}

impl Default for AiRuntime {
    fn default() -> Self {
        let (config, legacy_key, store) = load_user_settings();
        let store_path = agents_file();
        let own = store_path.as_deref().and_then(load_agents_file);
        let voice_path = voice::voice_file();
        let mut config = config.unwrap_or_default();
        let providers_path = access::providers_file();
        if let Some(p) = providers_path.as_deref() {
            access::load_providers_file(p, &mut config);
        }
        if let Some(v) = voice_path.as_deref().and_then(voice::load_voice_file) {
            config.voice = v;
        }
        AiRuntime {
            agents: own.or(store).unwrap_or_default(),
            store_path,
            voice_path,
            providers_path,
            tasks_dir: tasks::tasks_root(),
            task_index: HashMap::new(),
            saved_fp: HashMap::new(),
            index_dirty: BTreeSet::new(),
            day: day::Ledger::default(),
            voice_live: false,
            voice_notes: Vec::new(),
            goto: None,
            pages_dirty: false,
            pending_delete: None,
            layout: None,
            config,
            legacy_key,
            sessions: Vec::new(),
            next_session_id: 1,
            proposal: None,
            rev: 1,
            changed_pages: BTreeSet::new(),
        }
    }
}

impl AiRuntime {
    pub fn bump(&mut self) {
        self.rev += 1;
    }
}
