//! Workspace side of a task's course: modes, cards and the queue applied to running sessions.

use crate::workspace::Workspace;
use kxagents::agents::{Status, Who};
use kxagents::flow::*;
use kxai::{Message, Part};
use serde_json::{json, Value};

impl Workspace {
    /// Changes the mode of a task. Automatically only if the settings allow it.
    pub fn ai_set_mode(&mut self, session: u64, mode: &str) -> Result<(), String> {
        let m = Mode::from_key(mode).ok_or_else(|| format!("Modus „{mode}“ gibt es nicht."))?;
        if m == Mode::Auto && !crate::base::settings::TASKS_ALLOW_AUTO.value() {
            return Err("„Automatisch“ ist in den Einstellungen ausgeschaltet (Einstellungen › KI).".into());
        }
        let i = self.session_index(session).ok_or("Den Auftrag gibt es nicht mehr.")?;
        let agent = self.ai.agents.get(self.ai.sessions[i].agent).cloned();
        if m.draws() && agent.is_some_and(|a| !(a.perms.draw || a.perms.tag)) {
            return Err("Dieser Agent darf nichts ändern: nur Fragen oder Planen.".into());
        }
        self.ai.sessions[i].mode = m;
        self.ai.bump();
        Ok(())
    }

    /// Cost limit of a task in dollars (0 = none).
    pub fn ai_set_limit(&mut self, session: u64, limit: f64) -> Result<(), String> {
        let i = self.session_index(session).ok_or("Den Auftrag gibt es nicht mehr.")?;
        if !limit.is_finite() || limit < 0.0 {
            return Err("Die Grenze muss eine Zahl ab 0 sein.".into());
        }
        self.ai.sessions[i].limit = (limit * 100.0).round() / 100.0;
        self.ai.bump();
        Ok(())
    }

    /// Takes a queued message out of the queue; returns its text (for editing).
    pub fn ai_queue_remove(&mut self, session: u64, index: usize) -> Result<String, String> {
        let i = self.session_index(session).ok_or("Den Auftrag gibt es nicht mehr.")?;
        let q = &mut self.ai.sessions[i].queue;
        if index >= q.len() {
            return Err("Diese Nachricht wartet nicht mehr.".into());
        }
        let t = q.remove(index);
        self.ai.bump();
        Ok(t)
    }

    /// Answer to the open card of a task.
    pub fn ai_answer(&mut self, session: u64, answer: Answer, page: i64) -> Result<(), String> {
        let i = self.session_index(session).ok_or("Den Auftrag gibt es nicht mehr.")?;
        self.ensure_task_project(i)?;
        let card = self.ai.sessions[i].card.clone().ok_or("Es wartet nichts auf eine Antwort.")?;
        let _ = page;
        match (card, answer) {
            (Card::Question { id, .. }, Answer::Reply { text }) => {
                let text = text.trim().to_string();
                if text.is_empty() {
                    return Err("Die Antwort ist leer.".into());
                }
                self.ai.sessions[i].push(Who::User, text.clone(), vec![]);
                self.resume_with(i, &id, json!({ "answer": text }));
            }
            (Card::Plan { id }, Answer::Run) => {
                let s = &mut self.ai.sessions[i];
                let mut note = "Plan freigegeben. Führe ihn jetzt aus und hake die Schritte mit plan_step ab.".to_string();
                if !s.mode.draws() {
                    s.mode = Mode::Approve;
                    note.push_str(" Der Modus ist jetzt „Mit Freigabe“: du darfst zeichnen.");
                }
                s.push(Who::System, "Plan freigegeben.", vec![]);
                self.resume_with(i, &id, json!({ "ok": true, "approved": true, "next": note }));
            }
            (Card::Plan { id }, Answer::Change { text }) => {
                let text = text.trim().to_string();
                if text.is_empty() {
                    return Err("Was soll am Plan anders werden?".into());
                }
                self.ai.sessions[i].push(Who::User, text.clone(), vec![]);
                self.resume_with(i, &id, json!({ "ok": true, "approved": false, "change": text, "next": "Der Nutzer will den Plan ändern. Schreibe einen neuen Plan mit make_plan." }));
            }
            (Card::Plan { id }, Answer::Discard) => {
                let s = &mut self.ai.sessions[i];
                s.plan.clear();
                s.plan_pages.clear();
                s.push(Who::System, "Plan verworfen.", vec![]);
                // the result belongs in the conversation (every call needs one), a further request does not need it
                let mut held = std::mem::take(&mut s.held);
                held.push(Part::ToolResult { id, content: json!({ "approved": false, "discarded": true, "next": "Plan verworfen. Zeichne nichts." }).to_string(), is_error: false });
                s.conversation.push(Message::tool_results(held));
                s.card = None;
                s.status = Status::Done;
                s.done_at = Some(std::time::Instant::now());
                self.ai.bump();
            }
            (Card::Budget { day: true, .. }, Answer::Continue) => {
                let l = self.raise_day_limit();
                let s = &mut self.ai.sessions[i];
                s.card = None;
                s.status = Status::Running;
                s.push(Who::System, format!("Tagesgrenze für heute auf {l:.2} $ angehoben."), vec![]);
                self.ai.bump();
                self.send_round(i);
            }
            (Card::Budget { .. }, Answer::Continue) => {
                let s = &mut self.ai.sessions[i];
                s.limit = raised(s.limit, s.cost);
                s.card = None;
                s.status = Status::Running;
                let l = s.limit;
                s.push(Who::System, format!("Kostengrenze auf {l:.2} $ angehoben."), vec![]);
                self.ai.bump();
                self.send_round(i);
            }
            (Card::Budget { limit, day }, Answer::Stop) => {
                let s = &mut self.ai.sessions[i];
                s.card = None;
                let what = if day { "Tagesgrenze" } else { "Kostengrenze" };
                s.push(Who::System, format!("Angehalten an der {what} ({limit:.2} $)."), vec![]);
                self.finish_task(i);
                self.ai.bump();
            }
            (Card::Children { children, .. }, Answer::Stop) => {
                // stop all subtasks; the reports then go to the task as usual
                for c in children {
                    self.ai_stop(c);
                }
                self.check_children();
            }
            (Card::Lock { calls, .. }, Answer::Stop) => {
                let s = &mut self.ai.sessions[i];
                let mut held = std::mem::take(&mut s.held);
                for (id, _, _) in calls {
                    held.push(Part::ToolResult { id, content: "Abgebrochen: der Nutzer wollte nicht auf das Schreibrecht warten.".into(), is_error: true });
                }
                s.conversation.push(Message::tool_results(held));
                s.card = None;
                s.push(Who::System, "Warten auf Schreibrecht abgebrochen.", vec![]);
                s.status = Status::Done;
                s.done_at = Some(std::time::Instant::now());
                self.ai.bump();
            }
            (c, a) => return Err(format!("Diese Antwort ({a:?}) passt nicht zur offenen Frage ({}).", c.need())),
        }
        Ok(())
    }

    /// Result for the paused tool call `id`, together with the waiting results, and carry on.
    pub(crate) fn resume_with(&mut self, i: usize, id: &str, result: Value) {
        let s = &mut self.ai.sessions[i];
        let mut held = std::mem::take(&mut s.held);
        held.push(Part::ToolResult { id: id.to_string(), content: result.to_string(), is_error: false });
        s.conversation.push(Message::tool_results(held));
        s.card = None;
        s.status = Status::Running;
        s.done_at = None;
        self.ai.bump();
        self.send_round(i);
    }

    /// Sends the next message of the queue (after the end of a round without an open card).
    pub(crate) fn drain_queue(&mut self, i: usize) {
        let s = &mut self.ai.sessions[i];
        if s.card.is_some() || s.pending.is_some() || s.queue.is_empty() {
            return;
        }
        let text = s.queue.remove(0);
        let (id, page) = (s.id, s.ctx_page);
        if let Err(e) = self.ai_send(id, &text, page) {
            if let Some(s) = self.ai.sessions.iter_mut().find(|s| s.id == id) {
                s.push(Who::System, format!("Vorgemerkte Nachricht nicht gesendet: {e}"), vec![]);
            }
        }
    }
}
