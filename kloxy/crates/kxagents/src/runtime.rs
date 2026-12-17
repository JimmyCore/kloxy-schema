//! The AI state of a document and the files it is kept in (agents, providers, voice, tasks).

use crate::agents::{ChatSession, Status, Store};
use crate::{access, day, tasks, voice};
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

/// AI state of a document.
pub struct AiRuntime {
    pub agents: Store,
    pub config: kxai::AiConfig,
    /// key from old settings, in case the keychain has none
    pub legacy_key: String,
    pub sessions: Vec<ChatSession>,
    pub next_session_id: u64,
    /// counts every visible change; on a new count the UI fetches the state
    pub rev: u64,
    /// pages a tool of the agent changed since the UI last asked
    pub changed_pages: BTreeSet<i64>,
    /// file the agents are saved in (APPDATA, folder kloxy.ai, agenten.json); `None` = do not save
    pub store_path: Option<PathBuf>,
    /// file of the voice settings (APPDATA, folder kloxy.ai, sprache.json); `None` = do not save
    pub voice_path: Option<PathBuf>,
    /// file of the AI providers (APPDATA, folder kloxy.ai, anbieter.json); `None` = do not save
    pub providers_path: Option<PathBuf>,
    /// folder of the tasks (APPDATA, kloxy.ai/auftraege); `None` = do not save
    pub tasks_dir: Option<PathBuf>,
    /// lists read per project folder (`tasks::project_folder`)
    pub task_index: HashMap<String, Vec<tasks::TaskSummary>>,
    /// fingerprint per task at the last save
    pub saved_fp: HashMap<u64, u64>,
    /// project folders whose list must be written again
    pub index_dirty: BTreeSet<String>,
    /// the day's total cost
    pub day: day::Ledger,
    /// the realtime conversation runs: the dispatcher's reports go to the UI (`dispatch.rs`)
    pub voice_live: bool,
    /// reports for the realtime conversation until the UI fetches them
    pub voice_notes: Vec<String>,
    /// the dispatcher wants to show the user a page (fetched once)
    pub goto: Option<i64>,
    /// pages created, copied or deleted: the UI reloads the page list (once)
    pub pages_dirty: bool,
    /// a deletion kloxy announced: pages and when (carried out only after an answer of the user)
    pub pending_delete: Option<(Vec<i64>, std::time::Instant)>,
    /// page layout of the project (key = project path), read once (`brief.rs`)
    pub layout: Option<(Option<String>, kxsdk::api::standard::sheet_layout::Aufbau)>,
    /// per task what its last request carried (`crate::context`); a task without one sends everything
    pub seen: HashMap<u64, crate::context::Seen>,
}

#[derive(Deserialize, Default)]
struct Settings2 {
    #[serde(default)]
    ai: AiSection,
}

#[derive(Deserialize, Default)]
struct AiSection {
    #[serde(default)]
    config: Option<kxai::AiConfig>,
    #[serde(default)]
    api_key: String,
}

/// Settings of the former app (read only): AI access and agents the user made.
pub fn load_user_settings() -> (Option<kxai::AiConfig>, String, Option<Store>) {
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

/// The own file of the agents; the old `app.ron` stays untouched.
pub fn agents_file() -> Option<PathBuf> {
    kxsdk::api::files::user_dir().map(|d| d.join("agenten.json"))
}

#[derive(serde::Serialize, Deserialize)]
struct AgentsFile {
    format: u32,
    store: Store,
}

/// Reads the saved agents (and brings them up to date); `None` if the file does not exist or is broken.
pub fn load_agents_file(path: &std::path::Path) -> Option<Store> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut f: AgentsFile = serde_json::from_str(&text).ok()?;
    f.store.migrate();
    Some(f.store)
}

/// Saves the agents. Never a key: `Agent` knows only provider ids and model names, the keys are in the keychain.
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
            seen: HashMap::new(),
            config,
            legacy_key,
            sessions: Vec::new(),
            next_session_id: 1,
            rev: 1,
            changed_pages: BTreeSet::new(),
        }
    }
}

impl AiRuntime {
    pub fn bump(&mut self) {
        self.rev += 1;
    }

    /// Change count: rises with every visible change, the UI fetches the state when it moves.
    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// Voice settings (language, reading aloud).
    pub fn voice_config(&self) -> &kxai::voice::VoiceConfig {
        &self.config.voice
    }

    /// The page task `session` works on; unknown tasks are ignored.
    pub fn set_ctx_page(&mut self, session: u64, page: i64) {
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
            s.ctx_page = page;
        }
    }

    /// A task runs or waits for the user.
    pub fn task_active(&self) -> bool {
        self.sessions.iter().any(|s| matches!(s.status, Status::Running | Status::Waiting))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{Agent, TaskDefaults};

    #[test]
    fn a_running_or_waiting_task_is_active() {
        let mut rt = AiRuntime::default();
        assert!(!rt.task_active());
        rt.sessions.push(ChatSession::new(1, &Agent::default(), None, String::new(), TaskDefaults::default()));
        assert!(!rt.task_active(), "a new task is ready, not active");
        rt.sessions[0].status = Status::Waiting;
        assert!(rt.task_active());
        rt.sessions[0].status = Status::Done;
        assert!(!rt.task_active());
    }
}
