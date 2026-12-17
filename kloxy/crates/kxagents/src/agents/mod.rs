//! Agents (templates) and chat sessions (one task in one project).
//!
//! Agents are stored in the app data folder, never inside a `.ewf` project, so EWF never finds foreign files.
//! Sessions are the user's tasks: they stay until the user deletes them
//! and are stored in the app data folder too (`tasks.rs`).

use kxai::Tier;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

mod defaults;
mod manage;
mod session;

pub use defaults::*;
pub use manage::*;
pub use session::*;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Scope {
    /// available in every project
    Global,
    /// only in the project with this path
    Project(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Memory {
    /// formerly: clear the session after the task. Tasks now always stay; the value is only read.
    Reset,
    /// session stays until the user resets it
    Manual,
    /// keeps notes per project (reserved, behaves like Manual for now)
    Project,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Perms {
    pub read: bool,
    pub draw: bool,
    pub tag: bool,
    pub save: bool,
    /// internet: search the web and read pages/data sheets (when switched on in the settings)
    pub web: bool,
    /// hand subtasks to other agents (`run_agents`)
    pub delegate: bool,
    /// dispatcher: the conversation partner that hands tasks to the other agents (`dispatch.rs`); never draws itself
    pub dispatch: bool,
}

impl Perms {
    /// Only what both may: a subtask's rights under its lead's.
    pub fn and(self, o: Perms) -> Perms {
        Perms {
            read: self.read && o.read,
            draw: self.draw && o.draw,
            tag: self.tag && o.tag,
            save: self.save && o.save,
            web: self.web && o.web,
            delegate: self.delegate && o.delegate,
            dispatch: self.dispatch && o.dispatch,
        }
    }
}

impl Default for Perms {
    fn default() -> Self {
        Perms { read: true, draw: false, tag: false, save: false, web: true, delegate: false, dispatch: false }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Agent {
    pub id: u64,
    pub name: String,
    pub desc: String,
    /// "when to use": one sentence for the lead on what it takes this agent for
    pub when: String,
    pub prompt: String,
    pub scope: Scope,
    pub memory: Memory,
    /// formerly: minutes until automatic clearing (no effect now, kept for old saved states)
    pub reset_min: u32,
    pub perms: Perms,
    pub max_sessions: u32,
    /// built-in function that works without an AI backend ("check")
    pub builtin: Option<String>,
    /// model class (fast/balanced/strong); None = strong. The provider
    /// maps each class to a model (Einstellungen › KI).
    pub tier: Option<Tier>,
    /// fixed provider (id from `AiConfig`); empty = default provider
    pub provider: String,
    /// fixed model; empty = the class's model
    pub model: String,
    /// effort (low/medium/high/xhigh/max); empty = model default
    pub effort: String,
    /// the kind of work its tasks do: they are offered only the tools of that work
    pub work: Work,
    /// None inherits all permitted tools. An empty list grants none.
    pub tools: Option<Vec<String>>,
    /// Canonical names, including field devices used as typicals.
    pub typicals: Option<Vec<String>>,
}

/// The kind of work of an agent's tasks.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Work {
    /// every tool its permissions allow
    #[default]
    All,
    /// the schematic and the project: no article master, price lists, offers or library maintenance
    Engineering,
}

impl Work {
    /// The narrower of two (a subtask does no more than its lead's task).
    pub fn and(self, other: Work) -> Work {
        if self == Work::All {
            other
        } else {
            self
        }
    }
}

impl Default for Agent {
    fn default() -> Self {
        Agent {
            id: 0,
            name: "Neuer Agent".into(),
            desc: String::new(),
            when: String::new(),
            prompt: String::new(),
            scope: Scope::Global,
            memory: Memory::Reset,
            reset_min: 5,
            perms: Perms::default(),
            max_sessions: 3,
            builtin: None,
            tier: None,
            provider: String::new(),
            model: String::new(),
            effort: String::new(),
            work: Work::All,
            tools: None,
            typicals: None,
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Store {
    pub agents: Vec<Agent>,
    pub next_id: u64,
    /// settings version; 2 = per-agent model/effort defaults, 3 = model classes and providers
    pub version: u32,
}

/// Cost-saving defaults for the built-in agents (simple tool work runs on
/// the fast class; the strong class only when chosen explicitly).
pub fn default_tier_for(id: u64) -> (Option<Tier>, &'static str) {
    match id {
        1 => (Some(Tier::Fast), "medium"),
        3 | 4 => (Some(Tier::Fast), "low"),
        5 => (Some(Tier::Balanced), "medium"),
        6 => (Some(Tier::Fast), "medium"),
        // the main agent thinks for all: strong class, high effort
        7 => (Some(Tier::Strong), "high"),
        _ => (None, ""),
    }
}

/// Model class for a Claude model that used to be set fixed.
fn tier_of_legacy_model(m: &str) -> Option<Tier> {
    if m.contains("haiku") {
        Some(Tier::Fast)
    } else if m.contains("sonnet") {
        Some(Tier::Balanced)
    } else if m.contains("opus") {
        Some(Tier::Strong)
    } else {
        None
    }
}

impl Store {
    /// Applies new defaults to stored settings from older versions.
    pub fn migrate(&mut self) {
        if self.version < 2 {
            for a in self.agents.iter_mut() {
                if a.model.is_empty() {
                    let (t, e) = default_tier_for(a.id);
                    a.tier = t;
                    a.effort = e.into();
                }
            }
            self.version = 2;
        }
        if self.version < 3 {
            // fixed Claude models become classes, so agents follow any provider
            for a in self.agents.iter_mut() {
                if a.provider.is_empty() && !a.model.is_empty() {
                    match tier_of_legacy_model(&a.model) {
                        Some(t) => {
                            a.tier = Some(t);
                            a.model.clear();
                        }
                        None => a.provider = "anthropic".into(),
                    }
                }
            }
            self.version = 3;
        }
        if self.version < 4 {
            // field feeders and company standard: the drawer gets the new instruction only when
            // it still has the old default instruction (the user's changes stay); the standard agent is added.
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == 1) {
                if a.prompt == ZEICHNER_V3 {
                    a.prompt = ZEICHNER_PROMPT.into();
                }
            }
            if !self.agents.iter().any(|a| a.id == 6) {
                self.agents.push(standard_agent());
            }
            self.next_id = self.next_id.max(7);
            self.version = 4;
        }
        if self.version < 5 {
            // the lead plans, asks, hands out and reports
            if !self.agents.iter().any(|a| a.id == 7) {
                self.agents.push(lead_agent());
            }
            self.next_id = self.next_id.max(8);
            self.version = 5;
        }
        if self.version < 6 {
            // the lead reads pages sparingly and does not hand out to helpers until the core offers `delegate`.
            // Only an unchanged default instruction is replaced; the user's changes stay.
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == 7) {
                if a.prompt == LEAD_V5 {
                    a.prompt = LEAD_PROMPT.into();
                }
            }
            self.version = 6;
        }
        if self.version < 7 {
            // the tagger numbers with the program's commands instead of device by device (only an unchanged instruction)
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == 3) {
                if a.prompt == KENNZEICHNER_V6 {
                    a.prompt = KENNZEICHNER_PROMPT.into();
                }
            }
            self.version = 7;
        }
        if self.version < 8 {
            // the lead hands out subtasks; the bundled agents get "when to use" (empty fields only)
            for a in self.agents.iter_mut() {
                if a.when.trim().is_empty() {
                    a.when = default_when(a.id).into();
                }
                if a.id == 7 {
                    a.perms.delegate = true;
                    if a.prompt == LEAD_V7 {
                        a.prompt = LEAD_PROMPT.into();
                    }
                }
            }
            self.version = 8;
        }
        if self.version < 9 {
            // the dispatcher "kloxy": the conversation partner that hands out tasks comes first (choose a free id: the user may
            // already have own agents with 8)
            if !self.agents.iter().any(|a| a.perms.dispatch) {
                let id = self.next_id.max(8);
                self.agents.insert(0, dispatch_agent(id));
                self.next_id = id + 1;
            }
            self.version = 9;
        }
        if self.version < 10 {
            // the dispatcher thinks with the balanced class (the fast one guessed too often); only an unchanged setting
            for a in self.agents.iter_mut().filter(|a| a.perms.dispatch) {
                if a.tier == Some(Tier::Fast) && a.model.is_empty() {
                    a.tier = Some(Tier::Balanced);
                }
            }
            self.version = 10;
        }
        if self.version < 11 {
            // task folder: drawer and lead know the page layout and the page state already and no longer read
            // the whole page first (only unchanged instructions; the user's changes stay)
            for a in self.agents.iter_mut() {
                if a.id == 1 && a.prompt == ZEICHNER_V10 {
                    a.prompt = ZEICHNER_PROMPT.into();
                }
                if a.id == 7 && a.prompt == LEAD_V10 {
                    a.prompt = LEAD_PROMPT.into();
                }
            }
            self.version = 11;
        }
        if self.version < 12 {
            // one head instead of handing out: the lead becomes the main agent the dispatcher passes everything to. It thinks with
            // the strong class and may also number (only unchanged settings; the user's changes stay)
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == 7) {
                if a.prompt == LEAD_V10 || a.prompt == LEAD_V11 {
                    a.prompt = LEAD_PROMPT.into();
                }
                if a.tier == Some(Tier::Balanced) && a.effort == "medium" && a.model.is_empty() {
                    a.tier = Some(Tier::Strong);
                    a.effort = "high".into();
                }
                a.perms.tag = true;
                if a.when == "Grössere Aufträge planen und an andere Agenten verteilen." {
                    a.when = default_when(7).into();
                }
            }
            self.version = 12;
        }
        if self.version < 13 {
            // drawer, checker, tagger and standard work on the schematic only
            for a in self.agents.iter_mut().filter(|a| matches!(a.id, 1 | 2 | 3 | 6)) {
                a.work = Work::Engineering;
            }
            self.version = 13;
        }
    }
}

impl Store {
    pub fn get(&self, id: u64) -> Option<&Agent> {
        self.agents.iter().find(|a| a.id == id)
    }

    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.agents.iter().position(|a| a.id == id)
    }

    /// Agents usable in the project `project` (globals + the project's own).
    pub fn visible(&self, project: Option<&str>) -> Vec<&Agent> {
        self.agents
            .iter()
            .filter(|a| match &a.scope {
                Scope::Global => true,
                Scope::Project(p) => Some(p.as_str()) == project,
            })
            .collect()
    }

    pub fn add(&mut self, scope: Scope) -> u64 {
        let id = self.next_id.max(self.agents.iter().map(|a| a.id + 1).max().unwrap_or(1));
        self.next_id = id + 1;
        self.agents.push(Agent { id, scope, ..Agent::default() });
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A saved state of an earlier version: without the dispatcher.
    fn old(version: u32) -> Store {
        let mut st = Store::default();
        st.agents.retain(|a| !a.perms.dispatch);
        st.next_id = 8;
        st.version = version;
        st
    }

    #[test]
    fn migrate_v8_puts_the_dispatcher_first_with_a_free_id() {
        let mut st = old(8);
        let own = st.add(Scope::Global);
        assert_eq!(own, 8);
        st.migrate();
        assert_eq!(st.version, 13);
        let d = &st.agents[0];
        assert_eq!(d.tier, Some(Tier::Balanced));
        assert!(d.perms.dispatch && !d.perms.draw && d.name == "kloxy");
        assert_eq!(d.id, 9, "die id 8 hat schon ein eigener Agent");
        assert_eq!(st.next_id, 10);
        // a second time adds no second dispatcher
        st.version = 8;
        st.migrate();
        assert_eq!(st.agents.iter().filter(|a| a.perms.dispatch).count(), 1);
        // new saved states have it from the start
        assert!(Store::default().agents[0].perms.dispatch);
    }

    #[test]
    fn migrate_v5_replaces_only_the_untouched_lead_instruction() {
        let mut st = old(5);
        st.agents.iter_mut().find(|a| a.id == 7).expect("Leiter").prompt = LEAD_V5.into();
        st.migrate();
        assert_eq!(st.version, 13);
        let l = st.get(7).expect("Leiter");
        assert!(!l.prompt.contains("delegate") && l.prompt.contains("Stand des Blatts") && l.prompt.contains("run_agents"));
        let mut st = old(5);
        st.agents.iter_mut().find(|a| a.id == 7).expect("Leiter").prompt = "Eigene Anweisung mit delegate".into();
        st.migrate();
        assert_eq!(st.get(7).expect("Leiter").prompt, "Eigene Anweisung mit delegate");
    }

    #[test]
    fn migrate_v10_gives_drawer_and_lead_the_new_way_of_working_unless_changed() {
        let mut st = old(10);
        st.agents.iter_mut().find(|a| a.id == 1).unwrap().prompt = ZEICHNER_V10.into();
        st.agents.iter_mut().find(|a| a.id == 7).unwrap().prompt = "Meine eigene Anweisung".into();
        st.migrate();
        assert_eq!(st.version, 13);
        let z = st.get(1).unwrap();
        assert!(z.prompt.contains("Blattaufbau") && z.prompt.contains("build_typicals") && !z.prompt.contains("check_standard"), "{}", z.prompt);
        assert_eq!(st.get(7).unwrap().prompt, "Meine eigene Anweisung", "eine geänderte Anweisung bleibt");
        // the lead's default no longer reads the whole page first
        assert!(!LEAD_PROMPT.contains("Lies get_page") && LEAD_PROMPT.contains("je Blatt einen Unterauftrag") && LEAD_PROMPT.contains("match_style"));
        // an unchanged lead becomes the main agent: strong class, may number
        let mut st = old(11);
        let l = st.agents.iter_mut().find(|a| a.id == 7).unwrap();
        (l.tier, l.effort, l.perms.tag, l.prompt) = (Some(Tier::Balanced), "medium".into(), false, LEAD_V11.into());
        st.migrate();
        let l = st.get(7).unwrap();
        assert_eq!((l.tier, l.effort.as_str(), l.perms.tag, l.prompt.as_str()), (Some(Tier::Strong), "high", true, LEAD_PROMPT));
    }

    #[test]
    fn migrate_v13_gives_the_schematic_agents_engineering_work() {
        let mut st = old(12);
        for a in st.agents.iter_mut() {
            a.work = Work::All;
        }
        let own = st.add(Scope::Global);
        st.migrate();
        assert_eq!(st.version, 13);
        for id in [1, 2, 3, 6] {
            assert_eq!(st.get(id).unwrap().work, Work::Engineering, "agent {id}");
        }
        assert_eq!(st.get(7).unwrap().work, Work::All, "the lead does every kind of work");
        assert_eq!(st.get(own).unwrap().work, Work::All, "an own agent keeps its work");
    }

    #[test]
    fn migrate_v2_models_to_classes() {
        let mut st = old(2);
        st.agents[0].tier = None;
        st.agents[0].model = "claude-haiku-5-5".into();
        st.agents[1].model = "claude-opus-5-5".into();
        st.agents[2].model = "claude-sonnet-5-5".into();
        st.agents[3].model = "claude-fable-5-2".into();
        st.migrate();
        assert_eq!(st.version, 13);
        let a = |id| st.get(id).expect("Agent");
        assert_eq!((a(1).tier, a(1).model.as_str()), (Some(Tier::Fast), ""));
        assert_eq!(a(2).tier, Some(Tier::Strong));
        assert_eq!(a(3).tier, Some(Tier::Balanced));
        assert_eq!((a(4).provider.as_str(), a(4).model.as_str()), ("anthropic", "claude-fable-5-2"));
    }

    #[test]
    fn migrate_v3_adds_the_standard_agent_and_updates_only_the_untouched_drawer() {
        // saved before version 4: old drawer instruction, no standard agent
        let mut st = old(3);
        st.agents.retain(|a| a.id != 6);
        st.next_id = 6;
        st.agents[0].prompt = ZEICHNER_V3.into();
        st.migrate();
        assert_eq!(st.version, 13);
        assert!(st.get(1).expect("Zeichner").prompt.contains("place_field_feeder"));
        let a = st.get(6).expect("Standard agent added");
        assert_eq!((a.name.as_str(), a.perms.draw, a.tier), ("Standard", true, Some(Tier::Fast)));
        assert!(a.prompt.contains("check_standard") && a.prompt.contains("fix_standard"));
        // after the lead (7) the dispatcher (8)
        assert_eq!(st.next_id, 9);
        assert!(st.get(8).expect("Zentrale").perms.dispatch);
        let l = st.get(7).expect("Leiter agent added");
        assert_eq!((l.name.as_str(), l.perms.draw, l.tier), ("Leiter", true, Some(Tier::Strong)));
        assert!(l.prompt.contains("make_plan") && l.prompt.contains("run_agents") && l.prompt.contains("frage einmal gezielt nach") && l.perms.delegate);
        // an instruction the user changed stays
        let mut st = old(3);
        st.agents[0].prompt = "Meine eigene Anweisung".into();
        st.migrate();
        assert_eq!(st.get(1).expect("Zeichner").prompt, "Meine eigene Anweisung");
        assert_eq!(st.agents.iter().filter(|a| a.id == 6).count(), 1, "no second standard agent");
    }
}
