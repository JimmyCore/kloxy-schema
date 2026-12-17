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
        let lead = s.parent.and_then(|p| self.ai.sessions.iter().find(|x| x.id == p)).and_then(|l| agent(l.agent)).map_or(Work::All, |a| a.work);
        Rights { perms, work: own.and(lead), helper: s.parent.is_some() && s.area.is_some(), catalogue: crate::users::may(crate::users::Role::Catalog) }
    }

    /// May task `si` call the tool now (rights, mode, area)? Every call goes through here before it runs.
    pub(crate) fn may_call(&self, si: usize, name: &str, input: &serde_json::Value) -> Result<(), String> {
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
        if info.need == kxsdk::tools::registry::Need::Any {
            return Ok(());
        }
        // asking and planning change nothing in the schematic
        let s = &self.ai.sessions[si];
        if !s.mode.draws() && !info.reads() {
            let hint = if s.mode == Mode::Plan { "Schreibe den Plan mit make_plan; nach der Freigabe darfst du zeichnen." } else { "Antworte nur; der Nutzer kann den Modus umstellen." };
            return Err(format!("Im Modus „{}“ wird nichts gezeichnet. {hint}", s.mode.label()));
        }
        if let (Some(area), Some(_)) = (s.area, s.parent) {
            super::team::check_area_call(area, name, input)?;
        }
        Ok(())
    }

    /// Names of the tools the model of task `session_id` is offered (without `run_agents`).
    pub fn ai_tool_names(&self, session_id: u64) -> Vec<String> {
        let Some(i) = self.session_index(session_id) else { return Vec::new() };
        super::prompt::tool_specs(&self.rights(i), super::prompt::Role::Solo).into_iter().map(|t| t.name).collect()
    }
}
