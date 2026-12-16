//! Workspace side of the chat: attachments, session choice and sending, on the open workspace.

use crate::workspace::Workspace;
use kxagents::agents::{provider_efforts, Agent, ChatSession, Status, EFFORTS};
use kxagents::chat::*;
use kxai::{Attachment, Tier};
use std::path::Path;

impl Workspace {
    /// The agent of session `i` with the user's choice (model, thinking level, internet).
    pub fn effective_agent(&self, i: usize) -> Option<Agent> {
        let s = self.ai.sessions.get(i)?;
        let mut a = self.ai.agents.get(s.agent)?.clone();
        apply_choice(&mut a, &s.choice);
        Some(a)
    }

    fn agent_label(&self, a: &Agent) -> String {
        match self.ai.config.resolve(&a.provider, a.tier, &a.model) {
            Ok(r) => format!("{} / {}", r.provider.name, r.model),
            Err(_) => "nicht eingerichtet".into(),
        }
    }

    /// "Provider / model" of the next request of this session.
    pub fn ai_effective_label(&self, s: &ChatSession) -> String {
        let Some(mut a) = self.ai.agents.get(s.agent).cloned() else { return String::new() };
        apply_choice(&mut a, &s.choice);
        self.agent_label(&a)
    }

    /// The chips of the session, with a hint where the model cannot read a file.
    pub fn ai_file_infos(&self, s: &ChatSession) -> Vec<FileInfo> {
        let kind = self.ai.agents.get(s.agent).and_then(|a| {
            let mut a = a.clone();
            apply_choice(&mut a, &s.choice);
            self.ai.config.resolve(&a.provider, a.tier, &a.model).ok().map(|r| r.provider.kind)
        });
        s.files
            .iter()
            .map(|f| {
                let note = match (f.kind(), kind) {
                    (kxai::AttachKind::Pdf, Some(k)) if !k.reads_pdf() => "Dieser Anbieter liest keine PDFs.".to_string(),
                    _ => String::new(),
                };
                FileInfo { name: f.name.clone(), kind: kind_name(f), size: f.size_label(), bytes: f.bytes, note }
            })
            .collect()
    }

    // ------------------------------------------------------------ Attachments

    /// Session a file may be attached to; error texts for the display.
    fn attach_target(&self, session_id: u64) -> Result<usize, String> {
        let i = self.session_index(session_id).ok_or("Sitzung gibt es nicht mehr.")?;
        let agent = self.ai.agents.get(self.ai.sessions[i].agent).ok_or("Agent gibt es nicht mehr.")?;
        if agent.builtin.is_some() {
            return Err("Dieser Agent arbeitet ohne KI und liest keine Anhänge.".into());
        }
        if !self.ai.config.attachments {
            return Err("Anhänge sind ausgeschaltet (Einstellungen › KI).".into());
        }
        Ok(i)
    }

    fn push_attachment(&mut self, i: usize, a: Attachment) -> Result<FileInfo, String> {
        let s = &mut self.ai.sessions[i];
        if s.files.len() >= MAX_FILES {
            return Err(format!("Höchstens {MAX_FILES} Anhänge pro Nachricht."));
        }
        if s.files.iter().any(|f| f.name == a.name && f.bytes == a.bytes) {
            return Err(format!("„{}“ ist schon angehängt.", a.name));
        }
        let total: usize = s.files.iter().map(|f| f.bytes).sum();
        if total + a.bytes > MAX_TOTAL_BYTES {
            return Err(format!("„{}“ passt nicht mehr dazu: zusammen höchstens {} MB pro Nachricht.", a.name, MAX_TOTAL_BYTES / 1048576));
        }
        s.files.push(a);
        self.ai.bump();
        let s = &self.ai.sessions[i];
        Ok(self.ai_file_infos(s).pop().expect("eben angehängt"))
    }

    /// Attaches a file from memory (paste from the clipboard, dragged file).
    pub fn ai_attach_bytes(&mut self, session_id: u64, name: &str, bytes: &[u8]) -> Result<FileInfo, String> {
        let i = self.attach_target(session_id)?;
        let name = Path::new(name).file_name().map(|n| n.to_string_lossy().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Datei".into());
        let a = make_attachment(&name, bytes)?;
        self.push_attachment(i, a)
    }

    /// Attaches a file from disk (file dialog, dragging into the window). Files that are too large are not even read.
    pub fn ai_attach_path(&mut self, session_id: u64, path: &Path) -> Result<FileInfo, String> {
        let i = self.attach_target(session_id)?;
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Datei".into());
        let meta = std::fs::metadata(path).map_err(|e| format!("„{name}“ lässt sich nicht lesen: {e}"))?;
        if !meta.is_file() {
            return Err(format!("„{name}“ ist keine Datei."));
        }
        if meta.len() as usize > kxai::chat::MAX_ATTACHMENT_BYTES {
            return Err(format!("„{name}“ ist zu gross ({:.1} MB, höchstens {} MB).", meta.len() as f64 / 1048576.0, kxai::chat::MAX_ATTACHMENT_BYTES / 1048576));
        }
        let bytes = std::fs::read(path).map_err(|e| format!("„{name}“ lässt sich nicht lesen: {e}"))?;
        let a = make_attachment(&name, &bytes)?;
        self.push_attachment(i, a)
    }

    /// Removes attachment number `index` (from 0).
    pub fn ai_detach(&mut self, session_id: u64, index: usize) -> Result<(), String> {
        let i = self.session_index(session_id).ok_or("Sitzung gibt es nicht mehr.")?;
        let s = &mut self.ai.sessions[i];
        if index >= s.files.len() {
            return Err("Diesen Anhang gibt es nicht mehr.".into());
        }
        s.files.remove(index);
        self.ai.bump();
        Ok(())
    }

    // ------------------------------------------------------------ Choice for the session

    /// What the chat offers to choose and what applies now.
    pub fn ai_chat_options(&self, session_id: u64) -> Result<ChatOptions, String> {
        let i = self.session_index(session_id).ok_or("Sitzung gibt es nicht mehr.")?;
        let s = &self.ai.sessions[i];
        let base = self.ai.agents.get(s.agent).ok_or("Agent gibt es nicht mehr.")?;
        let builtin = base.builtin.is_some();
        let eff = self.effective_agent(i).ok_or("Agent gibt es nicht mehr.")?;
        let models = self
            .ai
            .config
            .providers
            .iter()
            .filter(|p| p.enabled)
            .flat_map(|p| {
                p.model_choices().into_iter().map(move |m| {
                    let tier = Tier::ALL.iter().find(|t| p.models.get(**t) == m).map(|t| t.label()).unwrap_or("");
                    ModelChoice { provider: p.id.clone(), provider_name: p.name.clone(), model: m, tier }
                })
            })
            .collect();
        // internet: right of the agent, ability of the provider, setting, and whether the conversation already runs
        let resolved = self.ai.config.resolve(&eff.provider, eff.tier, &eff.model);
        let started = !s.conversation.is_empty();
        let w = &self.ai.config.web;
        let (available, note) = if builtin {
            (false, "Dieser Agent arbeitet ohne KI.".to_string())
        } else if !base.perms.web {
            (false, "Der Agent hat kein Recht auf das Internet (Agentenverwaltung).".to_string())
        } else if !(w.search || w.fetch) {
            (false, "Websuche und Seitenabruf sind ausgeschaltet (Einstellungen › KI).".to_string())
        } else {
            match &resolved {
                Err(e) => (false, e.clone()),
                Ok(r) if !r.provider.kind.has_web() => (false, format!("„{}“ hat keine eigene Websuche.", r.provider.name)),
                Ok(_) if started => (false, "Gilt für das ganze Gespräch. Mit einem neuen Gespräch lässt es sich ändern.".to_string()),
                Ok(_) => (true, String::new()),
            }
        };
        let on = if started { s.web.as_ref().is_some_and(|w| w.any()) } else { eff.perms.web && resolved.as_ref().is_ok_and(|r| r.provider.kind.has_web()) && (w.search || w.fetch) };
        Ok(ChatOptions {
            choice: s.choice.clone(),
            agent_model: self.agent_label(base),
            agent_effort: base.effort.clone(),
            effective: self.agent_label(&eff),
            models,
            efforts: resolved.as_ref().map(|r| provider_efforts(r.provider.kind).to_vec()).unwrap_or_default(),
            web: WebOption { available, on, note },
            attachments: self.ai.config.attachments && !builtin,
            builtin,
            working: s.pending.is_some() || s.status == Status::Running,
        })
    }

    /// Sets the choice of the session; applies from the next request. An empty `ChatChoice` restores the agent.
    pub fn ai_chat_set(&mut self, session_id: u64, mut choice: ChatChoice) -> Result<(), String> {
        let i = self.session_index(session_id).ok_or("Sitzung gibt es nicht mehr.")?;
        let s = &self.ai.sessions[i];
        let builtin = self.ai.agents.get(s.agent).is_some_and(|a| a.builtin.is_some());
        if builtin && choice != ChatChoice::default() {
            return Err("Dieser Agent arbeitet ohne KI.".into());
        }
        if s.pending.is_some() {
            return Err("Der Agent arbeitet. Die Wahl gilt erst danach.".into());
        }
        choice.model = choice.model.trim().to_string();
        choice.effort = choice.effort.trim().to_string();
        if choice.model.is_empty() {
            choice.provider.clear();
        } else {
            match self.ai.config.provider(&choice.provider) {
                None => return Err(format!("KI-Anbieter „{}“ gibt es nicht.", choice.provider)),
                Some(p) if !p.enabled => return Err(format!("KI-Anbieter „{}“ ist ausgeschaltet.", p.name)),
                Some(_) => {}
            }
        }
        if !choice.effort.is_empty() && !EFFORTS.contains(&choice.effort.as_str()) {
            return Err(format!("Denkstufe „{}“ gibt es nicht ({}).", choice.effort, EFFORTS.join(", ")));
        }
        // internet on is the normal case (right of the agent), only "off" is a choice
        if choice.web == Some(true) {
            choice.web = None;
        }
        if choice.web != s.choice.web && !s.conversation.is_empty() {
            return Err("Das Internet gilt für das ganze Gespräch. Mit einem neuen Gespräch lässt es sich ändern.".into());
        }
        self.ai.sessions[i].choice = choice;
        self.ai.bump();
        Ok(())
    }
}
