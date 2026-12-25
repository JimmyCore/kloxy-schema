//! Workspace side of tasks: list, open, save (`ai_persist`) and delete tasks of the open project.

use crate::workspace::{Document, Workspace};
use kxagents::agents::{ChatSession, Item, Msg, Status, Who};
use kxagents::tasks::*;
use std::path::PathBuf;
use std::time::Duration;

impl Workspace {
    fn task_dir(&self, key: Option<&str>) -> Option<PathBuf> {
        self.ai.tasks_dir.as_ref().map(|d| d.join(project_folder(key)))
    }

    /// Index of a project from storage (read once, then from the cache).
    fn task_index(&mut self, key: Option<&str>) -> &mut Vec<TaskSummary> {
        let folder = project_folder(key);
        if !self.ai.task_index.contains_key(&folder) {
            let list =
                self.task_dir(key).and_then(|d| std::fs::read_to_string(d.join("index.json")).ok()).and_then(|t| serde_json::from_str::<IndexFile>(&t).ok()).map(|f| f.tasks).unwrap_or_default();
            self.ai.task_index.insert(folder.clone(), list);
        }
        self.ai.task_index.get_mut(&folder).expect("eben eingefügt")
    }

    /// New id that is unique across restarts (milliseconds, at least one more than the last).
    pub(crate) fn new_task_id_pub(&mut self) -> u64 {
        self.new_task_id()
    }

    fn new_task_id(&mut self) -> u64 {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let id = now.max(self.ai.next_session_id);
        self.ai.next_session_id = id + 1;
        id
    }

    /// All tasks of the open project: loaded (with their current state) and saved, newest first.
    /// Helper sessions of parallel work do not appear.
    pub fn ai_tasks(&mut self) -> Vec<TaskSummary> {
        let key = self.doc.task_key();
        let mut out: Vec<TaskSummary> = self.ai.sessions.iter().filter(|s| s.project == key && s.worker.is_none()).map(summary_of).collect();
        let stored: Vec<TaskSummary> = self.task_index(key.as_deref()).clone();
        for t in stored {
            if !out.iter().any(|o| o.id == t.id) {
                out.push(t);
            }
        }
        // empty, never used tasks do not count
        out.retain(|t| !t.loaded || self.ai.sessions.iter().any(|s| s.id == t.id && (s.intent.is_some() || !s.msgs.is_empty() || !s.conversation.is_empty())));
        out.sort_by(|a, b| b.updated.cmp(&a.updated).then(b.id.cmp(&a.id)));
        out
    }

    /// Loads a saved task into memory (if needed). If it was running on closing, it is interrupted afterwards.
    pub fn ai_open_task(&mut self, id: u64) -> Result<u64, String> {
        if self.session_index(id).is_some() {
            return Ok(id);
        }
        let key = self.doc.task_key();
        let path = self.task_dir(key.as_deref()).map(|d| d.join(format!("{id}.json"))).ok_or("Aufträge werden hier nicht gespeichert.")?;
        let text = std::fs::read_to_string(&path).map_err(|_| "Den Auftrag gibt es nicht mehr.".to_string())?;
        let f: TaskFile = serde_json::from_str(&text).map_err(|e| format!("Der Auftrag ist beschädigt und lässt sich nicht lesen ({e})."))?;
        let agent = self.ai.agents.get(f.agent).cloned().ok_or("Der Agent dieses Auftrags wurde gelöscht.")?;
        let title = self.doc.open_title();
        let mut f_interrupted = false;
        let mut s = ChatSession::new(f.id, &agent, key.clone(), if f.project_title.is_empty() { title } else { f.project_title.clone() }, super::agents::task_defaults());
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
        s.intent = f.intent;
        s.draft = f.draft;
        s.signal_choices = f.signal_choices;
        s.selected_example = f.selected_example;
        s.repair_revision = f.repair_revision;
        s.repair_attempts = f.repair_attempts;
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
        s.requests = f.requests;
        // it waited for something running (subtasks, write right): that does not exist after the restart
        if Workspace::settle_after_restart(&mut s) {
            f_interrupted = true;
        }
        s.status = match Status::from_key(&f.status) {
            _ if f_interrupted => Status::Interrupted,
            // an open card (question, plan, cost limit) holds after the restart too: the conversation only waits for the answer
            _ if s.card.is_some() => Status::Waiting,
            // a request or a proposal of back then does not exist any more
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
        // as loaded, it counts as saved
        self.ai.saved_fp.insert(id, fingerprint(&s));
        self.ai.sessions.push(s);
        self.ai.bump();
        Ok(id)
    }

    /// The task the column shows for `agent_id`: the one this agent used last in the project (as its session used to be);
    /// if there is none, a new one.
    pub fn ai_session_for(&mut self, agent_id: u64) -> Option<u64> {
        self.ai.agents.get(agent_id)?;
        let latest = self.ai_tasks().into_iter().find(|t| t.agent == agent_id && t.parent.is_none()).map(|t| t.id);
        if let Some(id) = latest {
            if self.ai_open_task(id).is_ok() {
                return Some(id);
            }
        }
        if let Some(s) = self.ai.sessions.iter().find(|s| s.agent == agent_id && s.project == self.doc.task_key() && s.worker.is_none() && s.parent.is_none()) {
            return Some(s.id);
        }
        self.ai_new_task(agent_id)
    }

    /// New task for `agent_id`. If the newest task of this agent is still empty, that one is used (no empty stacks).
    pub fn ai_new_task(&mut self, agent_id: u64) -> Option<u64> {
        let agent = self.ai.agents.get(agent_id)?.clone();
        let key = self.doc.task_key();
        if let Some(s) = self.ai.sessions.iter().find(|s| {
            s.agent == agent_id && s.project == key && s.worker.is_none() && s.parent.is_none() && s.intent.is_none() && s.msgs.is_empty() && s.conversation.is_empty() && s.pending.is_none()
        }) {
            return Some(s.id);
        }
        let id = self.new_task_id();
        let title = self.doc.open_title();
        self.ai.sessions.push(ChatSession::new(id, &agent, key, title, super::agents::task_defaults()));
        self.ai.bump();
        Some(id)
    }

    /// Changes the title of a task.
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

    /// Pins a task to the top or unpins it.
    pub fn ai_task_pin(&mut self, id: u64, pinned: bool) -> Result<(), String> {
        self.ai_open_task(id)?;
        let i = self.session_index(id).ok_or("Den Auftrag gibt es nicht mehr.")?;
        self.ai.sessions[i].pinned = pinned;
        self.ai.bump();
        Ok(())
    }

    /// Deletes a task with its file. Not while it works or its proposal is open.
    pub fn ai_task_delete(&mut self, id: u64) -> Result<(), String> {
        if let Some(i) = self.session_index(id) {
            let s = &self.ai.sessions[i];
            if s.pending.is_some() || s.status == Status::Running {
                return Err("Der Auftrag arbeitet gerade. Erst stoppen.".into());
            }
            if self.doc.proposal.current.as_ref().is_some_and(|p| p.session_id == id) {
                return Err("Sein Vorschlag ist noch offen. Erst übernehmen oder verwerfen.".into());
            }
            self.ai.sessions.remove(i);
        }
        let key = self.doc.task_key();
        let folder = project_folder(key.as_deref());
        let before = self.task_index(key.as_deref()).len();
        self.task_index(key.as_deref()).retain(|t| t.id != id);
        if self.task_index(key.as_deref()).len() != before {
            self.ai.index_dirty.insert(folder);
        }
        self.drawing_guards.remove(&id);
        self.ai.saved_fp.remove(&id);
        if let Some(d) = self.task_dir(key.as_deref()) {
            let _ = std::fs::remove_file(d.join(format!("{id}.json")));
        }
        self.ai.bump();
        Ok(())
    }

    /// Saves what changed since the last time. Empty, never used tasks are not saved.
    /// Returns error texts (the AI keeps working anyway).
    pub fn ai_persist(&mut self) -> Vec<String> {
        let Some(root) = self.ai.tasks_dir.clone() else { return Vec::new() };
        let mut errors = Vec::new();
        let mut changed: Vec<(String, TaskSummary)> = Vec::new();
        for s in self.ai.sessions.iter().filter(|s| s.worker.is_none()) {
            let fp = fingerprint(s);
            let known = self.ai.saved_fp.get(&s.id).copied();
            if known == Some(fp) || (known.is_none() && s.intent.is_none() && s.msgs.is_empty() && s.conversation.is_empty()) {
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
            // load the project's index (if not yet) and replace the row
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

    /// "Speichern unter": the project's tasks move to the folder of the new path.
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
        // the files carry the old path: write again on the next save
        let ids: Vec<u64> = self.ai.sessions.iter().filter(|s| s.project.as_deref() == Some(new)).map(|s| s.id).collect();
        for id in ids {
            self.ai.saved_fp.remove(&id);
        }
    }
}

impl Document {
    pub(crate) fn task_key(&self) -> Option<String> {
        self.path.as_ref().map(|p| p.to_string_lossy().to_string())
    }
}
