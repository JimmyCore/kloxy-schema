//! Ablauf eines Auftrags (K2, docs/ki-agenten-konzept.md 3.3–3.7): Modus, Karten, Warteschlange, Kostengrenze.
//!
//! - **Modus**: Fragen und Planen lesen nur; zeichnende Werkzeuge lehnt der Kern mit einer Begründung ab. Die Werkzeugliste
//!   bleibt dabei gleich (ein Gespräch mit Werkzeugaufrufen braucht die Werkzeuge), der Modus steht im Kontext jeder Nachricht.
//!   Automatisch übernimmt einen Vorschlag selbst, wenn das Prüf-Tor nichts Neues meldet.
//! - **Karten** halten die Agentenschleife an, bis der Nutzer antwortet: Rückfrage (`ask_user`), Plan zur Freigabe
//!   (`make_plan` im Modus Planen, oder über mehrere Blätter), Kostengrenze. Ergebnisse anderer Werkzeuge derselben Runde
//!   warten in `held` und gehen zusammen mit der Antwort zurück, damit auf jeden Werkzeugaufruf genau ein Ergebnis folgt.
//! - **Warteschlange**: Was der Nutzer schickt, während der Agent arbeitet, geht danach der Reihe nach hinaus.

use super::agents::{Status, Who};
use crate::workspace::Workspace;
use msai::{Message, Part};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// nur lesen und antworten
    Ask,
    /// lesen, nachfragen, Plan zur Freigabe
    Plan,
    /// zeichnen als Vorschlag, der Nutzer übernimmt
    #[default]
    Approve,
    /// wie Approve, übernimmt selbst bei bestandenem Prüf-Tor
    Auto,
}

impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Mode::Ask => "fragen",
            Mode::Plan => "planen",
            Mode::Approve => "freigabe",
            Mode::Auto => "automatisch",
        }
    }

    pub fn from_key(k: &str) -> Option<Mode> {
        match k {
            "fragen" => Some(Mode::Ask),
            "planen" => Some(Mode::Plan),
            "freigabe" => Some(Mode::Approve),
            "automatisch" => Some(Mode::Auto),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Ask => "Fragen",
            Mode::Plan => "Planen",
            Mode::Approve => "Mit Freigabe",
            Mode::Auto => "Automatisch",
        }
    }

    /// darf Werkzeuge benutzen, die das Schema ändern
    pub fn draws(self) -> bool {
        matches!(self, Mode::Approve | Mode::Auto)
    }

    /// Zeile im Kontext jeder Nachricht an das Modell.
    pub(crate) fn context(self) -> &'static str {
        match self {
            Mode::Ask => "[Modus] Fragen: nur lesen und antworten. Ändere nichts am Schema; zeichnende Werkzeuge sind gesperrt.",
            Mode::Plan => {
                "[Modus] Planen: lies, frage bei Bedarf mit ask_user nach und schreibe den Plan mit make_plan (je Schritt das Blatt). Zeichne nicht: der Plan geht erst zur Freigabe an den Nutzer."
            }
            Mode::Approve => "[Modus] Mit Freigabe: zeichne als Vorschlag, der Nutzer übernimmt ihn.",
            Mode::Auto => "[Modus] Automatisch: zeichne als Vorschlag; besteht er das Prüf-Tor, wird er ohne Rückfrage übernommen. Prüfe darum sorgfältig.",
        }
    }
}

/// Was den Auftrag anhält, bis der Nutzer entscheidet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Card {
    /// Rückfrage des Agenten (`ask_user`); `id` = der Werkzeugaufruf, auf den die Antwort das Ergebnis ist
    Question { id: String, question: String, options: Vec<String>, multi: bool },
    /// Plan zur Freigabe (`make_plan`); die Schritte stehen im Plan der Sitzung
    Plan { id: String },
    /// Kostengrenze erreicht; `day` = die Tagesgrenze über alle Aufträge (K4), sonst die des Auftrags
    Budget {
        limit: f64,
        #[serde(default)]
        day: bool,
    },
    /// wartet auf Unteraufträge (`run_agents`, K3); `id` = der Werkzeugaufruf, auf den ihre Berichte das Ergebnis sind
    Children { id: String, children: Vec<u64> },
    /// wartet auf Schreibrecht: ein Vorschlag eines anderen Auftrags ist offen. `calls` = die noch nicht ausgeführten
    /// Werkzeugaufrufe dieser Antwort (Id, Name, Eingabe), sie laufen, sobald der Vorschlag übernommen oder verworfen ist
    Lock { calls: Vec<(String, String, Value)>, owner: String },
}

impl Card {
    /// Kurzwort für die Liste („Braucht dich“).
    pub fn need(&self) -> &'static str {
        match self {
            Card::Question { .. } => "Rückfrage",
            Card::Plan { .. } => "Plan zur Freigabe",
            Card::Budget { day: true, .. } => "Tagesgrenze",
            Card::Budget { .. } => "Kostengrenze",
            Card::Children { .. } => "wartet auf Unteraufträge",
            Card::Lock { .. } => "wartet auf Schreibrecht",
        }
    }
}

/// Werkzeuge, die nur lesen oder den Ablauf steuern; alle anderen ändern das Schema.
pub(crate) const READ_TOOLS: [&str; 18] = [
    "page_styles",
    "list_pages",
    "get_page",
    "search_symbols",
    "get_symbol",
    "check_consistency",
    "check_standard",
    "list_field_devices",
    "make_plan",
    "plan_step",
    "ask_user",
    "list_typicals",
    "list_plants",
    "list_symbol_libraries",
    "preview_symbol_import",
    "search_article_master",
    "preview_price_list",
    "read_list",
];

/// Rückfrage aus der Eingabe von `ask_user`.
pub(crate) fn parse_question(id: &str, input: &Value) -> Result<Card, String> {
    let q = input.get("question").and_then(|v| v.as_str()).map(str::trim).filter(|t| !t.is_empty()).ok_or("Parameter 'question' fehlt")?;
    let options: Vec<String> = input
        .get("options")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|o| o.as_str()).map(|o| o.trim().chars().take(60).collect::<String>()).filter(|o| !o.is_empty()).take(6).collect())
        .unwrap_or_default();
    Ok(Card::Question { id: id.to_string(), question: q.chars().take(500).collect(), options, multi: input.get("multi").and_then(|v| v.as_bool()).unwrap_or(false) })
}

/// Antwort des Nutzers auf eine Karte.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum Answer {
    /// Rückfrage beantworten (Knopf oder eigener Text)
    Reply { text: String },
    /// Plan ausführen
    Run,
    /// Plan ändern lassen
    Change { text: String },
    /// Plan verwerfen
    Discard,
    /// Kostengrenze anheben und weiterarbeiten
    Continue,
    /// an der Kostengrenze anhalten
    Stop,
}

/// Neue Grenze nach „Weiter“: verdoppeln, bis sie über den Kosten liegt (ohne Grenze bleibt es ohne).
pub(crate) fn raised(limit: f64, cost: f64) -> f64 {
    if limit <= 0.0 {
        return 0.0;
    }
    let mut l = limit;
    while l <= cost {
        l *= 2.0;
    }
    l
}

impl Workspace {
    /// Modus eines Auftrags ändern. Automatisch nur, wenn die Einstellungen es erlauben.
    pub fn ai_set_mode(&mut self, session: u64, mode: &str) -> Result<(), String> {
        let m = Mode::from_key(mode).ok_or_else(|| format!("Modus „{mode}“ gibt es nicht."))?;
        if m == Mode::Auto && !crate::base::settings::with(|s| s.tasks.allow_auto) {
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

    /// Kostengrenze eines Auftrags in Dollar (0 = keine).
    pub fn ai_set_limit(&mut self, session: u64, limit: f64) -> Result<(), String> {
        let i = self.session_index(session).ok_or("Den Auftrag gibt es nicht mehr.")?;
        if !limit.is_finite() || limit < 0.0 {
            return Err("Die Grenze muss eine Zahl ab 0 sein.".into());
        }
        self.ai.sessions[i].limit = (limit * 100.0).round() / 100.0;
        self.ai.bump();
        Ok(())
    }

    /// Eine vorgemerkte Nachricht aus der Warteschlange nehmen; liefert ihren Text (zum Bearbeiten).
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

    /// Antwort auf die offene Karte eines Auftrags.
    pub fn ai_answer(&mut self, session: u64, answer: Answer, page: i64) -> Result<(), String> {
        let i = self.session_index(session).ok_or("Den Auftrag gibt es nicht mehr.")?;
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
                // das Ergebnis gehört ins Gespräch (jeder Aufruf braucht eines), eine weitere Anfrage braucht es nicht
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
                // alle Unteraufträge anhalten; die Berichte gehen danach wie gewohnt an den Auftrag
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

    /// Ergebnis für den angehaltenen Werkzeugaufruf `id`, zusammen mit den wartenden Ergebnissen, und weiter.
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

    /// Nächste Nachricht der Warteschlange senden (nach dem Ende einer Runde ohne offene Karte).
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_are_read_and_limited() {
        let c = parse_question("t1", &json!({"question": " 1~ oder 3~? ", "options": ["1~", " 3~ ", "", 4]})).unwrap();
        assert_eq!(c, Card::Question { id: "t1".into(), question: "1~ oder 3~?".into(), options: vec!["1~".into(), "3~".into()], multi: false });
        assert!(parse_question("t", &json!({"question": "  "})).is_err());
        assert_eq!(c.need(), "Rückfrage");
    }

    #[test]
    fn the_limit_doubles_until_it_is_above_the_cost() {
        assert_eq!(raised(2.0, 2.1), 4.0);
        assert_eq!(raised(2.0, 9.0), 16.0);
        assert_eq!(raised(0.0, 9.0), 0.0);
    }

    #[test]
    fn modes_round_trip() {
        for m in [Mode::Ask, Mode::Plan, Mode::Approve, Mode::Auto] {
            assert_eq!(Mode::from_key(m.key()), Some(m));
        }
        assert!(!Mode::Plan.draws() && Mode::Auto.draws());
    }
}
