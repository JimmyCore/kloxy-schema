//! The check gate and the AI proposal: accept as one undo step, or discard only the AI's changes.

use crate::workspace::Workspace;
use kxagents::agents::{Status, Who};
use kxai::Message;
use kxdocs::versions::{Note, VerKind};
use std::time::Instant;

impl Workspace {
    /// An AI proposal is open (see [`crate::workspace::ProposalSlot`]).
    pub fn proposal_open(&self) -> bool {
        self.doc.proposal.is_open()
    }

    /// What the gate says before accepting: `Ok` = nothing new, `Err` = the new findings.
    pub fn gate_state(&mut self) -> Result<(), Vec<String>> {
        let std = self.doc.std_load();
        let libs = self.doc.book.libraries();
        let new = match (&self.doc.proposal.current, self.doc.session.as_mut()) {
            (Some(p), Some(s)) => p.new_findings(s, std.as_ref(), libs),
            _ => Vec::new(),
        };
        if new.is_empty() {
            Ok(())
        } else {
            Err(new)
        }
    }

    pub(crate) fn gate_note(&mut self, session: usize) -> String {
        let plan = kxagents::plan::progress(&self.ai.sessions[session].plan);
        let plan_line = if plan.1 > 0 && plan.0 < plan.1 { format!(" Vom Plan sind {} von {} Schritten erledigt.", plan.0, plan.1) } else { String::new() };
        let std_part = if self.doc.std_load().is_some() { ", Firmenstandard" } else { "" };
        match self.gate_state() {
            Ok(()) => format!("Prüf-Tor: keine neuen Befunde (Konsistenz, Verbindungen{std_part}). Bereit zum Übernehmen.{plan_line}"),
            Err(new) => {
                let shown: Vec<String> = new.iter().take(4).cloned().collect();
                let more = if new.len() > shown.len() { format!(" … und {} weitere", new.len() - shown.len()) } else { String::new() };
                format!(
                    "Prüf-Tor: Übernehmen gesperrt, {} neue Befunde:\n• {}{more}\nDer Agent kann sie beheben (Nachricht an ihn) oder du verwirfst den Vorschlag.{plan_line}",
                    new.len(),
                    shown.join("\n• ")
                )
            }
        }
    }

    /// Accepts the proposal as one undo step, but only when the gate reports nothing new.
    pub fn accept_proposal(&mut self) -> Result<String, String> {
        self.accept_proposal_with(false)
    }

    /// Accepts; with `force` also when the check gate reports new findings (the user decides, the findings
    /// then stand in the history and in the check).
    pub fn accept_proposal_with(&mut self, force: bool) -> Result<String, String> {
        let Some(p) = self.doc.proposal.current.take() else { return Err("Kein Vorschlag offen.".into()) };
        let std = self.doc.std_load();
        let libs = self.doc.book.libraries();
        let new: Vec<String> = self.doc.session.as_mut().map(|s| p.new_findings(s, std.as_ref(), libs)).unwrap_or_default();
        let forced = if force && !new.is_empty() { format!(" Trotz {} neuer Befunde übernommen (z. B. {}); sie stehen in der Prüfung.", new.len(), new[0]) } else { String::new() };
        if !new.is_empty() && !force {
            let msg = format!("Übernehmen gesperrt: die Prüfung meldet {} neue Befunde, z. B. {}", new.len(), new[0]);
            if let Some(s) = self.ai.sessions.iter_mut().find(|s| s.id == p.session_id) {
                s.push(Who::System, msg.clone(), vec![]);
            }
            self.doc.proposal.current = Some(p);
            self.ai.bump();
            return Err(msg);
        }
        let c = self.doc.session.as_ref().map(|s| p.count(s)).unwrap_or_default();
        let page = p.page;
        let (agent, session_id) = (p.agent.clone(), p.session_id);
        self.doc.push_done(p.ai);
        // what the AI changed in the project file belongs to the same step
        let project = std::mem::take(&mut self.doc.proposal.project);
        self.doc.record_project(project);
        self.doc.proposal.fixed.clear();
        // tags by path (when on and not frozen): the new things get them at once, in the same step
        if self.doc.apply_tag_rule().is_some_and(|r| !r.renamed.is_empty()) {
            self.doc.touch_all();
        }
        let n = c.added;
        let extra = match (c.removed, c.changed) {
            (0, 0) => String::new(),
            (r, m) => format!(", {r} gelöscht, {m} geändert"),
        };
        self.finish_proposal_session(session_id, "Vorschlag übernommen.");
        self.doc.touch(page);
        self.ai.changed_pages.insert(page);
        // accepting is a version with the task's title (saves the schema)
        let title = self.task_title(session_id);
        let note = self.ver_note(Note { ai: true, ..Note::new(VerKind::Ki, &title, &agent) });
        self.ai.bump();
        self.release_write_waiters();
        Ok(format!("Vorschlag von {agent} übernommen ({n} neu{extra}).{forced} Rückgängig mit Strg+Z.{}", note.map(|n| format!(" {n}")).unwrap_or_default()))
    }

    /// Discards: takes back only the AI's changes; what the user drew beside them stays,
    /// also on the same pages. If the user edited objects of the AI, they stay as the user left them.
    pub fn discard_proposal(&mut self) -> Option<String> {
        let p = self.doc.proposal.current.take()?;
        let (agent, session_id, page) = (p.agent.clone(), p.session_id, p.page);
        // the discarded proposal stays as a side branch (from memory, the file stays untouched)
        let title = self.task_title(session_id);
        let warn = self.ver_note(Note { ai: true, move_head: false, ..Note::new(VerKind::Verworfen, &title, &agent) }).map(|n| format!(" {n}"));
        // taking back is not a step of the user
        let paused = self.doc.pause_step();
        let kept = self.doc.session.as_mut().map(|s| p.discard(s)).unwrap_or(0);
        let project = std::mem::take(&mut self.doc.proposal.project);
        self.doc.merge_project(&project, false);
        let typed = std::mem::take(&mut self.doc.proposal.fixed);
        if self.doc.fix_tags(&typed, false) {
            let _ = crate::plant::io::save_kp(self);
        }
        self.doc.resume_step(paused);
        self.view.clear_selection();
        self.finish_proposal_session(session_id, "Vorschlag verworfen.");
        // taking back can touch any page (e.g. new pages of the agent)
        let nums: Vec<i64> = self.doc.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default();
        for n in nums {
            self.doc.touch(n);
            self.ai.changed_pages.insert(n);
        }
        let _ = page;
        self.ai.bump();
        self.release_write_waiters();
        let kept = match kept {
            0 => String::new(),
            1 => " Ein Teil, den du danach selbst geändert hast, bleibt, wie du ihn hinterlassen hast.".into(),
            n => format!(" {n} Teile, die du danach selbst geändert hast, bleiben, wie du sie hinterlassen hast."),
        };
        Some(format!("Vorschlag von {agent} verworfen.{kept}{}", warn.unwrap_or_default()))
    }

    /// The task's title (for the version), else "Vorschlag der KI".
    pub(crate) fn task_title(&self, session_id: u64) -> String {
        // the first sentence of the first request (the title is already shortened), else the title
        self.ai
            .sessions
            .iter()
            .find(|s| s.id == session_id)
            .map(|s| s.msgs.iter().find(|m| matches!(m.who, Who::User) && !m.text.trim().is_empty()).map(|m| m.text.as_str()).unwrap_or(&s.title))
            .map(kxdocs::versions::headline)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Vorschlag der KI".into())
    }

    pub(crate) fn finish_proposal_session(&mut self, session_id: u64, note: &str) {
        if let Some(s) = self.ai.sessions.iter_mut().find(|s| s.id == session_id) {
            s.push(Who::System, note, vec![]);
            if s.status == Status::Waiting {
                s.status = Status::Done;
                s.done_at = Some(Instant::now());
            }
            // the model has seen the proposal: tell it how it ended
            s.conversation.push(Message::user_text(format!("[System] {note}")));
        }
    }
}
