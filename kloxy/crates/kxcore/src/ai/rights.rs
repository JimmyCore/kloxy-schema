//! The one place that decides whether a task may call a tool: for the tool list the model sees, for its direct calls,
//! for every call of a script and for the calls of a subtask.

use super::register;
use crate::workspace::Workspace;
use kxagents::agents::Work;
use kxagents::flow::Mode;
use kxagents::rights::Rights;

impl Workspace {
    /// The rights of task `si`: its agent's permissions and work, narrowed by the lead's task for a subtask, and the
    /// role of the person signed in.
    pub(crate) fn rights(&self, si: usize) -> Rights {
        let s = &self.ai.sessions[si];
        let agent = |id: u64| self.ai.agents.get(id);
        let (perms, own) = agent(s.agent).map(|a| (a.perms, a.work)).unwrap_or_default();
        let (perms, work) = match self.lead_of(si).map(|l| agent(l.agent)) {
            Some(Some(l)) => (perms.and(l.perms), own.and(l.work)),
            // a lead whose agent is gone leaves its subtask nothing beyond reading
            Some(None) => (perms.and(kxagents::agents::Perms::default()), own),
            None => (perms, own.and(Work::All)),
        };
        Rights { perms, work, helper: s.parent.is_some() && s.area.is_some(), catalogue: crate::users::may(crate::users::Role::Catalog) }
    }

    /// The lead's task of subtask `si`.
    fn lead_of(&self, si: usize) -> Option<&kxagents::agents::ChatSession> {
        let p = self.ai.sessions[si].parent?;
        self.ai.sessions.iter().find(|x| x.id == p)
    }

    /// The mode task `si` works in: its own, for a subtask no more than its lead's.
    pub(crate) fn mode_of(&self, si: usize) -> Mode {
        let own = self.ai.sessions[si].mode;
        self.lead_of(si).map_or(own, |l| own.min(l.mode))
    }

    /// A helper inherits both allowlists. Missing definitions grant nothing.
    pub(crate) fn declared(&self, si: usize, name: &str, typical: bool) -> bool {
        let allowed = |id| {
            self.ai.agents.get(id).is_some_and(|agent| {
                let list = if typical { &agent.typicals } else { &agent.tools };
                list.as_ref().is_none_or(|names| names.iter().any(|n| n.trim() == name))
            })
        };
        let s = &self.ai.sessions[si];
        allowed(s.agent) && (s.parent.is_none() || self.lead_of(si).is_some_and(|lead| allowed(lead.agent)))
    }

    /// May task `si` call the tool now (rights, mode, area)? Every call goes through here before it runs.
    pub(crate) fn may_call(&self, si: usize, name: &str, input: &serde_json::Value) -> Result<(), String> {
        if !self.declared(si, name, false) {
            return Err(format!("Werkzeug '{name}' ist für diesen Auftrag nicht freigegeben."));
        }
        // subtasks: only a task of its own whose agent may hand out parts
        if name == "run_agents" {
            let s = &self.ai.sessions[si];
            let may = s.parent.is_none() && self.ai.agents.get(s.agent).is_some_and(|a| a.perms.delegate);
            return if may { Ok(()) } else { Err("Du darfst keine Unteraufträge vergeben.".into()) };
        }
        if super::dispatch::is_tool(name) {
            let may = self.ai.agents.get(self.ai.sessions[si].agent).is_some_and(|a| a.perms.dispatch);
            return if may { Ok(()) } else { Err("Dieses Werkzeug hat nur die Zentrale.".into()) };
        }
        let info = register::info(name).ok_or_else(|| format!("Unbekanntes Werkzeug '{name}'"))?;
        self.rights(si).check(&info)?;
        // flow (question, plan, reading typicals): in every mode and every area
        if info.need == kxsdk::api::tools::registry::Need::Any {
            return Ok(());
        }
        // asking and planning change nothing in the schematic
        let s = &self.ai.sessions[si];
        let mode = self.mode_of(si);
        if !mode.draws() && !info.reads() {
            let hint = if mode == Mode::Plan { "Schreibe den Plan mit make_plan; nach der Freigabe darfst du zeichnen." } else { "Antworte nur; der Nutzer kann den Modus umstellen." };
            return Err(format!("Im Modus „{}“ wird nichts gezeichnet. {hint}", mode.label()));
        }
        if let (Some(area), Some(_)) = (s.area, s.parent) {
            super::team::check_area_call(area, name, input)?;
        }
        Ok(())
    }

    /// Names of the tools the model of task `session_id` is offered (without `run_agents`).
    pub fn ai_tool_names(&self, session_id: u64) -> Vec<String> {
        let Some(i) = self.session_index(session_id) else { return Vec::new() };
        let route = self.conversation_route(i);
        super::prompt::tool_specs(&self.rights(i), super::prompt::Role::Solo).into_iter().filter(|t| self.declared(i, &t.name, false) && route.offers(&t.name)).map(|t| t.name).collect()
    }
}
