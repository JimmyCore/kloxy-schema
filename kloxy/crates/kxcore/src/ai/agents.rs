//! Workspace side of agents: create, change, duplicate, delete, order and save agents; open sessions.

use crate::workspace::{Document, Workspace};
use kxagents::agents::*;

/// Mode and cost limit a new task starts with, from the settings.
pub fn task_defaults() -> TaskDefaults {
    crate::base::settings::with(|s| TaskDefaults { mode: kxagents::flow::Mode::from_key(&s.tasks.mode).unwrap_or_default(), cost_limit: s.tasks.cost_limit })
}

impl Workspace {
    /// Arbeitet eine Sitzung des Agenten (Anfrage unterwegs) oder wartet sie auf die Freigabe eines Vorschlags?
    pub fn agent_busy(&self, id: u64) -> bool {
        self.ai.sessions.iter().any(|s| s.agent == id && (s.pending.is_some() || matches!(s.status, Status::Running | Status::Waiting)))
    }

    /// Grund, warum `id` nicht gelöscht werden kann.
    fn delete_block(&self, id: u64) -> Option<String> {
        let a = self.ai.agents.get(id)?;
        if self.ai.agents.agents.len() <= 1 {
            return Some("Das ist der letzte Agent.".into());
        }
        if a.scope == Scope::Global && self.ai.agents.agents.iter().filter(|o| o.scope == Scope::Global).count() <= 1 {
            return Some("Es muss ein Agent für alle Schemas übrig bleiben.".into());
        }
        if self.agent_busy(id) {
            return Some("Der Agent arbeitet gerade oder wartet auf die Freigabe eines Vorschlags.".into());
        }
        None
    }

    pub fn agents_overview(&self) -> AgentsOverview {
        let key = self.doc.project_key();
        let rows = self
            .ai
            .agents
            .agents
            .iter()
            .map(|a| {
                let check = a.builtin.as_deref() == Some("check");
                let (model, problem) = match self.ai.config.resolve(&a.provider, a.tier, &a.model) {
                    Ok(r) => (format!("{} / {}", r.provider.name, r.model), if check { None } else { self.ai_access(a).err() }),
                    Err(e) => ("nicht eingerichtet".to_string(), if check { None } else { Some(e) }),
                };
                let mine = self.ai.sessions.iter().filter(|s| s.agent == a.id);
                let status = mine.clone().map(|s| s.status).max_by_key(|s| status_rank(*s)).map(|s| s.label_key()).unwrap_or("bereit");
                AgentRow {
                    agent: a.clone(),
                    model,
                    problem,
                    status,
                    sessions: mine.count(),
                    usable: match &a.scope {
                        Scope::Global => true,
                        Scope::Project(p) => Some(p) == key.as_ref(),
                    },
                    standard: STANDARD_IDS.contains(&a.id) || a.perms.dispatch,
                    keep: self.delete_block(a.id),
                }
            })
            .collect();
        let cfg = &self.ai.config;
        let providers = cfg
            .providers
            .iter()
            .map(|p| ProviderChoice {
                id: p.id.clone(),
                name: p.name.clone(),
                enabled: p.enabled,
                models: p.model_choices(),
                tiers: [p.models.fast.clone(), p.models.balanced.clone(), p.models.strong.clone()],
            })
            .collect();
        AgentsOverview {
            agents: rows,
            providers,
            default_provider: cfg.default_provider().map(|p| p.id.clone()).unwrap_or_default(),
            project: key,
            project_title: self.doc.session.as_ref().map(|s| s.title()).unwrap_or_default(),
            file: self.ai.store_path.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        }
    }

    /// Prüft und bereinigt die Eingabe der Oberfläche. `own` = der Agent, der geändert wird (sein Name zählt nicht als doppelt).
    fn clean_agent(&self, mut a: Agent, own: Option<u64>) -> Result<Agent, String> {
        a.name = a.name.trim().to_string();
        a.desc = a.desc.trim().to_string();
        a.when = a.when.trim().chars().take(300).collect();
        a.prompt = a.prompt.trim().to_string();
        a.provider = a.provider.trim().to_string();
        a.model = a.model.trim().to_string();
        a.effort = a.effort.trim().to_lowercase();
        if a.name.is_empty() {
            return Err("Der Agent braucht einen Namen.".into());
        }
        if a.name.chars().count() > MAX_NAME {
            return Err(format!("Der Name ist zu lang (höchstens {MAX_NAME} Zeichen)."));
        }
        if let Some(o) = self.ai.agents.agents.iter().find(|o| Some(o.id) != own && o.name.to_lowercase() == a.name.to_lowercase()) {
            return Err(format!("Es gibt schon einen Agenten „{}“.", o.name));
        }
        if a.builtin.is_none() && a.prompt.is_empty() {
            return Err("Der Auftrag fehlt: sage dem Agenten, was er tun soll.".into());
        }
        if a.prompt.chars().count() > MAX_PROMPT {
            return Err(format!("Der Auftrag ist zu lang (höchstens {MAX_PROMPT} Zeichen)."));
        }
        if !a.effort.is_empty() && !EFFORTS.contains(&a.effort.as_str()) {
            return Err(format!("Denkstufe „{}“ gibt es nicht.", a.effort));
        }
        if !a.provider.is_empty() && self.ai.config.provider(&a.provider).is_none() {
            return Err(format!("KI-Anbieter „{}“ gibt es nicht.", a.provider));
        }
        if let Scope::Project(p) = &a.scope {
            if p.trim().is_empty() {
                return Err("Ein Projekt-Agent braucht ein geöffnetes Projekt.".into());
            }
        }
        // zeichnen, Kennzeichen ändern und speichern setzen voraus, dass der Agent das Schema lesen darf
        if a.perms.draw || a.perms.tag || a.perms.save {
            a.perms.read = true;
        }
        a.reset_min = a.reset_min.clamp(1, 240);
        a.max_sessions = a.max_sessions.clamp(1, 8);
        Ok(a)
    }

    /// Speichert die Agenten; ohne Speicherort (z. B. kein APPDATA) geschieht nichts.
    fn agents_changed(&mut self) -> Result<(), String> {
        self.ai.bump();
        match &self.ai.store_path {
            Some(p) => kxagents::runtime::save_agents_file(p, &self.ai.agents).map_err(|e| format!("Die Änderung gilt, konnte aber nicht gespeichert werden: {e}")),
            None => Ok(()),
        }
    }

    /// Legt einen Agenten an (Entwurf der Oberfläche; `id` und eine eingebaute Funktion werden ignoriert). Liefert die neue id.
    pub fn agent_create(&mut self, draft: Agent) -> Result<u64, String> {
        let mut a = self.clean_agent(Agent { builtin: None, ..draft }, None)?;
        if let Scope::Project(p) = &a.scope {
            if self.doc.project_key().as_ref() != Some(p) {
                return Err("Projekt-Agenten lassen sich nur für das geöffnete Projekt anlegen.".into());
            }
        }
        let st = &mut self.ai.agents;
        a.id = st.next_id.max(st.agents.iter().map(|o| o.id + 1).max().unwrap_or(1));
        st.next_id = a.id + 1;
        let id = a.id;
        st.agents.push(a);
        self.agents_changed()?;
        Ok(id)
    }

    /// Ändert einen Agenten. `id` und die eingebaute Funktion („Prüfer“) bleiben, wie sie sind.
    pub fn agent_update(&mut self, a: Agent) -> Result<(), String> {
        let i = self.ai.agents.index_of(a.id).ok_or("Agent gibt es nicht mehr.")?;
        let old = self.ai.agents.agents[i].clone();
        let mut a = self.clean_agent(Agent { builtin: old.builtin.clone(), ..a }, Some(old.id))?;
        // auf ein Projekt beschränken geht nur für das geöffnete; ein Projekt-Agent darf global werden
        if let Scope::Project(new) = &a.scope {
            if a.scope != old.scope && self.doc.project_key().as_ref() != Some(new) {
                return Err("Ein Agent lässt sich nur auf das geöffnete Projekt beschränken.".into());
            }
        }
        if old.scope == Scope::Global && a.scope != Scope::Global && self.ai.agents.agents.iter().filter(|o| o.scope == Scope::Global).count() <= 1 {
            return Err("Es muss ein Agent für alle Schemas übrig bleiben.".into());
        }
        a.id = old.id;
        self.ai.agents.agents[i] = a;
        self.agents_changed()
    }

    /// Kopiert einen Agenten (Name „… Kopie“, ohne eingebaute Funktion). Liefert die neue id.
    pub fn agent_duplicate(&mut self, id: u64) -> Result<u64, String> {
        let src = self.ai.agents.get(id).cloned().ok_or("Agent gibt es nicht mehr.")?;
        let taken = |st: &Store, name: &str| st.agents.iter().any(|o| o.name.to_lowercase() == name.to_lowercase());
        let stem: String = src.name.chars().take(MAX_NAME - 10).collect();
        let mut name = format!("{stem} Kopie");
        let mut n = 2;
        while taken(&self.ai.agents, &name) {
            name = format!("{stem} Kopie {n}");
            n += 1;
        }
        let st = &mut self.ai.agents;
        let new_id = st.next_id.max(st.agents.iter().map(|o| o.id + 1).max().unwrap_or(1));
        st.next_id = new_id + 1;
        // direkt hinter das Original
        let at = st.index_of(id).map(|i| i + 1).unwrap_or(st.agents.len());
        // der eingebaute Prüfer arbeitet ohne Auftrag; das Duplikat ist ein gewöhnlicher Agent und braucht einen
        let prompt = if src.builtin.is_some() && src.prompt.trim().is_empty() { PRUEFER_PROMPT.to_string() } else { src.prompt.clone() };
        st.agents.insert(at, Agent { id: new_id, name, builtin: None, prompt, ..src });
        self.agents_changed()?;
        Ok(new_id)
    }

    /// Das Schema hat einen neuen Pfad (Speichern unter): Agenten und Sitzungen, die an das Projekt `old` gebunden sind,
    /// folgen ihm, sonst gingen sie verloren.
    pub(crate) fn agents_follow_project(&mut self, old: &str, new: &str) -> Result<(), String> {
        if old == new {
            return Ok(());
        }
        let mut changed = false;
        for a in self.ai.agents.agents.iter_mut() {
            if let Scope::Project(p) = &mut a.scope {
                if p == old {
                    *p = new.to_string();
                    changed = true;
                }
            }
        }
        for s in self.ai.sessions.iter_mut() {
            if s.project.as_deref() == Some(old) {
                s.project = Some(new.to_string());
            }
        }
        self.tasks_follow_project(old, new);
        if changed {
            self.agents_changed()?;
        }
        Ok(())
    }

    /// Löscht einen Agenten samt seinen ruhenden Sitzungen. Nicht den letzten, nicht den letzten globalen, nicht während er arbeitet.
    pub fn agent_delete(&mut self, id: u64) -> Result<(), String> {
        if self.ai.agents.get(id).is_none() {
            return Err("Agent gibt es nicht mehr.".into());
        }
        if let Some(why) = self.delete_block(id) {
            return Err(why);
        }
        self.ai.sessions.retain(|s| s.agent != id);
        self.ai.agents.agents.retain(|a| a.id != id);
        self.agents_changed()
    }

    /// Schiebt einen Agenten an die Stelle `to` (0 = ganz oben) der Reihenfolge.
    pub fn agent_move(&mut self, id: u64, to: usize) -> Result<(), String> {
        let st = &mut self.ai.agents;
        let from = st.index_of(id).ok_or("Agent gibt es nicht mehr.")?;
        let a = st.agents.remove(from);
        let to = to.min(st.agents.len());
        st.agents.insert(to, a);
        if from == to {
            return Ok(());
        }
        self.agents_changed()
    }

    /// Holt gelöschte mitgelieferte Agenten zurück (mit ihren Standardeinstellungen); bestehende bleiben unverändert. Liefert die Anzahl.
    pub fn agents_restore_standard(&mut self) -> Result<usize, String> {
        let mut n = 0;
        for mut a in Store::default().agents {
            // die Zentrale: höchstens eine, zuoberst, mit freier id
            if a.perms.dispatch {
                if !self.ai.agents.agents.iter().any(|o| o.perms.dispatch) {
                    a.id = self.ai.agents.next_id.max(self.ai.agents.agents.iter().map(|o| o.id + 1).max().unwrap_or(1));
                    self.ai.agents.next_id = a.id + 1;
                    self.ai.agents.agents.insert(0, a);
                    n += 1;
                }
                continue;
            }
            if self.ai.agents.get(a.id).is_none() && !self.ai.agents.agents.iter().any(|o| o.name.to_lowercase() == a.name.to_lowercase()) {
                self.ai.agents.agents.push(a);
                n += 1;
            }
        }
        self.ai.agents.next_id = self.ai.agents.next_id.max(*STANDARD_IDS.end() + 1);
        if n > 0 {
            self.agents_changed()?;
        }
        Ok(n)
    }
}

impl Document {
    fn project_key(&self) -> Option<String> {
        self.path.as_ref().map(|p| p.to_string_lossy().to_string())
    }
}
