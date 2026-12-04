//! Aufträge (K1 in docs/ki-agenten-konzept.md): Sitzungen bleiben, bis der Nutzer sie löscht, auch über einen Neustart.
//!
//! Ablage nur lokal: `%APPDATA%\SchemaGPT\auftraege\<Projektordner>\` mit `index.json` (was die Liste braucht) und je
//! Auftrag `<id>.json` (Verlauf, Gespräch für das Modell, Plan, Kosten, Wahl). Nie im `.ewf`-Ordner.
//!
//! Geschrieben wird nur in [`Workspace::ai_persist`], das der Kern-Thread nach jeder sichtbaren Änderung aufruft
//! (Tests rufen es selbst). Was sich nicht geändert hat (Fingerabdruck), wird nicht neu geschrieben. Gelesen wird
//! träge: die Liste aus dem Index, ein Auftrag erst, wenn man ihn öffnet.

use super::agents::{ChatSession, Item, Msg, Source, Status, Who};
use crate::workspace::Workspace;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Version der Auftragsdateien.
const FORMAT: u32 = 1;
/// Ordner für Aufträge ohne gespeichertes Schema.
const NO_PROJECT: &str = "ohne-projekt";

/// Eine Zeile der Liste „Aufträge“.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct TaskSummary {
    pub id: u64,
    pub agent: u64,
    pub title: String,
    /// "bereit", "arbeitet", "wartet", "fertig", "unterbrochen"
    pub status: String,
    pub pinned: bool,
    /// Sekunden seit 1970
    pub created: u64,
    pub updated: u64,
    pub cost: f64,
    /// letzte Zeile des Verlaufs, gekürzt (Untertitel in der Liste)
    pub last: String,
    /// was der Auftrag vom Nutzer braucht („Rückfrage“, „Plan zur Freigabe“, „Kostengrenze“, „Vorschlag“), sonst leer
    pub need: String,
    /// Unterauftrag von diesem Auftrag
    pub parent: Option<u64>,
    /// Modus (`fragen`, `planen`, `freigabe`, `automatisch`; Leitstand)
    pub mode: String,
    /// Planschritte erledigt und gesamt (0/0 = kein Plan)
    pub steps: (usize, usize),
    /// Blätter des Plans („12“, „3–8“, „3, 7, 12“), leer = keine genannt
    pub pages: String,
    /// liegt im Speicher (sonst nur im Index)
    #[serde(skip)]
    pub loaded: bool,
}

impl Default for TaskSummary {
    fn default() -> Self {
        TaskSummary {
            id: 0,
            agent: 0,
            title: String::new(),
            status: "bereit".into(),
            pinned: false,
            created: 0,
            updated: 0,
            cost: 0.0,
            last: String::new(),
            need: String::new(),
            parent: None,
            mode: "freigabe".into(),
            steps: (0, 0),
            pages: String::new(),
            loaded: false,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct IndexFile {
    format: u32,
    tasks: Vec<TaskSummary>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct MsgRec {
    who: String,
    text: String,
    items: Vec<(bool, String)>,
    at_ms: u64,
    files: Vec<String>,
    sources: Vec<Source>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct TaskFile {
    format: u32,
    id: u64,
    agent: u64,
    project: Option<String>,
    project_title: String,
    title: String,
    status: String,
    pinned: bool,
    created: u64,
    updated: u64,
    msgs: Vec<MsgRec>,
    conversation: Vec<msai::Message>,
    plan: Vec<(String, bool)>,
    tokens: (u64, u64),
    cost: f64,
    cost_unknown: bool,
    choice: super::chat::ChatChoice,
    ctx_page: i64,
    sys_page: i64,
    /// das Gespräch lief mit Internet (die Werkzeugliste muss beim Fortsetzen gleich bleiben)
    web: bool,
    used_model: String,
    mode: super::flow::Mode,
    card: Option<super::flow::Card>,
    held: Vec<msai::Part>,
    queue: Vec<String>,
    limit: f64,
    plan_pages: Vec<Option<i64>>,
    parent: Option<u64>,
    area: Option<[f64; 4]>,
    /// Auftragsmappe im Systemprompt (fest je Gespräch, sonst greift der Zwischenspeicher des Anbieters nicht)
    brief: String,
}

/// Wurzel der Ablage im Benutzerprofil; `None` ohne APPDATA.
pub fn tasks_root() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("SchemaGPT").join("auftraege"))
}

/// Ordnername eines Projekts: lesbarer Name plus Prüfsumme des Pfads (zwei Schemas gleichen Namens bleiben getrennt).
pub fn project_folder(key: Option<&str>) -> String {
    let Some(k) = key else { return NO_PROJECT.into() };
    let stem: String = Path::new(k)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
        .chars()
        // Windows unterscheidet Gross/klein im Pfad nicht, der Ordner auch nicht
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c.to_ascii_lowercase() } else { '_' })
        .take(40)
        .collect();
    // FNV-1a: über Programmstände gleich (DefaultHasher ist es nicht garantiert)
    let mut h: u64 = 0xcbf29ce484222325;
    for b in k.to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{}-{h:016x}", if stem.is_empty() { "schema" } else { &stem })
}

pub(crate) fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{} nicht beschreibbar: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{} nicht ersetzbar: {e}", path.display()))
}

fn who_key(w: Who) -> &'static str {
    match w {
        Who::User => "du",
        Who::Agent => "agent",
        Who::System => "system",
    }
}

/// Titel eines neuen Auftrags aus seiner ersten Nachricht: erste Zeile, höchstens 60 Zeichen, an einer Wortgrenze gekürzt.
pub fn title_from(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").trim();
    if line.chars().count() <= 60 {
        return line.to_string();
    }
    let cut: String = line.chars().take(60).collect();
    let at = cut.rfind(' ').filter(|&i| i >= 30).unwrap_or(cut.len());
    format!("{}…", cut[..at].trim_end_matches([',', ';', ':', '.', ' ']))
}

/// Kurzer Untertitel aus der letzten Nachricht.
fn last_line(s: &ChatSession) -> String {
    let t = s.msgs.iter().rev().find(|m| !m.text.trim().is_empty()).map(|m| m.text.as_str()).unwrap_or("");
    let line = t.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    let mut out: String = line.chars().take(80).collect();
    if line.chars().count() > 80 {
        out.push('…');
    }
    out
}

/// Fingerabdruck dessen, was gespeichert wird (ohne den laufenden Text des Stroms).
fn fingerprint(s: &ChatSession) -> u64 {
    let mut h = DefaultHasher::new();
    s.msgs.len().hash(&mut h);
    if let Some(m) = s.msgs.last() {
        m.text.len().hash(&mut h);
        m.text.hash(&mut h);
        m.items.len().hash(&mut h);
    }
    s.conversation.len().hash(&mut h);
    s.status.label_key().hash(&mut h);
    s.title.hash(&mut h);
    s.pinned.hash(&mut h);
    s.cost.to_bits().hash(&mut h);
    s.plan.hash(&mut h);
    format!("{:?}", s.choice).hash(&mut h);
    s.ctx_page.hash(&mut h);
    s.mode.key().hash(&mut h);
    format!("{:?}", s.card).hash(&mut h);
    s.queue.hash(&mut h);
    s.limit.to_bits().hash(&mut h);
    h.finish()
}

pub(crate) fn summary_of(s: &ChatSession) -> TaskSummary {
    let need = match (&s.card, s.status) {
        (Some(c), _) => c.need(),
        (None, Status::Waiting) => "Vorschlag",
        _ => "",
    };
    TaskSummary {
        id: s.id,
        agent: s.agent,
        title: s.title.clone(),
        status: s.status.label_key().into(),
        pinned: s.pinned,
        created: s.created,
        updated: s.updated,
        cost: s.cost,
        last: last_line(s),
        need: need.into(),
        parent: s.parent,
        mode: s.mode.key().into(),
        steps: (s.plan.iter().filter(|p| p.1).count(), s.plan.len()),
        pages: pages_text(&s.plan_pages),
        loaded: true,
    }
}

/// Blätter eines Plans kurz: eines „12“, eine lückenlose Folge „3–8“, sonst „3, 7, 12“.
pub fn pages_text(pages: &[Option<i64>]) -> String {
    let mut p: Vec<i64> = pages.iter().flatten().copied().collect();
    p.sort_unstable();
    p.dedup();
    match p.as_slice() {
        [] => String::new(),
        [a] => a.to_string(),
        [a, .., b] if (b - a) as usize + 1 == p.len() => format!("{a}–{b}"),
        _ => p.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "),
    }
}

fn to_file(s: &ChatSession) -> TaskFile {
    TaskFile {
        format: FORMAT,
        id: s.id,
        agent: s.agent,
        project: s.project.clone(),
        project_title: s.project_title.clone(),
        title: s.title.clone(),
        status: s.status.label_key().into(),
        pinned: s.pinned,
        created: s.created,
        updated: s.updated,
        msgs: s
            .msgs
            .iter()
            .map(|m| MsgRec {
                who: who_key(m.who).into(),
                text: m.text.clone(),
                items: m.items.iter().map(|i| (i.warn, i.text.clone())).collect(),
                at_ms: m.at.as_millis() as u64,
                files: m.files.clone(),
                sources: m.sources.clone(),
            })
            .collect(),
        conversation: s.conversation.clone(),
        plan: s.plan.clone(),
        tokens: s.tokens,
        cost: s.cost,
        cost_unknown: s.cost_unknown,
        choice: s.choice.clone(),
        ctx_page: s.ctx_page,
        sys_page: s.sys_page,
        brief: s.brief.clone(),
        web: s.web.as_ref().is_some_and(|w| w.any()),
        used_model: s.used_model.clone(),
        mode: s.mode,
        card: s.card.clone(),
        held: s.held.clone(),
        queue: s.queue.clone(),
        limit: s.limit,
        plan_pages: s.plan_pages.clone(),
        parent: s.parent,
        area: s.area,
    }
}

impl Workspace {
    pub(crate) fn task_key(&self) -> Option<String> {
        self.path.as_ref().map(|p| p.to_string_lossy().to_string())
    }

    fn task_dir(&self, key: Option<&str>) -> Option<PathBuf> {
        self.ai.tasks_dir.as_ref().map(|d| d.join(project_folder(key)))
    }

    /// Index eines Projekts aus der Ablage (einmal gelesen, danach aus dem Zwischenspeicher).
    fn task_index(&mut self, key: Option<&str>) -> &mut Vec<TaskSummary> {
        let folder = project_folder(key);
        if !self.ai.task_index.contains_key(&folder) {
            let list =
                self.task_dir(key).and_then(|d| std::fs::read_to_string(d.join("index.json")).ok()).and_then(|t| serde_json::from_str::<IndexFile>(&t).ok()).map(|f| f.tasks).unwrap_or_default();
            self.ai.task_index.insert(folder.clone(), list);
        }
        self.ai.task_index.get_mut(&folder).expect("eben eingefügt")
    }

    /// Neue, über Neustarts eindeutige id (Millisekunden, mindestens eins mehr als die letzte).
    pub(crate) fn new_task_id_pub(&mut self) -> u64 {
        self.new_task_id()
    }

    fn new_task_id(&mut self) -> u64 {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let id = now.max(self.ai.next_session_id);
        self.ai.next_session_id = id + 1;
        id
    }

    /// Alle Aufträge des geöffneten Projekts: geladene (mit ihrem aktuellen Stand) und gespeicherte, neueste zuerst.
    /// Helfer-Sitzungen paralleler Arbeit erscheinen nicht.
    pub fn ai_tasks(&mut self) -> Vec<TaskSummary> {
        let key = self.task_key();
        let mut out: Vec<TaskSummary> = self.ai.sessions.iter().filter(|s| s.project == key && s.worker.is_none()).map(summary_of).collect();
        let stored: Vec<TaskSummary> = self.task_index(key.as_deref()).clone();
        for t in stored {
            if !out.iter().any(|o| o.id == t.id) {
                out.push(t);
            }
        }
        // leere, nie benutzte Aufträge zählen nicht
        out.retain(|t| !t.loaded || self.ai.sessions.iter().any(|s| s.id == t.id && (!s.msgs.is_empty() || !s.conversation.is_empty())));
        out.sort_by(|a, b| b.updated.cmp(&a.updated).then(b.id.cmp(&a.id)));
        out
    }

    /// Lädt einen gespeicherten Auftrag in den Speicher (falls nötig). Lief er beim Schliessen, ist er danach unterbrochen.
    pub fn ai_open_task(&mut self, id: u64) -> Result<u64, String> {
        if self.session_index(id).is_some() {
            return Ok(id);
        }
        let key = self.task_key();
        let path = self.task_dir(key.as_deref()).map(|d| d.join(format!("{id}.json"))).ok_or("Aufträge werden hier nicht gespeichert.")?;
        let text = std::fs::read_to_string(&path).map_err(|_| "Den Auftrag gibt es nicht mehr.".to_string())?;
        let f: TaskFile = serde_json::from_str(&text).map_err(|e| format!("Der Auftrag ist beschädigt und lässt sich nicht lesen ({e})."))?;
        let agent = self.ai.agents.get(f.agent).cloned().ok_or("Der Agent dieses Auftrags wurde gelöscht.")?;
        let title = self.session.as_ref().map(|s| s.title()).unwrap_or_default();
        let mut f_interrupted = false;
        let mut s = ChatSession::new(f.id, &agent, key.clone(), if f.project_title.is_empty() { title } else { f.project_title.clone() });
        s.title = f.title;
        s.pinned = f.pinned;
        s.created = f.created;
        s.updated = f.updated;
        s.msgs = f
            .msgs
            .into_iter()
            .map(|m| Msg {
                who: match m.who.as_str() {
                    "du" => Who::User,
                    "agent" => Who::Agent,
                    _ => Who::System,
                },
                text: m.text,
                items: m.items.into_iter().map(|(warn, text)| Item { warn, text }).collect(),
                at: Duration::from_millis(m.at_ms),
                files: m.files,
                sources: m.sources,
            })
            .collect();
        s.conversation = f.conversation;
        s.plan = f.plan;
        s.tokens = f.tokens;
        s.cost = f.cost;
        s.cost_unknown = f.cost_unknown;
        s.choice = f.choice;
        s.ctx_page = f.ctx_page;
        s.sys_page = f.sys_page;
        s.brief = f.brief;
        s.used_model = f.used_model;
        s.mode = f.mode;
        s.held = f.held;
        s.queue = f.queue;
        s.limit = f.limit;
        s.plan_pages = f.plan_pages;
        s.plan_pages.resize(s.plan.len(), None);
        s.card = f.card;
        s.parent = f.parent;
        s.area = f.area;
        // auf Laufendes wartete er (Unteraufträge, Schreibrecht): das gibt es nach dem Neustart nicht mehr
        if Workspace::settle_after_restart(&mut s) {
            f_interrupted = true;
        }
        s.status = match Status::from_key(&f.status) {
            _ if f_interrupted => Status::Interrupted,
            // eine offene Karte (Rückfrage, Plan, Kostengrenze) gilt auch nach dem Neustart: das Gespräch wartet nur auf die Antwort
            _ if s.card.is_some() => Status::Waiting,
            // eine Anfrage oder ein Vorschlag von damals gibt es nicht mehr
            Status::Running | Status::Waiting | Status::Interrupted => Status::Interrupted,
            st => st,
        };
        if s.status == Status::Interrupted && !s.msgs.last().is_some_and(|m| m.who == Who::System && m.text.starts_with("Unterbrochen")) {
            s.msgs.push(Msg {
                who: Who::System,
                text: "Unterbrochen: kloxy.ai wurde geschlossen, während der Auftrag lief. Ein Vorschlag von damals ist nicht mehr im Blatt. „Fortsetzen“ arbeitet weiter.".into(),
                items: vec![],
                at: Duration::ZERO,
                files: vec![],
                sources: vec![],
            });
        }
        if f.web {
            s.web = self.ai_access(&agent).ok().map(|a| self.ai.config.web.tools(a.provider.kind.has_web()));
        }
        self.ai.next_session_id = self.ai.next_session_id.max(id + 1);
        // so wie geladen gilt er als gespeichert
        self.ai.saved_fp.insert(id, fingerprint(&s));
        self.ai.sessions.push(s);
        self.ai.bump();
        Ok(id)
    }

    /// Der Auftrag, den die Spalte für `agent_id` zeigt: der zuletzt benutzte dieses Agenten im Projekt (wie früher seine
    /// eine Sitzung); gibt es keinen, ein neuer.
    pub fn ai_session_for(&mut self, agent_id: u64) -> Option<u64> {
        self.ai.agents.get(agent_id)?;
        let latest = self.ai_tasks().into_iter().find(|t| t.agent == agent_id && t.parent.is_none()).map(|t| t.id);
        if let Some(id) = latest {
            if self.ai_open_task(id).is_ok() {
                return Some(id);
            }
        }
        if let Some(s) = self.ai.sessions.iter().find(|s| s.agent == agent_id && s.project == self.task_key() && s.worker.is_none() && s.parent.is_none()) {
            return Some(s.id);
        }
        self.ai_new_task(agent_id)
    }

    /// Neuer Auftrag für `agent_id`. Ist der jüngste Auftrag dieses Agenten noch leer, ist er es (keine leeren Stapel).
    pub fn ai_new_task(&mut self, agent_id: u64) -> Option<u64> {
        let agent = self.ai.agents.get(agent_id)?.clone();
        let key = self.task_key();
        if let Some(s) = self
            .ai
            .sessions
            .iter()
            .find(|s| s.agent == agent_id && s.project == key && s.worker.is_none() && s.parent.is_none() && s.msgs.is_empty() && s.conversation.is_empty() && s.pending.is_none())
        {
            return Some(s.id);
        }
        let id = self.new_task_id();
        let title = self.session.as_ref().map(|s| s.title()).unwrap_or_default();
        self.ai.sessions.push(ChatSession::new(id, &agent, key, title));
        self.ai.bump();
        Some(id)
    }

    /// Titel eines Auftrags ändern.
    pub fn ai_task_rename(&mut self, id: u64, title: &str) -> Result<(), String> {
        let t: String = title.trim().chars().take(80).collect();
        if t.is_empty() {
            return Err("Der Titel darf nicht leer sein.".into());
        }
        self.ai_open_task(id)?;
        let i = self.session_index(id).ok_or("Den Auftrag gibt es nicht mehr.")?;
        self.ai.sessions[i].title = t;
        self.ai.bump();
        Ok(())
    }

    /// Auftrag oben anheften oder lösen.
    pub fn ai_task_pin(&mut self, id: u64, pinned: bool) -> Result<(), String> {
        self.ai_open_task(id)?;
        let i = self.session_index(id).ok_or("Den Auftrag gibt es nicht mehr.")?;
        self.ai.sessions[i].pinned = pinned;
        self.ai.bump();
        Ok(())
    }

    /// Löscht einen Auftrag samt Datei. Nicht, solange er arbeitet oder sein Vorschlag offen ist.
    pub fn ai_task_delete(&mut self, id: u64) -> Result<(), String> {
        if let Some(i) = self.session_index(id) {
            let s = &self.ai.sessions[i];
            if s.pending.is_some() || s.status == Status::Running {
                return Err("Der Auftrag arbeitet gerade. Erst stoppen.".into());
            }
            if self.ai.proposal.as_ref().is_some_and(|p| p.session_id == id) {
                return Err("Sein Vorschlag ist noch offen. Erst übernehmen oder verwerfen.".into());
            }
            self.ai.sessions.remove(i);
        }
        let key = self.task_key();
        let folder = project_folder(key.as_deref());
        let before = self.task_index(key.as_deref()).len();
        self.task_index(key.as_deref()).retain(|t| t.id != id);
        if self.task_index(key.as_deref()).len() != before {
            self.ai.index_dirty.insert(folder);
        }
        self.ai.saved_fp.remove(&id);
        if let Some(d) = self.task_dir(key.as_deref()) {
            let _ = std::fs::remove_file(d.join(format!("{id}.json")));
        }
        self.ai.bump();
        Ok(())
    }

    /// Speichert, was sich seit dem letzten Mal geändert hat. Leere, nie benutzte Aufträge werden nicht gespeichert.
    /// Liefert Fehlertexte (die KI arbeitet trotzdem weiter).
    pub fn ai_persist(&mut self) -> Vec<String> {
        let Some(root) = self.ai.tasks_dir.clone() else { return Vec::new() };
        let mut errors = Vec::new();
        let mut changed: Vec<(String, TaskSummary)> = Vec::new();
        for s in self.ai.sessions.iter().filter(|s| s.worker.is_none()) {
            let fp = fingerprint(s);
            let known = self.ai.saved_fp.get(&s.id).copied();
            if known == Some(fp) || (known.is_none() && s.msgs.is_empty() && s.conversation.is_empty()) {
                continue;
            }
            let folder = project_folder(s.project.as_deref());
            let file = root.join(&folder).join(format!("{}.json", s.id));
            match serde_json::to_string(&to_file(s)).map_err(|e| e.to_string()).and_then(|t| write_atomic(&file, &t)) {
                Ok(()) => {
                    self.ai.saved_fp.insert(s.id, fp);
                    changed.push((folder, summary_of(s)));
                }
                Err(e) => errors.push(format!("Auftrag „{}“ nicht gespeichert: {e}", s.title)),
            }
        }
        for (folder, sum) in changed {
            // Index des Projekts laden (falls noch nicht) und die Zeile ersetzen
            if !self.ai.task_index.contains_key(&folder) {
                let list = std::fs::read_to_string(root.join(&folder).join("index.json")).ok().and_then(|t| serde_json::from_str::<IndexFile>(&t).ok()).map(|f| f.tasks).unwrap_or_default();
                self.ai.task_index.insert(folder.clone(), list);
            }
            let list = self.ai.task_index.get_mut(&folder).expect("eben geladen");
            match list.iter_mut().find(|t| t.id == sum.id) {
                Some(t) => *t = sum,
                None => list.push(sum),
            }
            self.ai.index_dirty.insert(folder);
        }
        for folder in std::mem::take(&mut self.ai.index_dirty) {
            let tasks = self.ai.task_index.get(&folder).cloned().unwrap_or_default();
            let text = serde_json::to_string_pretty(&IndexFile { format: FORMAT, tasks }).unwrap_or_default();
            if let Err(e) = write_atomic(&root.join(&folder).join("index.json"), &text) {
                errors.push(format!("Liste der Aufträge nicht gespeichert: {e}"));
                self.ai.index_dirty.insert(folder);
            }
        }
        errors.extend(self.persist_day());
        errors
    }

    /// „Speichern unter“: die Aufträge des Projekts ziehen in den Ordner des neuen Pfads um.
    pub(crate) fn tasks_follow_project(&mut self, old: &str, new: &str) {
        let (from, to) = (project_folder(Some(old)), project_folder(Some(new)));
        if from == to {
            return;
        }
        if let Some(root) = self.ai.tasks_dir.clone() {
            if root.join(&from).is_dir() && !root.join(&to).exists() {
                let _ = std::fs::rename(root.join(&from), root.join(&to));
            }
        }
        if let Some(list) = self.ai.task_index.remove(&from) {
            self.ai.task_index.insert(to.clone(), list);
            self.ai.index_dirty.insert(to);
        }
        // die Dateien tragen den alten Pfad: beim nächsten Speichern neu schreiben
        let ids: Vec<u64> = self.ai.sessions.iter().filter(|s| s.project.as_deref() == Some(new)).map(|s| s.id).collect();
        for id in ids {
            self.ai.saved_fp.remove(&id);
        }
    }
}
