//! Tasks: sessions stay until the user deletes them, also across a restart.
//!
//! Stored only locally: `%APPDATA%\kloxy\auftraege\<project folder>\` with `index.json` (what the list needs) and
//! `<id>.json` per task (history, conversation for the model, plan, cost, choice); never in the `.ewf` folder. A task is
//! written only when its fingerprint changed; the list is read from the index, a task only when it is opened.

use crate::agents::{ChatSession, Source, Status, Who};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// Version der Auftragsdateien.
pub const FORMAT: u32 = 1;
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
pub struct IndexFile {
    pub format: u32,
    pub tasks: Vec<TaskSummary>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MsgRec {
    pub who: String,
    pub text: String,
    pub items: Vec<(bool, String)>,
    pub at_ms: u64,
    pub files: Vec<String>,
    pub sources: Vec<Source>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TaskFile {
    pub format: u32,
    pub id: u64,
    pub agent: u64,
    pub project: Option<String>,
    pub project_title: String,
    pub title: String,
    pub status: String,
    pub pinned: bool,
    pub created: u64,
    pub updated: u64,
    pub msgs: Vec<MsgRec>,
    pub conversation: Vec<kxai::Message>,
    pub plan: Vec<(String, bool)>,
    pub tokens: (u64, u64),
    pub cost: f64,
    pub cost_unknown: bool,
    pub choice: crate::chat::ChatChoice,
    pub ctx_page: i64,
    pub sys_page: i64,
    /// das Gespräch lief mit Internet (die Werkzeugliste muss beim Fortsetzen gleich bleiben)
    pub web: bool,
    pub used_model: String,
    pub mode: crate::flow::Mode,
    pub card: Option<crate::flow::Card>,
    pub held: Vec<kxai::Part>,
    pub queue: Vec<String>,
    pub limit: f64,
    pub plan_pages: Vec<Option<i64>>,
    pub parent: Option<u64>,
    pub area: Option<[f64; 4]>,
    /// Auftragsmappe im Systemprompt (fest je Gespräch, sonst greift der Zwischenspeicher des Anbieters nicht)
    pub brief: String,
    pub intent: Option<crate::intent::Intent>,
    pub draft: crate::effort::DraftHistory,
    pub signal_choices: Vec<crate::evidence::Choice>,
    pub selected_example: Option<String>,
    pub repair_revision: Option<String>,
    pub repair_attempts: std::collections::BTreeSet<String>,
    /// requested items and what became of them
    pub requests: crate::requests::Requests,
}

/// Wurzel der Ablage im Benutzerprofil; `None` ohne APPDATA.
pub fn tasks_root() -> Option<PathBuf> {
    kxsdk::api::files::user_dir().map(|d| d.join("auftraege"))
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

pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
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
pub fn fingerprint(s: &ChatSession) -> u64 {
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
    s.draft.hash(&mut h);
    serde_json::to_vec(&s.signal_choices).ok().hash(&mut h);
    s.selected_example.hash(&mut h);
    s.repair_revision.hash(&mut h);
    s.repair_attempts.hash(&mut h);
    if let Some(intent) = &s.intent {
        serde_json::to_vec(intent).ok().hash(&mut h);
    }
    s.pinned.hash(&mut h);
    s.cost.to_bits().hash(&mut h);
    s.plan.hash(&mut h);
    format!("{:?}", s.choice).hash(&mut h);
    s.ctx_page.hash(&mut h);
    s.mode.key().hash(&mut h);
    format!("{:?}", s.card).hash(&mut h);
    s.queue.hash(&mut h);
    s.limit.to_bits().hash(&mut h);
    serde_json::to_string(&s.requests).unwrap_or_default().hash(&mut h);
    h.finish()
}

pub fn summary_of(s: &ChatSession) -> TaskSummary {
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

pub fn to_file(s: &ChatSession) -> TaskFile {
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
        intent: s.intent.clone(),
        draft: s.draft.clone(),
        signal_choices: s.signal_choices.clone(),
        selected_example: s.selected_example.clone(),
        repair_revision: s.repair_revision.clone(),
        repair_attempts: s.repair_attempts.clone(),
        web: s.web.as_ref().is_some_and(|w| w.any()),
        used_model: s.used_model.clone(),
        mode: s.mode,
        card: s.card.clone(),
        held: s.held.clone(),
        queue: s.queue.clone(),
        limit: s.limit,
        plan_pages: s.plan_pages.clone(),
        requests: s.requests.clone(),
        parent: s.parent,
        area: s.area,
    }
}
