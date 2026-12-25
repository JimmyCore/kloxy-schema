//! A chat session: one task of the user in one project, with its history and the live answer.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Ready,
    Running,
    /// proposal waits for the user to accept
    Waiting,
    Done,
    /// was running or waiting when kloxy.ai was closed; "Fortsetzen" goes on
    Interrupted,
}

impl Status {
    /// Short name for the UI (as in the state diagram).
    pub fn label_key(self) -> &'static str {
        match self {
            Status::Ready => "bereit",
            Status::Running => "arbeitet",
            Status::Waiting => "wartet",
            Status::Done => "fertig",
            Status::Interrupted => "unterbrochen",
        }
    }

    /// From the short name (saved tasks).
    pub fn from_key(k: &str) -> Status {
        match k {
            "arbeitet" => Status::Running,
            "wartet" => Status::Waiting,
            "fertig" => Status::Done,
            "unterbrochen" => Status::Interrupted,
            _ => Status::Ready,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Status::Ready => "bereit",
            Status::Running => "arbeitet",
            Status::Waiting => "wartet auf Freigabe",
            Status::Done => "fertig",
            Status::Interrupted => "unterbrochen",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    User,
    Agent,
    System,
}

/// One finding line below a message (e.g. a result of the checker).
#[derive(Clone, Debug)]
pub struct Item {
    pub warn: bool,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Msg {
    pub who: Who,
    pub text: String,
    pub items: Vec<Item>,
    /// time since the session started
    pub at: Duration,
    /// attached files (name and size, for the bubble)
    pub files: Vec<String>,
    /// sources of the answer (pages the provider relies on in a web search)
    pub sources: Vec<Source>,
}

/// A source below an answer: title and address.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Source {
    pub title: String,
    pub url: String,
}

/// A helper session: draws one part of its agent's task at the same time as others (ai::parallel).
#[derive(Clone, Debug)]
pub struct Worker {
    /// session of the agent that delegated
    pub lead: u64,
    /// the only area it may draw in: [x0, y0, x1, y1]
    pub area: [f64; 4],
    /// number among the helpers of the job (cursor colour)
    pub index: usize,
    pub lead_name: String,
}

pub struct ChatSession {
    pub id: u64,
    pub agent: u64,
    /// project path (key) the session belongs to
    pub project: Option<String>,
    pub project_title: String,
    pub title: String,
    pub status: Status,
    pub msgs: Vec<Msg>,
    pub input: String,
    /// files attached to the next message (shown as chips above the input)
    pub files: Vec<kxai::Attachment>,
    /// Internet access of this conversation, fixed at its start (the tool list must
    /// stay the same for the whole conversation)
    pub web: Option<kxai::WebTools>,
    /// page named in the system prompt (fixed per conversation, like the tools)
    pub sys_page: i64,
    /// task folder (page layout, building blocks) in the system prompt, fixed at the start of the conversation (`brief.rs`)
    pub brief: String,
    pub intent: Option<crate::intent::Intent>,
    pub draft: crate::effort::DraftHistory,
    pub signal_choices: Vec<crate::evidence::Choice>,
    /// Last scoped drawing request successfully previewed in this conversation.
    pub drawing_preview: Option<String>,
    pub selected_example: Option<String>,
    pub repair_revision: Option<String>,
    pub repair_attempts: std::collections::BTreeSet<String>,
    /// what the provider's own tools do right now ("Websuche: …")
    pub live_activity: String,
    pub started: Instant,
    pub done_at: Option<Instant>,
    /// conversation as sent to the model (provider neutral; answers unchanged)
    pub conversation: Vec<kxai::Message>,
    pub last_budget: crate::budget::Budget,
    /// request in flight
    pub pending: Option<std::sync::mpsc::Receiver<kxai::Outcome>>,
    /// text fragments of the running request (only when streaming)
    pub stream_rx: Option<std::sync::mpsc::Receiver<kxai::Delta>>,
    /// text of the running answer received so far; grows in the history as a message of the agent
    pub live: String,
    /// time of the first fragment (timestamp of the live message)
    pub live_at: Duration,
    /// the model is thinking (a thinking fragment arrived, no text yet)
    pub live_thinking: bool,
    /// "Anbieter / Modell" of the last request (shown in the chat)
    pub used_model: String,
    /// provider and model of the request in flight (for the cost estimate)
    pub pending_access: Option<(kxai::ProviderConfig, String)>,
    /// API rounds of the current task (limits runaway tool loops)
    pub rounds: u32,
    /// page the task was started on; draw tools work on it
    pub ctx_page: i64,
    /// total tokens (input, output) of this session
    pub tokens: (u64, u64),
    /// of the input tokens, those read from the provider's cache
    pub tokens_cached: u64,
    /// estimated cost of this session in USD
    pub cost: f64,
    /// at least one request had no known price (cost is a lower bound)
    pub cost_unknown: bool,
    /// helper of a parallel task (None = an ordinary session)
    pub worker: Option<Worker>,
    /// may hand parts to parallel helpers (`delegate`); fixed at the start of the conversation
    pub may_delegate: bool,
    /// the plan the agent wrote with `make_plan`: (step, done)
    pub plan: Vec<(String, bool)>,
    /// where the agent worked last (agent pointer)
    pub pointer: crate::pointer::Pointer,
    /// the user's choice for this session: model, effort, internet (overrides the agent, stays on reset)
    pub choice: crate::chat::ChatChoice,
    /// created and last changed (seconds since 1970), for the task list
    pub created: u64,
    pub updated: u64,
    /// pinned at the top of the list
    pub pinned: bool,
    /// mode: ask, plan, with approval, automatic
    pub mode: crate::flow::Mode,
    /// open card that holds the task (question, plan, cost limit)
    pub card: Option<crate::flow::Card>,
    /// results of other tools of the same round that go back with the answer to the card
    pub held: Vec<kxai::Part>,
    /// queued messages that go out after the running work
    pub queue: Vec<String>,
    /// cost limit in dollars (0 = none)
    pub limit: f64,
    /// page per plan step (as long as `plan`)
    pub plan_pages: Vec<Option<i64>>,
    /// subtask of this task; it writes into its proposal
    pub parent: Option<u64>,
    /// area [x0, y0, x1, y1] in which a subtask may only add; `None` = no restriction
    pub area: Option<[f64; 4]>,
    /// started by the dispatcher (its conversation task); it gets reports (`dispatch.rs`, not saved)
    pub origin: Option<u64>,
    /// what the task was asked to place and what became of each item
    pub requests: crate::requests::Requests,
    /// state last reported to the dispatcher ("fertig", "braucht den Nutzer: …")
    pub told: String,
}

/// How a new task starts: mode and cost limit from the user's settings.
#[derive(Clone, Copy, Debug, Default)]
pub struct TaskDefaults {
    pub mode: crate::flow::Mode,
    /// dollars, 0 = no limit
    pub cost_limit: f64,
}

/// Now in seconds since 1970.
pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl ChatSession {
    pub fn new(id: u64, agent: &Agent, project: Option<String>, project_title: String, start: TaskDefaults) -> Self {
        ChatSession {
            id,
            agent: agent.id,
            project,
            project_title,
            title: agent.name.clone(),
            status: Status::Ready,
            msgs: Vec::new(),
            input: String::new(),
            files: Vec::new(),
            web: None,
            sys_page: 0,
            brief: String::new(),
            intent: None,
            draft: Default::default(),
            signal_choices: Vec::new(),
            drawing_preview: None,
            selected_example: None,
            repair_revision: None,
            repair_attempts: Default::default(),
            live_activity: String::new(),
            started: Instant::now(),
            done_at: None,
            conversation: Vec::new(),
            last_budget: Default::default(),
            pending: None,
            stream_rx: None,
            live: String::new(),
            live_at: Duration::ZERO,
            live_thinking: false,
            used_model: String::new(),
            pending_access: None,
            rounds: 0,
            ctx_page: 0,
            tokens: (0, 0),
            tokens_cached: 0,
            cost: 0.0,
            cost_unknown: false,
            worker: None,
            may_delegate: false,
            plan: Vec::new(),
            pointer: Default::default(),
            choice: Default::default(),
            created: now_secs(),
            updated: now_secs(),
            pinned: false,
            mode: {
                let m = start.mode;
                // an agent without the right to draw starts in ask mode
                if m.draws() && !(agent.perms.draw || agent.perms.tag) {
                    crate::flow::Mode::Ask
                } else {
                    m
                }
            },
            card: None,
            held: Vec::new(),
            queue: Vec::new(),
            limit: start.cost_limit,
            plan_pages: Vec::new(),
            parent: None,
            area: None,
            origin: None,
            requests: Default::default(),
            told: String::new(),
        }
    }

    pub fn push(&mut self, who: Who, text: impl Into<String>, items: Vec<Item>) {
        if matches!(who, Who::User) {
            self.drawing_preview = None;
        }
        self.msgs.push(Msg { who, text: text.into(), items, at: self.started.elapsed(), files: Vec::new(), sources: Vec::new() });
        self.updated = now_secs();
    }

    /// Answer of the agent with the sources the provider relied on.
    pub fn push_cited(&mut self, text: impl Into<String>, items: Vec<Item>, sources: Vec<Source>) {
        self.push(Who::Agent, text, items);
        if let Some(m) = self.msgs.last_mut() {
            m.sources = sources;
        }
    }

    /// Ends the running answer: fragment channel and live text go.
    pub fn clear_live(&mut self) {
        self.stream_rx = None;
        self.live.clear();
        self.live_thinking = false;
        self.live_activity.clear();
    }

    /// Fetches fragments of the running answer; returns whether something changed.
    pub fn drain_stream(&mut self) -> bool {
        let Some(rx) = &self.stream_rx else { return false };
        let mut changed = false;
        while let Ok(d) = rx.try_recv() {
            changed = true;
            match d {
                kxai::Delta::Text(t) => {
                    if self.live.is_empty() && !t.trim().is_empty() {
                        self.live_at = self.started.elapsed();
                    }
                    self.live.push_str(&t);
                    self.live_thinking = false;
                }
                kxai::Delta::Thinking(_) => self.live_thinking = true,
                kxai::Delta::Activity(a) => self.live_activity = a,
            }
        }
        changed
    }

    /// Clears history and state; the agent itself stays.
    pub fn reset(&mut self, agent_name: &str) {
        self.drawing_preview = None;
        self.msgs.clear();
        self.input.clear();
        self.files.clear();
        self.web = None;
        self.status = Status::Ready;
        self.done_at = None;
        self.title = agent_name.to_string();
        self.started = Instant::now();
        self.conversation.clear();
        self.last_budget = Default::default();
        self.pending = None;
        self.clear_live();
        self.pending_access = None;
        self.rounds = 0;
        self.tokens = (0, 0);
        self.cost = 0.0;
        self.cost_unknown = false;
        self.pointer = Default::default();
        self.card = None;
        self.held.clear();
        self.queue.clear();
        self.plan.clear();
        self.plan_pages.clear();
    }
}
