//! Zustandsbild der KI für die Oberfläche: Agenten, Sitzungen mit Nachrichten, offener Vorschlag.

use super::agents::{Status, Who};
use super::pointer::PointerInfo;
use crate::workspace::Workspace;
use serde::Serialize;

#[derive(Serialize)]
pub struct AgentInfo {
    pub id: u64,
    pub name: String,
    pub desc: String,
    /// darf ändern: zeichnen oder Kennzeichen (sonst nur lesen/prüfen); bestimmt die wählbaren Modi
    pub draw: bool,
    /// Zentrale: Gesprächspartner, der Aufträge verteilt (Sprachmodus spricht mit ihr)
    pub dispatch: bool,
    /// „Anbieter / Modell“ oder „nicht eingerichtet“
    pub model: String,
    /// Fehlertext, wenn der Agent nicht starten kann (z. B. kein Schlüssel)
    pub problem: Option<String>,
}

#[derive(Serialize)]
pub struct ItemInfo {
    pub warn: bool,
    pub text: String,
}

#[derive(Serialize)]
pub struct MsgInfo {
    /// "du", "agent" oder "system"
    pub who: &'static str,
    pub text: String,
    pub items: Vec<ItemInfo>,
    /// angehängte Dateien („Name (Grösse)“)
    pub files: Vec<String>,
    /// Quellen der Antwort (Websuche)
    pub sources: Vec<super::agents::Source>,
}

#[derive(Serialize)]
pub struct SessionInfo {
    pub id: u64,
    pub agent: u64,
    pub title: String,
    /// "bereit", "arbeitet", "wartet" (auf Freigabe) oder "fertig"
    pub status: &'static str,
    pub msgs: Vec<MsgInfo>,
    /// Text, der gerade ankommt (Strom)
    pub live: String,
    pub tokens: (u64, u64),
    pub cost: f64,
    pub cost_unknown: bool,
    pub model: String,
    /// Dateien, die mit der nächsten Nachricht gehen (Chips über der Eingabe)
    pub files: Vec<super::chat::FileInfo>,
    /// „Anbieter / Modell“, mit dem die nächste Anfrage geht (Agent, übersteuert durch die Wahl im Chat)
    pub effective: String,
    /// der Nutzer hat Modell, Denkstufe oder Internet für diese Sitzung geändert
    pub changed: bool,
    pub pinned: bool,
    /// Sekunden seit 1970
    pub created: u64,
    pub updated: u64,
    /// Modus: `fragen`, `planen`, `freigabe`, `automatisch`
    pub mode: &'static str,
    /// offene Karte (Rückfrage, Plan zur Freigabe, Kostengrenze)
    pub card: Option<super::flow::Card>,
    /// vorgemerkte Nachrichten
    pub queue: Vec<String>,
    /// Kostengrenze in Dollar (0 = keine)
    pub limit: f64,
    /// angehefteter Plan
    pub plan: Vec<PlanStepInfo>,
    /// Unterauftrag von diesem Auftrag
    pub parent: Option<u64>,
    /// Bereich eines Unterauftrags [x0, y0, x1, y1]
    pub area: Option<[f64; 4]>,
}

#[derive(Serialize)]
pub struct PlanStepInfo {
    pub text: String,
    pub done: bool,
    pub page: Option<i64>,
}

#[derive(Serialize)]
pub struct ProposalInfo {
    pub session: u64,
    pub agent: String,
    pub page: i64,
    pub new_objects: usize,
    pub removed: usize,
    pub modified: usize,
    /// ab dieser Kennung ist auf `page` alles neu (grün zeichnen): neue Objekte haben höhere Kennungen als alle alten
    pub new_from: u64,
}

#[derive(Serialize)]
pub struct AiSnapshot {
    pub rev: u64,
    pub agents: Vec<AgentInfo>,
    pub sessions: Vec<SessionInfo>,
    /// Liste „Aufträge“ des geöffneten Projekts (geladene und gespeicherte), neueste zuerst
    pub tasks: Vec<super::tasks::TaskSummary>,
    /// Tagessumme und Tagesgrenze über alle Aufträge (K4)
    pub day: super::day::DayInfo,
    /// Einstellung „Benachrichtigen, wenn ein Auftrag fertig ist oder etwas braucht“
    pub notify: bool,
    pub proposal: Option<ProposalInfo>,
    /// Blätter, die sich seit der letzten Abfrage geändert haben
    pub changed: Vec<i64>,
    /// Zeiger der Agenten, die gerade arbeiten (oder eben fertig sind)
    pub pointers: Vec<super::pointer::PointerInfo>,
    pub gen: u64,
    pub flags: crate::workspace::Flags,
    /// Meldungen der Zentrale für das laufende Echtzeit-Gespräch (einmal abgeholt)
    pub voice_notes: Vec<String>,
    /// Blatt, das die Zentrale zeigen will (einmal abgeholt)
    pub goto: Option<i64>,
    /// die Blattliste hat sich geändert (neu, kopiert, gelöscht): neu laden
    pub pages: bool,
}

fn status_name(s: Status) -> &'static str {
    match s {
        Status::Ready => "bereit",
        Status::Running => "arbeitet",
        Status::Waiting => "wartet",
        Status::Done => "fertig",
        Status::Interrupted => "unterbrochen",
    }
}

impl Workspace {
    pub fn ai_snapshot(&mut self) -> AiSnapshot {
        let key = self.path.as_ref().map(|p| p.to_string_lossy().to_string());
        let agents = self
            .ai
            .agents
            .visible(key.as_deref())
            .into_iter()
            .map(|a| {
                let model = match self.ai.config.resolve(&a.provider, a.tier, &a.model) {
                    Ok(r) => format!("{} / {}", r.provider.name, r.model),
                    Err(_) => "nicht eingerichtet".into(),
                };
                let problem = if a.builtin.as_deref() == Some("check") { None } else { self.ai_access(a).err() };
                AgentInfo { id: a.id, name: a.name.clone(), desc: a.desc.clone(), draw: a.perms.draw || a.perms.tag, dispatch: a.perms.dispatch, model, problem }
            })
            .collect();
        let sessions = self
            .ai
            .sessions
            .iter()
            .map(|s| SessionInfo {
                id: s.id,
                agent: s.agent,
                title: s.title.clone(),
                status: status_name(s.status),
                msgs: s
                    .msgs
                    .iter()
                    .map(|m| MsgInfo {
                        who: match m.who {
                            Who::User => "du",
                            Who::Agent => "agent",
                            Who::System => "system",
                        },
                        text: m.text.clone(),
                        items: m.items.iter().map(|i| ItemInfo { warn: i.warn, text: i.text.clone() }).collect(),
                        files: m.files.clone(),
                        sources: m.sources.clone(),
                    })
                    .collect(),
                live: s.live.clone(),
                tokens: s.tokens,
                cost: s.cost,
                cost_unknown: s.cost_unknown,
                model: s.used_model.clone(),
                files: self.ai_file_infos(s),
                effective: self.ai_effective_label(s),
                changed: s.choice != Default::default(),
                pinned: s.pinned,
                created: s.created,
                updated: s.updated,
                mode: s.mode.key(),
                card: s.card.clone(),
                queue: s.queue.clone(),
                limit: s.limit,
                parent: s.parent,
                area: s.area,
                plan: s.plan.iter().enumerate().map(|(k, (t, d))| PlanStepInfo { text: t.clone(), done: *d, page: s.plan_pages.get(k).copied().flatten() }).collect(),
            })
            .collect();
        let proposal = match (&self.ai.proposal, &self.session) {
            (Some(p), Some(sess)) => Some(ProposalInfo {
                session: p.session_id,
                agent: p.agent.clone(),
                page: p.page,
                new_objects: p.new_objects(sess),
                removed: p.removed,
                modified: p.modified,
                new_from: new_from(sess, p.page, p.base_len),
            }),
            _ => None,
        };
        let pointers = self
            .ai
            .sessions
            .iter()
            .filter(|s| s.pointer.shown(s.status == Status::Running))
            .map(|s| {
                let agent = self.ai.agents.get(s.agent);
                PointerInfo {
                    session: s.id,
                    agent: s.agent,
                    name: agent.map(|a| a.name.clone()).unwrap_or_else(|| "Agent".into()),
                    color: (s.agent as usize) % super::pointer::COLORS,
                    active: s.status == Status::Running,
                    thinking: s.pending.is_some(),
                    steps: s.pointer.steps.iter().cloned().collect(),
                }
            })
            .collect();
        let changed: Vec<i64> = std::mem::take(&mut self.ai.changed_pages).into_iter().collect();
        let tasks = self.ai_tasks();
        let day = self.ai_day();
        AiSnapshot {
            rev: self.ai.rev,
            agents,
            sessions,
            tasks,
            day,
            notify: crate::base::settings::with(|x| x.tasks.notify),
            proposal,
            changed,
            pointers,
            gen: self.gen,
            flags: self.flags(),
            voice_notes: std::mem::take(&mut self.ai.voice_notes),
            goto: self.ai.goto.take(),
            pages: std::mem::take(&mut self.ai.pages_dirty),
        }
    }
}

/// Kleinste Kennung der Objekte ab Platz `base_len` (was der Vorschlag angefügt hat); `u64::MAX`, wenn nichts neu ist.
fn new_from(s: &msformat::session::Session, page: i64, base_len: usize) -> u64 {
    s.model(page).and_then(|m| m.order.iter().skip(base_len).min().copied()).map(msformat::model::handle).unwrap_or(u64::MAX)
}
