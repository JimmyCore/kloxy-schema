//! State picture of the AI for the UI: agents, sessions with messages, open proposal.

use crate::workspace::Workspace;
use kxagents::agents::{Status, Who};
use kxagents::pointer::PointerInfo;
use serde::Serialize;

#[derive(Serialize)]
pub struct AgentInfo {
    pub id: u64,
    pub name: String,
    pub desc: String,
    /// may change: draw or tag (else only read/check); determines the selectable modes
    pub draw: bool,
    /// dispatcher: conversation partner that distributes tasks (voice mode talks to it)
    pub dispatch: bool,
    /// "Provider / model" or "nicht eingerichtet"
    pub model: String,
    /// error text if the agent cannot start (e.g. no key)
    pub problem: Option<String>,
}

#[derive(Serialize)]
pub struct ItemInfo {
    pub warn: bool,
    pub text: String,
}

#[derive(Serialize)]
pub struct MsgInfo {
    /// "du", "agent" or "system"
    pub who: &'static str,
    pub text: String,
    pub items: Vec<ItemInfo>,
    /// attached files ("Name (Grösse)")
    pub files: Vec<String>,
    /// sources of the answer (web search)
    pub sources: Vec<kxagents::agents::Source>,
}

#[derive(Serialize)]
pub struct SessionInfo {
    pub planning: Option<serde_json::Value>,
    pub overridden: bool,
    pub id: u64,
    pub agent: u64,
    pub title: String,
    /// "bereit", "arbeitet", "wartet" (for approval) or "fertig"
    pub status: &'static str,
    pub msgs: Vec<MsgInfo>,
    /// text that is arriving right now (stream)
    pub live: String,
    pub tokens: (u64, u64),
    pub cost: f64,
    pub cost_unknown: bool,
    pub model: String,
    /// files that go with the next message (chips above the input)
    pub files: Vec<kxagents::chat::FileInfo>,
    /// "Provider / model" the next request goes with (agent, overridden by the choice in the chat)
    pub effective: String,
    /// the user changed model, thinking level or internet for this session
    pub changed: bool,
    pub pinned: bool,
    /// seconds since 1970
    pub created: u64,
    pub updated: u64,
    /// mode: `fragen`, `planen`, `freigabe`, `automatisch`
    pub mode: &'static str,
    /// open card (question, plan for approval, cost limit)
    pub card: Option<kxagents::flow::Card>,
    /// queued messages
    pub queue: Vec<String>,
    /// cost limit in dollars (0 = none)
    pub limit: f64,
    /// pinned plan
    pub plan: Vec<PlanStepInfo>,
    /// subtask of this task
    pub parent: Option<u64>,
    /// area of a subtask [x0, y0, x1, y1]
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
    pub revision: String,
    pub findings: Vec<super::evidence::Finding>,
    pub session: u64,
    pub agent: String,
    pub page: i64,
    pub settings: Vec<kxsdk::api::settings::Proposal>,
    pub new_objects: usize,
    pub removed: usize,
    pub modified: usize,
    /// what the AI newly set on `page` (draw green), as handles; new things of the user beside it do not belong to it
    pub new: Vec<u64>,
}

#[derive(Serialize)]
pub struct AiSnapshot {
    pub rev: u64,
    pub agents: Vec<AgentInfo>,
    pub sessions: Vec<SessionInfo>,
    /// list "Aufträge" of the open project (loaded and saved), newest first
    pub tasks: Vec<kxagents::tasks::TaskSummary>,
    /// day total and daily limit over all tasks
    pub day: kxagents::day::DayInfo,
    /// setting "Benachrichtigen, wenn ein Auftrag fertig ist oder etwas braucht"
    pub notify: bool,
    pub proposal: Option<ProposalInfo>,
    /// sheets that changed since the last query
    pub changed: Vec<i64>,
    /// pointers of the agents that are working (or just finished)
    pub pointers: Vec<kxagents::pointer::PointerInfo>,
    pub gen: u64,
    pub flags: crate::workspace::Flags,
    /// messages of the dispatcher for the running realtime conversation (taken once)
    pub voice_notes: Vec<String>,
    /// sheet the dispatcher wants to show (taken once)
    pub goto: Option<i64>,
    /// the sheet list has changed (new, copied, deleted): reload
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
        let key = self.doc.project_path().map(|p| p.to_string_lossy().to_string());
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
            .enumerate()
            .map(|(i, s)| SessionInfo {
                planning: self.planning_card(i),
                id: s.id,
                agent: s.agent,
                title: s.title.clone(),
                overridden: s.draft.overridden(),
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
        if let Some(i) = self.doc.proposal.current.as_ref().and_then(|p| self.session_index(p.session_id)) {
            if self.ai.sessions[i].draft.needs_display() {
                let ok = self.gate_state().is_ok();
                self.ai.sessions[i].draft.display(ok);
            }
        }
        let findings = self
            .doc
            .proposal
            .current
            .as_ref()
            .map(|p| p.session_id)
            .filter(|id| self.ai.sessions.iter().any(|s| s.id == *id && s.status != Status::Running && s.intent.is_some()))
            .map(|task| self.reviewed_evidence(task))
            .unwrap_or_default();
        let proposal = self.doc.proposal.current.as_ref().map(|p| {
            let c = self.doc.proposal_count(p);
            ProposalInfo {
                revision: self.repair_revision(p.session_id),
                findings,
                session: p.session_id,
                agent: p.agent.clone(),
                page: p.page,
                settings: p.settings.values().cloned().collect(),
                new_objects: c.added,
                removed: c.removed,
                modified: c.changed,
                new: self.doc.proposal_new_ids(p, p.page).into_iter().map(kxmodel::handle).collect(),
            }
        });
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
                    color: (s.agent as usize) % kxagents::pointer::COLORS,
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
            notify: crate::base::settings::TASKS_NOTIFY.value(),
            proposal,
            changed,
            pointers,
            gen: self.doc.gen,
            flags: self.flags(),
            voice_notes: std::mem::take(&mut self.ai.voice_notes),
            goto: self.ai.goto.take(),
            pages: std::mem::take(&mut self.ai.pages_dirty),
        }
    }
}
