//! Agentenschleife: senden (streamend oder am Stück), Werkzeuge ausführen, weiter bis fertig. Dazu Vorschlag übernehmen/verwerfen.

use super::agents::{Agent, Item, Status, Who};
use super::flow::{Card, Mode};
use crate::workspace::Workspace;
use msai::{Message, Part};
use msproject::agent_tools::{self as tools, ToolCtx};
use std::sync::mpsc::TryRecvError;
use std::time::Instant;

const MAX_ROUNDS: u32 = 40;
/// Raster für Koordinaten der Werkzeuge (wie msedit)
const GRID: f64 = 10.0;
/// Höchstens so viele Zeilen `changes` je Werkzeugergebnis (der Rest als Zahl).
const CHANGE_LINES: usize = 25;

pub struct Access {
    pub provider: msai::ProviderConfig,
    pub model: String,
    pub key: Option<String>,
}

impl Workspace {
    // ------------------------------------------------------------ Sitzungen

    pub(crate) fn session_index(&self, id: u64) -> Option<usize> {
        self.ai.sessions.iter().position(|s| s.id == id)
    }

    /// Anbieter, Modell und Schlüssel, mit denen `agent` arbeitet.
    pub fn ai_access(&self, agent: &Agent) -> Result<Access, String> {
        let r = self.ai.config.resolve(&agent.provider, agent.tier, &agent.model)?;
        let mut key = msai::secrets::key_for(&r.provider);
        if key.is_none() && r.provider.id == "anthropic" && !self.ai.legacy_key.trim().is_empty() {
            key = Some(self.ai.legacy_key.trim().to_string());
        }
        if key.is_none() && r.provider.kind.key_required() {
            return Err(format!("Kein API-Schlüssel für „{}“. Einrichten unter KI › KI-Zugang.", r.provider.name));
        }
        Ok(Access { provider: r.provider, model: r.model, key })
    }

    pub fn ai_busy(&self) -> bool {
        self.ai.sessions.iter().any(|s| s.pending.is_some())
    }

    /// Nachricht des Nutzers an eine Sitzung; `page` ist das Blatt, das er gerade sieht.
    pub fn ai_send(&mut self, session_id: u64, text: &str, page: i64) -> Result<(), String> {
        let i = self.session_index(session_id).ok_or("Sitzung gibt es nicht mehr.")?;
        let mut text = text.trim().to_string();
        if text.is_empty() {
            // nur Anhänge: der Auftrag steht in den Dateien
            if self.ai.sessions[i].files.is_empty() {
                return Ok(());
            }
            text = "Siehe Anhang.".into();
        }
        // arbeitet der Agent, kommt die Nachricht in die Warteschlange (K2)
        if self.ai.sessions[i].pending.is_some() {
            let s = &mut self.ai.sessions[i];
            if s.queue.len() >= 5 {
                return Err("Es warten schon 5 Nachrichten. Bitte warten, bis der Agent fertig ist.".into());
            }
            s.queue.push(text);
            self.ai.bump();
            return Ok(());
        }
        // eine offene Karte: der Text ist die Antwort darauf
        match self.ai.sessions[i].card.clone() {
            Some(Card::Question { .. }) => return self.ai_answer(session_id, super::flow::Answer::Reply { text }, page),
            Some(Card::Plan { .. }) => return self.ai_answer(session_id, super::flow::Answer::Change { text }, page),
            Some(Card::Budget { limit, day }) => return Err(format!("{} von {limit:.2} $ erreicht: erst „Weiter“ oder „Anhalten“ wählen.", if day { "Tagesgrenze" } else { "Kostengrenze" })),
            Some(Card::Children { .. }) => return Err("Der Auftrag wartet auf seine Unteraufträge. Anhalten über die Karte.".into()),
            Some(Card::Lock { owner, .. }) => return Err(format!("Der Auftrag wartet auf Schreibrecht (Vorschlag von {owner} ist offen). Abbrechen über die Karte.")),
            None => {}
        }
        {
            let s = &self.ai.sessions[i];
            if s.limit > 0.0 && s.cost >= s.limit {
                return Err(format!("Kostengrenze von {:.2} $ erreicht ({:.2} $ verbraucht). Grenze im Modus-Menü anheben.", s.limit, s.cost));
            }
        }
        if let Some(l) = self.day_hit() {
            let cost = self.ledger().cost;
            return Err(format!("Tagesgrenze von {l:.2} $ erreicht ({cost:.2} $ heute). Grenze unter Einstellungen › KI anheben."));
        }
        {
            let s = &mut self.ai.sessions[i];
            if s.msgs.is_empty() {
                s.title = super::tasks::title_from(&text);
            }
            s.push(Who::User, text.clone(), vec![]);
        }
        self.ai.bump();
        let agent = self.ai.agents.get(self.ai.sessions[i].agent).cloned().ok_or("Agent gibt es nicht mehr.")?;
        // der Prüfer ohne KI: Projekt auf Konsistenz prüfen
        if agent.builtin.as_deref() == Some("check") {
            let s = &mut self.ai.sessions[i];
            match self.session.as_ref().filter(|x| x.project().is_some()) {
                None => s.push(Who::System, "Kein Projekt (.ewf) geöffnet. Der Prüfer arbeitet auf Projekten.", vec![]),
                Some(ms) => {
                    let pages = ms.page_list().len();
                    let findings = ms.check();
                    if findings.is_empty() {
                        s.push(Who::Agent, format!("{pages} Blätter geprüft. Keine Auffälligkeiten."), vec![]);
                    } else {
                        let items: Vec<Item> = findings.iter().take(300).map(|t| Item { warn: true, text: t.clone() }).collect();
                        s.push(Who::Agent, format!("{pages} Blätter geprüft, {} Hinweise:", findings.len()), items);
                    }
                    s.status = Status::Done;
                    s.done_at = Some(Instant::now());
                }
            }
            self.ai.bump();
            return Ok(());
        }
        // die Wahl des Nutzers für diese Sitzung (Modell, Denkstufe, Internet) übersteuert den Agenten
        let agent = self.effective_agent(i).unwrap_or(agent);
        if let Err(e) = self.ai_access(&agent) {
            self.ai.sessions[i].push(Who::System, e.clone(), vec![]);
            self.ai.bump();
            return Err(e);
        }
        if (agent.perms.draw || agent.perms.tag) && self.session.is_none() {
            self.ai.sessions[i].push(Who::System, "Kein Dokument geöffnet.", vec![]);
            self.ai.bump();
            return Err("Kein Dokument geöffnet.".into());
        }
        if self.ai.sessions[i].conversation.is_empty() {
            // ein Blatt, das es nicht gibt (0: die Oberfläche hat noch keines gemeldet), wäre der Ort aller Werkzeuge:
            // dann das zuletzt gewählte oder das erste Blatt
            self.ai.sessions[i].ctx_page = self.valid_page(page);
        }
        // nach einem Neustart: das Modell soll wissen, dass der Stand von damals nicht mehr gilt
        let resumed = self.ai.sessions[i].status == Status::Interrupted;
        let page = self.ai.sessions[i].ctx_page;
        // Handles gewählter Geräte helfen dem Agenten, sie zu nennen
        let sel = self.sel_ids();
        let handles: Vec<u64> =
            self.session.as_ref().and_then(|s| s.model(page)).map(|m| m.devices.iter().filter(|d| sel.contains(&d.id)).map(|d| msformat::model::handle(d.id)).collect()).unwrap_or_default();
        let mut ctx = if resumed {
            "[System] kloxy.ai wurde neu gestartet. Ein Vorschlag von vorher ist nicht mehr im Blatt; lies das Blatt neu, bevor du weiterarbeitest.\n".to_string()
        } else {
            String::new()
        };
        // die Zentrale arbeitet ohne Modus (sie zeichnet nie selbst)
        if !agent.perms.dispatch {
            ctx.push_str(self.ai.sessions[i].mode.context());
            ctx.push('\n');
        }
        ctx.push_str(&format!("[Kontext] Blatt des Nutzers: {page}."));
        if !handles.is_empty() {
            ctx.push_str(&format!(" Ausgewählte Geräte (Handles): {handles:?}."));
        }
        // Auftragsmappe: der Stand des Blatts geht mit jeder Nachricht mit, der Blattaufbau einmal in den Systemprompt
        // (beides erspart dem Agenten Leserunden, und er weiss von Anfang an, was wohin gehört)
        let draws = (agent.perms.draw || agent.perms.tag) && !agent.perms.dispatch;
        if draws {
            let state = self.page_state_line(page);
            ctx.push_str(&state);
        }
        let brief = if self.ai.sessions[i].conversation.is_empty() && agent.perms.draw && !agent.perms.dispatch { Some(self.agent_brief(i, page)) } else { None };
        let web = self.ai_access(&agent).ok().map(|a| self.ai.config.web.tools(agent.perms.web && a.provider.kind.has_web()));
        let attach_ok = self.ai.config.attachments;
        let s = &mut self.ai.sessions[i];
        if s.conversation.is_empty() {
            s.web = web;
            s.sys_page = page;
            s.may_delegate = false;
            s.brief = brief.unwrap_or_default();
        }
        // Anhänge gehen mit dieser Nachricht; die Chips der Eingabe sind danach leer
        let files = std::mem::take(&mut s.files);
        let files = if attach_ok { files } else { Vec::new() };
        if let Some(m) = s.msgs.iter_mut().rev().find(|m| m.who == Who::User) {
            m.files = files.iter().map(|f| format!("{} ({})", f.name, f.size_label())).collect();
        }
        let msg = Message::user_with(format!("{ctx}\n\n{text}"), files);
        // endete das Gespräch mit einer Nutzer-Nachricht (abgebrochen, unterbrochen), gehört die neue dazu: die Rollen wechseln sich ab
        match s.conversation.last_mut() {
            Some(last) if last.role == msai::Role::User => {
                for p in msg.parts {
                    // Text an Text anhängen, sonst machen manche Anbieter zwei Nachrichten daraus
                    match (last.parts.last_mut(), p) {
                        (Some(Part::Text(t)), Part::Text(n)) => {
                            t.push_str("\n\n");
                            t.push_str(&n);
                        }
                        (_, p) => last.parts.push(p),
                    }
                }
            }
            _ => s.conversation.push(msg),
        }
        s.rounds = 0;
        s.status = Status::Running;
        s.done_at = None;
        self.send_round(i);
        Ok(())
    }

    pub(crate) fn send_round(&mut self, i: usize) {
        let title = self.session.as_ref().map(|s| s.title()).unwrap_or_default();
        let Some(agent) = self.effective_agent(i) else { return };
        let access = match self.ai_access(&agent) {
            Ok(a) => a,
            Err(e) => {
                let s = &mut self.ai.sessions[i];
                s.push(Who::System, e, vec![]);
                s.status = Status::Ready;
                self.ai.bump();
                return;
            }
        };
        let s = &self.ai.sessions[i];
        let web = s.web.clone().unwrap_or_default();
        // Rolle: Unterauftrag mit Bereich = Helfer; Auftraggeber mit Recht „Unteraufträge“ = Leiter (mit seinem Team)
        let team = if agent.perms.delegate && s.parent.is_none() { Some(self.team_text(agent.id)) } else { None };
        let lead_name = s.parent.and_then(|p| self.ai.sessions.iter().find(|x| x.id == p)).and_then(|p| self.ai.agents.get(p.agent)).map(|a| a.name.clone()).unwrap_or_default();
        let role = match (s.area, &team) {
            (Some(area), _) if s.parent.is_some() => super::prompt::Role::Helper { name: &s.title, area, lead: &lead_name },
            (_, Some(t)) => super::prompt::Role::Lead { team: t },
            _ => super::prompt::Role::Solo,
        };
        let abilities = super::prompt::Abilities { web: web.any(), reads_pdf: access.provider.kind.reads_pdf(), draw: agent.perms.draw };
        let (system, tools) = if agent.perms.dispatch {
            (self.dispatch_prompt(i, &agent.prompt), super::dispatch::tool_specs())
        } else {
            (super::prompt::system_prompt(&agent.prompt, &title, s.sys_page, abilities, role, &s.brief), super::prompt::tool_specs(&agent.perms, role))
        };
        let s = &self.ai.sessions[i];
        let req = msai::ChatRequest { model: access.model.clone(), effort: agent.effort.clone(), system, tools, messages: s.conversation.clone(), max_tokens: 16000, web };
        let backend = msai::connect(&access.provider, access.key);
        let s = &mut self.ai.sessions[i];
        s.clear_live();
        if access.provider.stream {
            let st = msai::spawn_stream(backend, req, || {});
            s.stream_rx = Some(st.deltas);
            s.pending = Some(st.done);
        } else {
            s.pending = Some(msai::spawn(backend, req, || {}));
        }
        s.used_model = format!("{} / {}", access.provider.name, access.model);
        s.pending_access = Some((access.provider, access.model));
        self.ai.bump();
    }

    /// Abgeschlossene Anfragen einsammeln und Fragmente des Stroms übernehmen. Aufruf alle paar Millisekunden.
    pub fn poll_ai(&mut self) {
        for i in 0..self.ai.sessions.len() {
            let Some(rx) = &self.ai.sessions[i].pending else { continue };
            // Ergebnis zuerst abfragen, dann Fragmente leeren: alle Fragmente liegen vor dem Ergebnis im Kanal
            let polled = rx.try_recv();
            if self.ai.sessions[i].drain_stream() {
                self.ai.bump();
            }
            match polled {
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    let s = &mut self.ai.sessions[i];
                    s.pending = None;
                    let partial = std::mem::take(&mut s.live);
                    s.clear_live();
                    if !partial.trim().is_empty() {
                        s.push(Who::Agent, partial, vec![]);
                    }
                    s.status = Status::Ready;
                    s.push(Who::System, "Die Anfrage wurde unerwartet abgebrochen.", vec![]);
                    self.ai.bump();
                }
                Ok(outcome) => {
                    let s = &mut self.ai.sessions[i];
                    s.pending = None;
                    let partial = std::mem::take(&mut s.live);
                    s.clear_live();
                    if outcome.is_err() && !partial.trim().is_empty() {
                        s.push(Who::Agent, partial, vec![]);
                    }
                    self.handle_reply(i, outcome);
                    self.ai.bump();
                }
            }
        }
        self.after_poll();
    }

    /// Nach `poll_ai` und `ai_stop`: wartende Auftraggeber bekommen die Berichte fertiger Unteraufträge.
    fn after_poll(&mut self) {
        self.check_children();
        self.notify_dispatch();
    }

    /// Der Nutzer bricht die laufende Anfrage ab: die Antwort wird nicht mehr beachtet.
    pub fn ai_stop(&mut self, session_id: u64) {
        let Some(i) = self.session_index(session_id) else { return };
        let s = &mut self.ai.sessions[i];
        if s.pending.take().is_some() {
            s.stream_rx = None;
            let partial = std::mem::take(&mut s.live);
            s.clear_live();
            if !partial.trim().is_empty() {
                s.push(Who::Agent, partial, vec![]);
            }
            s.push(Who::System, "Abgebrochen.", vec![]);
            self.finish_task(i);
            self.ai.bump();
        }
        self.after_poll();
    }

    /// Sitzung zurücksetzen (neues Gespräch); ein offener Vorschlag dieser Sitzung wird verworfen.
    pub fn ai_reset(&mut self, session_id: u64) {
        let Some(i) = self.session_index(session_id) else { return };
        if self.ai.proposal.as_ref().map(|p| p.session_id) == Some(session_id) {
            self.discard_proposal();
        }
        let name = self.ai.agents.get(self.ai.sessions[i].agent).map(|a| a.name.clone()).unwrap_or_default();
        self.ai.sessions[i].pending = None;
        self.ai.sessions[i].stream_rx = None;
        self.ai.sessions[i].reset(&name);
        self.ai.bump();
    }

    fn handle_reply(&mut self, i: usize, outcome: msai::Outcome) {
        let access = self.ai.sessions[i].pending_access.take();
        let reply = match outcome {
            Ok(r) => r,
            Err(e) => {
                let open = self.ai.proposal.as_ref().map(|p| p.session_id) == Some(self.ai.sessions[i].id);
                let s = &mut self.ai.sessions[i];
                s.push(Who::System, e.to_string(), vec![]);
                s.status = if open { Status::Waiting } else { Status::Ready };
                return;
            }
        };
        {
            let s = &mut self.ai.sessions[i];
            s.tokens.0 += reply.usage.input_total();
            s.tokens.1 += reply.usage.output;
            let c = access.and_then(|(p, m)| msai::pricing::cost(&p, &m, &reply.usage));
            match c {
                Some(c) => s.cost += c,
                None => s.cost_unknown = true,
            }
            if !reply.message.parts.is_empty() {
                s.conversation.push(reply.message.clone());
            }
            if let Some(c) = c {
                self.add_day_cost(c);
            }
        }
        let text = reply.message.text();
        let uses = reply.message.tool_calls();
        let web_items = web_steps(&reply.message);
        let sources = super::chat::sources_of(&reply.message);

        // lange Websuche unterbrochen: dieselbe Anfrage erneut, der Anbieter macht weiter
        if reply.stop == msai::Stop::Pause {
            let s = &mut self.ai.sessions[i];
            if !text.is_empty() || !web_items.is_empty() {
                s.push_cited(text, web_items, sources.clone());
            }
            s.rounds += 1;
            if s.rounds >= MAX_ROUNDS {
                s.push(Who::System, "Abgebrochen: zu viele Schritte in einer Aufgabe.", vec![]);
                self.finish_task(i);
            } else {
                self.send_round(i);
            }
            return;
        }

        if reply.stop == msai::Stop::ToolUse && !uses.is_empty() {
            let mut results: Vec<Part> = Vec::new();
            let mut items: Vec<Item> = web_items;
            let mut card: Option<Card> = None;
            let mut subs: Option<Vec<super::team::Sub>> = None;
            let is_child = self.ai.sessions[i].parent.is_some();
            let calls = uses;
            let mut k = 0;
            while k < calls.len() {
                let (id, name, input) = calls[k].clone();
                k += 1;
                if name == "run_agents" {
                    let may = !is_child && self.ai.agents.get(self.ai.sessions[i].agent).is_some_and(|a| a.perms.delegate);
                    match (may, card.is_none(), self.parse_subs(i, &input)) {
                        (false, _, _) => results.push(Part::ToolResult { id, content: "Du darfst keine Unteraufträge vergeben.".into(), is_error: true }),
                        (true, false, _) => results.push(Part::ToolResult { id, content: "run_agents allein in einer Antwort aufrufen (es wartet schon etwas).".into(), is_error: true }),
                        (true, true, Err(e)) => {
                            items.push(Item { warn: true, text: format!("{}: {e}", tool_word("run_agents")) });
                            results.push(Part::ToolResult { id, content: e, is_error: true });
                        }
                        (true, true, Ok(v)) => {
                            items.push(Item { warn: false, text: format!("{} Unteraufträge vergeben", v.len()) });
                            subs = Some(v);
                            card = Some(Card::Children { id, children: Vec::new() });
                        }
                    }
                    continue;
                }
                if name == "ask_user" && is_child {
                    results.push(Part::ToolResult {
                        id,
                        content: "Als Unterauftrag kannst du nicht nachfragen: entscheide selbst oder nenne die offene Frage in deinem Bericht.".into(),
                        is_error: true,
                    });
                    continue;
                }
                // ein fremder Vorschlag ist offen: warten statt Fehler (die übrigen Aufrufe laufen danach)
                if super::team::writes(&name) && card.is_none() {
                    if let Some(owner) = self.write_blocked(i) {
                        items.push(Item { warn: false, text: format!("Wartet auf Schreibrecht (Vorschlag von {owner})") });
                        card = Some(Card::Lock { calls: calls[k - 1..].to_vec(), owner });
                        break;
                    }
                }
                if name == "ask_user" {
                    // eine Rückfrage hält an; eine zweite in derselben Antwort bekommt sofort Bescheid
                    match (card.is_none(), super::flow::parse_question(&id, &input)) {
                        (true, Ok(c)) => {
                            items.push(Item { warn: false, text: "Rückfrage an dich".into() });
                            card = Some(c);
                        }
                        (_, Err(e)) => {
                            items.push(Item { warn: true, text: format!("{}: {e}", tool_word("ask_user")) });
                            results.push(Part::ToolResult { id, content: e, is_error: true });
                        }
                        (false, Ok(_)) => results.push(Part::ToolResult { id, content: "Nur eine Rückfrage zugleich. Warte auf die Antwort auf die erste.".into(), is_error: true }),
                    }
                    continue;
                }
                self.tool_step(i, id.clone(), &name, &input, &mut results, &mut items);
                // ein Plan, der freigegeben werden muss: sein Ergebnis wartet auf den Nutzer
                let ok = matches!(results.last(), Some(Part::ToolResult { is_error: false, .. }));
                if name == "make_plan" && ok && card.is_none() && !is_child && self.plan_needs_approval(i) {
                    results.pop();
                    items.push(Item { warn: false, text: "Plan zur Freigabe".into() });
                    card = Some(Card::Plan { id });
                }
            }
            let s = &mut self.ai.sessions[i];
            s.push_cited(text, items, sources);
            if let Some(c) = card {
                s.held = results;
                s.card = Some(c);
                s.status = Status::Waiting;
                s.done_at = None;
                if let Some(v) = subs {
                    let ids = self.start_children(i, v);
                    if let Some(Card::Children { children, .. }) = self.ai.sessions[i].card.as_mut() {
                        *children = ids;
                    }
                    // Unteraufträge ohne KI (Prüfer) sind sofort fertig
                    self.check_children();
                }
                return;
            }
            s.conversation.push(Message::tool_results(results));
            s.rounds += 1;
            if s.rounds >= MAX_ROUNDS {
                s.push(Who::System, "Abgebrochen: zu viele Schritte in einer Aufgabe. Ein bisheriger Vorschlag bleibt zur Prüfung stehen.", vec![]);
                self.finish_task(i);
            } else if let Some(stop) = self.budget_hit(i) {
                let s = &mut self.ai.sessions[i];
                match stop {
                    // ein Unterauftrag hält an der Grenze seines Auftraggebers einfach an
                    None => {
                        s.push(Who::System, "Angehalten: die Kostengrenze des Auftrags ist erreicht.", vec![]);
                        self.finish_task(i);
                    }
                    Some(limit) => {
                        let cost = self.tree_cost(i);
                        let s = &mut self.ai.sessions[i];
                        s.push(Who::System, format!("Kostengrenze von {limit:.2} $ erreicht ({cost:.2} $ verbraucht, mit Unteraufträgen)."), vec![]);
                        s.card = Some(Card::Budget { limit, day: false });
                        s.status = Status::Waiting;
                    }
                }
            } else if let Some(limit) = self.day_hit() {
                let cost = self.ledger().cost;
                let s = &mut self.ai.sessions[i];
                if s.parent.is_some() {
                    s.push(Who::System, "Angehalten: die Tagesgrenze ist erreicht.", vec![]);
                    self.finish_task(i);
                } else {
                    s.push(Who::System, format!("Tagesgrenze von {limit:.2} $ erreicht ({cost:.2} $ heute, alle Aufträge)."), vec![]);
                    s.card = Some(Card::Budget { limit, day: true });
                    s.status = Status::Waiting;
                }
            } else {
                self.send_round(i);
            }
            return;
        }

        let s = &mut self.ai.sessions[i];
        if !text.is_empty() || !web_items.is_empty() {
            s.push_cited(text, web_items, sources);
        }
        match reply.stop {
            msai::Stop::MaxTokens => s.push(Who::System, "Die Antwort wurde wegen der Längenbegrenzung abgeschnitten. Die Aufgabe in kleinere Schritte teilen.", vec![]),
            msai::Stop::Refusal => s.push(Who::System, "Die Anfrage wurde vom Anbieter abgelehnt.", vec![]),
            _ => {}
        }
        self.finish_task(i);
        self.drain_queue(i);
    }

    /// Kostengrenze erreicht? `Some(Some(limit))` = dieser Auftrag hält mit Karte an; `Some(None)` = ein Unterauftrag, dessen
    /// Auftraggeber an der Grenze ist (er hält ohne Karte an); `None` = weiter.
    fn budget_hit(&self, i: usize) -> Option<Option<f64>> {
        let s = &self.ai.sessions[i];
        match s.parent.and_then(|p| self.session_index(p)) {
            Some(pi) => {
                let l = self.ai.sessions[pi].limit;
                (l > 0.0 && self.tree_cost(pi) >= l).then_some(None)
            }
            None => (s.limit > 0.0 && self.tree_cost(i) >= s.limit).then_some(Some(s.limit)),
        }
    }

    /// Muss der eben geschriebene Plan erst freigegeben werden? Im Modus Planen immer; sonst, wenn er mehrere Blätter nennt
    /// und die Einstellung „Plan ab mehr als einem Blatt freigeben“ gilt.
    fn plan_needs_approval(&self, i: usize) -> bool {
        let s = &self.ai.sessions[i];
        match s.mode {
            Mode::Plan => true,
            Mode::Ask => false,
            Mode::Approve | Mode::Auto => crate::base::settings::with(|x| x.tasks.plan_multi) && super::plan::pages_named(&s.plan_pages) > 1,
        }
    }

    /// Ein Werkzeugaufruf: Ergebnis für das Modell und Zeile für den Chat.
    pub(crate) fn tool_step(&mut self, i: usize, id: String, name: &str, input: &serde_json::Value, results: &mut Vec<Part>, items: &mut Vec<Item>) {
        match self.run_logged(i, name, input) {
            Ok((v, line)) => {
                results.push(Part::ToolResult { id, content: v.to_string(), is_error: false });
                items.push(Item { warn: false, text: line });
            }
            Err(e) => {
                items.push(Item { warn: true, text: format!("{}: {e}", tool_word(name)) });
                results.push(Part::ToolResult { id, content: e, is_error: true });
            }
        }
    }

    /// Ein Werkzeug des Agenten ohne Modell ausführen (Tests, `--tool-script`). Gleiche Wege wie im Lauf.
    pub fn ai_tool(&mut self, session_id: u64, name: &str, input: &serde_json::Value) -> Result<(serde_json::Value, String), String> {
        let i = self.session_index(session_id).ok_or("Sitzung gibt es nicht.")?;
        let r = self.run_logged(i, name, input);
        self.ai.bump();
        r
    }

    /// Ein Werkzeug als Transaktion (Etappe E2.3): Hat es das Schema geändert, steht im Ergebnis unter `changes`, was es
    /// getan hat, als Operationen mit Handle (neu, gelöscht, verschoben, Text geändert). So sieht das Modell auch, was
    /// nebenbei geschah (Leitungen, die beim Verschieben mitgehen; Kennzeichen, die nachgeführt werden), und hat die
    /// Handles neuer Leitungen und Punkte, ohne das Blatt neu zu lesen. Das Protokoll eines Auftrags (`conversation`)
    /// ist damit die Liste seiner Operationen.
    pub(crate) fn run_logged(&mut self, si: usize, name: &str, input: &serde_json::Value) -> Result<(serde_json::Value, String), String> {
        let tx = if super::flow::READ_TOOLS.contains(&name) { None } else { self.session.as_ref().map(|s| s.begin()) };
        // der laufende Schritt des Nutzers endet hier: die Änderung der KI gehört nicht hinein (Etappe E2.3c-3)
        let paused = if tx.is_some() { self.pause_step() } else { None };
        let had_proposal = self.ai.proposal.is_some();
        let mut r = self.run_tool(si, name, input);
        // Regeln an einer Stelle, wie für die Maus: ein Werkzeug, das eine verletzt, ist ganz zurückgenommen
        let refusal = match (&tx, self.session.as_ref()) {
            (Some(tx), Some(s)) => msproject::rules::check(s, tx.before(), &self.locks).err(),
            _ => None,
        };
        if let Some(refusal) = refusal {
            if let (Some(tx), Some(s)) = (tx, self.session.as_mut()) {
                tx.rollback(s);
            }
            // ein eben für dieses Werkzeug angelegter Vorschlag ist wieder leer
            if !had_proposal {
                self.ai.proposal = None;
            }
            self.touch_all();
            self.resume_step(paused);
            return Err(refusal.text);
        }
        // was das Werkzeug getan hat, gehört zum Vorschlag dieses Auftrags (Verwerfen nimmt genau das zurück)
        let sid = self.ai.sessions.get(si).map(|s| s.id);
        if let (Some(tx), Some(s)) = (&tx, self.session.as_ref()) {
            if let Some(p) = self.ai.proposal.as_mut().filter(|p| Some(p.session_id) == sid) {
                p.record(tx, s);
            }
        }
        self.resume_step(paused);
        if let (Ok((serde_json::Value::Object(o), _)), Some(tx), Some(s)) = (&mut r, tx, self.session.as_ref()) {
            let changes = tx.changes(s);
            if !changes.is_empty() {
                o.insert("changes".into(), serde_json::json!(kxmodel::op::lines(&changes, CHANGE_LINES)));
            }
        }
        r
    }

    pub(crate) fn run_tool(&mut self, si: usize, name: &str, input: &serde_json::Value) -> Result<(serde_json::Value, String), String> {
        match name {
            "make_plan" => {
                let steps = super::plan::parse_steps_paged(input)?;
                let n = steps.len();
                let s = &mut self.ai.sessions[si];
                s.plan_pages = steps.iter().map(|(_, p)| *p).collect();
                s.plan = steps.into_iter().map(|(t, _)| (t, false)).collect();
                return Ok((serde_json::json!({"ok": true, "steps": n, "next": "Hake erledigte Schritte mit plan_step ab."}), format!("Plan mit {n} Schritten")));
            }
            "ask_user" => return Err("ask_user läuft über den Ablauf (Karte), nicht als Werkzeug.".into()),
            "list_typicals" => return self.ai_list_typicals(si),
            n if super::dispatch::DISPATCH_TOOLS.contains(&n) => {
                let may = self.ai.agents.get(self.ai.sessions[si].agent).is_some_and(|a| a.perms.dispatch);
                if !may {
                    return Err("Dieses Werkzeug hat nur die Zentrale.".into());
                }
                return self.dispatch_tool(si, n, input);
            }
            "plan_step" => {
                let step = input.get("step").and_then(|v| v.as_u64()).ok_or("Parameter 'step' fehlt (Nummer ab 1)")? as usize;
                let done = input.get("status").and_then(|v| v.as_str()).map(|v| v != "offen").unwrap_or(true);
                let s = &mut self.ai.sessions[si];
                let line = super::plan::mark(&mut s.plan, step, done)?;
                let (d, n) = super::plan::progress(&s.plan);
                let text = super::plan::text(&s.plan);
                if let Some(m) = s.msgs.iter_mut().rev().find(|m| m.who == Who::Agent && m.text.starts_with("Plan:\n")) {
                    m.text = text;
                }
                let next = if d == n { "Alle Schritte erledigt: prüfe mit check_consistency und schliesse mit dem Bericht." } else { "Weiter mit dem nächsten offenen Schritt." };
                return Ok((serde_json::json!({"ok": true, "done": d, "steps": n, "next": next}), line));
            }
            _ => {}
        }
        // Fragen und Planen ändern nichts am Schema
        let mode = self.ai.sessions[si].mode;
        if !mode.draws() && !super::flow::READ_TOOLS.contains(&name) {
            let hint = if mode == Mode::Plan { "Schreibe den Plan mit make_plan; nach der Freigabe darfst du zeichnen." } else { "Antworte nur; der Nutzer kann den Modus umstellen." };
            return Err(format!("Im Modus „{}“ wird nichts gezeichnet. {hint}", mode.label()));
        }
        if let (Some(area), Some(_)) = (self.ai.sessions[si].area, self.ai.sessions[si].parent) {
            super::team::check_area_call(area, name, input)?;
        }
        if name == "run_command" {
            return self.ai_run_command(si, input);
        }
        if name == "build_typicals" {
            return self.ai_build_typicals(si, input);
        }
        if name == "search_symbols" {
            return self.ai_search_symbols(si, input);
        }
        if super::symbols::SYMBOL_TOOLS.contains(&name) {
            return self.ai_symbol_tool(name, input);
        }
        if super::articles::ARTICLE_TOOLS.contains(&name) {
            return self.ai_article_tool(name, input);
        }
        if super::lists::LIST_TOOLS.contains(&name) {
            return self.ai_list_tool(si, name, input);
        }
        let session_id = self.owner_of(si);
        let s = &self.ai.sessions[si];
        let page = s.ctx_page;
        let agent = self.ai.agents.get(s.agent).map(|a| a.name.clone()).unwrap_or_default();
        // Firmenstandard: Bänder des Feldabgangs, check_standard/fix_standard und der Ausgangsstand des Prüf-Tors
        let standard = self.std_load();
        // Blattaufbau: die Werkzeuge setzen Klemmen, Kabel, Feldgeräte, Schutz und Schütze auf die Höhe ihrer Art
        let layout = matches!(name, "place_symbol" | "place_field_feeder" | "check_consistency").then(|| self.sheet_layout(page));
        let mut ctx = ToolCtx {
            session: &mut self.session,
            libs: &self.book.libs,
            symbols: &mut self.book.cache,
            index: &mut self.book.index,
            proposal: &mut self.ai.proposal,
            session_id,
            agent,
            page,
            grid: GRID,
            changed: false,
            clear_selection: false,
            switched_page: None,
            standard,
            layout,
        };
        let aim = {
            let doc = ctx.session.as_ref().and_then(|s| s.doc(page));
            super::pointer::target(|h| doc.and_then(|d| d.obj(msformat::model::from_handle(h as u64)?)).and_then(|o| o.bbox()), name, input)
        };
        let r = tools::run_tool(&mut ctx, name, input);
        let (changed, clear, switched) = (ctx.changed, ctx.clear_selection, ctx.switched_page);
        if r.is_ok() && matches!(name, "add_page" | "copy_pages" | "delete_pages") {
            self.ai.pages_dirty = true;
        }
        if clear {
            self.selection.clear();
        }
        if changed {
            self.touch(page);
            self.ai.changed_pages.insert(page);
        }
        // Angleichen kann mehrere Blätter ändern: alle neu zeichnen
        if changed && name == "match_style" {
            let pages: Vec<i64> = self.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default();
            self.touch_all();
            self.ai.changed_pages.extend(pages);
        }
        // Agenten-Zeiger: wo das gelungene Werkzeug gewirkt hat
        if let (Some(mut t), Ok((v, _))) = (aim, &r) {
            super::pointer::refine(&mut t, name, v);
            self.ai.sessions[si].pointer.push(page, t, name);
        }
        if let Some(p) = switched {
            self.ai.sessions[si].ctx_page = p;
            self.selection.clear();
            self.touch(p);
            self.ai.changed_pages.insert(p);
        }
        r
    }

    /// Aufgabe fertig: wartet auf Freigabe, wenn ein Vorschlag offen ist, sonst erledigt.
    pub(crate) fn finish_task(&mut self, i: usize) {
        let open = self.ai.proposal.as_ref().map(|p| p.session_id) == Some(self.ai.sessions[i].id);
        let s = &mut self.ai.sessions[i];
        if open {
            s.status = Status::Waiting;
            s.push(Who::System, "Der Vorschlag liegt im Blatt (grün). Übernehmen oder Verwerfen.", vec![]);
        } else {
            s.status = Status::Done;
            s.done_at = Some(Instant::now());
        }
        if open {
            let note = self.gate_note(i);
            self.ai.sessions[i].push(Who::System, note, vec![]);
            // Modus Automatisch: bei bestandenem Tor gleich übernehmen (ein Rückgängig-Schritt wie von Hand)
            let auto = self.ai.sessions[i].mode == Mode::Auto && crate::base::settings::with(|x| x.tasks.allow_auto);
            if auto && self.gate_state().is_ok() {
                match self.accept_proposal() {
                    Ok(m) => self.ai.sessions[i].push(Who::System, format!("Automatisch übernommen: {m}"), vec![]),
                    Err(e) => self.ai.sessions[i].push(Who::System, format!("Automatisch übernehmen ging nicht: {e}"), vec![]),
                }
            }
        }
    }

    // ------------------------------------------------------------ Prüf-Tor und Vorschlag

    /// Was das Tor vor dem Übernehmen sagt: `Ok` = nichts Neues, `Err` = die neuen Befunde.
    pub fn gate_state(&mut self) -> Result<(), Vec<String>> {
        let std = self.std_load();
        let libs = self.book.libraries();
        let new = match (&self.ai.proposal, self.session.as_mut()) {
            (Some(p), Some(s)) => p.new_findings(s, std.as_ref(), libs),
            _ => Vec::new(),
        };
        if new.is_empty() {
            Ok(())
        } else {
            Err(new)
        }
    }

    fn gate_note(&mut self, session: usize) -> String {
        let plan = super::plan::progress(&self.ai.sessions[session].plan);
        let plan_line = if plan.1 > 0 && plan.0 < plan.1 { format!(" Vom Plan sind {} von {} Schritten erledigt.", plan.0, plan.1) } else { String::new() };
        let std_part = if self.std_load().is_some() { ", Firmenstandard" } else { "" };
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

    /// Übernimmt den Vorschlag als einen Rückgängig-Schritt, aber nur wenn das Tor nichts Neues meldet.
    pub fn accept_proposal(&mut self) -> Result<String, String> {
        self.accept_proposal_with(false)
    }

    /// Übernehmen; mit `force` auch dann, wenn das Prüf-Tor neue Befunde meldet (der Nutzer entscheidet, die Befunde
    /// stehen danach im Verlauf und in der Prüfung).
    pub fn accept_proposal_with(&mut self, force: bool) -> Result<String, String> {
        let Some(p) = self.ai.proposal.take() else { return Err("Kein Vorschlag offen.".into()) };
        let std = self.std_load();
        let libs = self.book.libraries();
        let new: Vec<String> = self.session.as_mut().map(|s| p.new_findings(s, std.as_ref(), libs)).unwrap_or_default();
        let forced = if force && !new.is_empty() { format!(" Trotz {} neuer Befunde übernommen (z. B. {}); sie stehen in der Prüfung.", new.len(), new[0]) } else { String::new() };
        if !new.is_empty() && !force {
            let msg = format!("Übernehmen gesperrt: die Prüfung meldet {} neue Befunde, z. B. {}", new.len(), new[0]);
            if let Some(s) = self.ai.sessions.iter_mut().find(|s| s.id == p.session_id) {
                s.push(Who::System, msg.clone(), vec![]);
            }
            self.ai.proposal = Some(p);
            self.ai.bump();
            return Err(msg);
        }
        let c = self.session.as_ref().map(|s| p.count(s)).unwrap_or_default();
        let page = p.page;
        let (agent, session_id) = (p.agent.clone(), p.session_id);
        self.push_done(p.ai);
        // Kennzeichen nach Pfad (wenn eingeschaltet und nicht eingefroren): das Neue bekommt sie gleich mit, im selben Schritt
        if self.apply_tag_rule().is_some_and(|r| !r.renamed.is_empty()) {
            self.touch_all();
        }
        let n = c.added;
        let extra = match (c.removed, c.changed) {
            (0, 0) => String::new(),
            (r, m) => format!(", {r} gelöscht, {m} geändert"),
        };
        self.finish_proposal_session(session_id, "Vorschlag übernommen.");
        self.touch(page);
        self.ai.changed_pages.insert(page);
        // Versionen: das Übernehmen ist eine Version mit dem Titel des Auftrags (speichert das Schema)
        let title = self.task_title(session_id);
        let note = self.ver_note(crate::docs::versions::VerKind::Ki, &title, &agent, true, None, true);
        self.ai.bump();
        self.release_write_waiters();
        Ok(format!("Vorschlag von {agent} übernommen ({n} neu{extra}).{forced} Rückgängig mit Strg+Z.{}", note.map(|n| format!(" {n}")).unwrap_or_default()))
    }

    /// Verwerfen: nimmt nur die Änderungen der KI zurück (Etappe E2.3c-3); was der Nutzer daneben gezeichnet hat, bleibt,
    /// auch auf denselben Blättern. Hat er Objekte der KI selbst weiterbearbeitet, bleiben sie, wie er sie hinterliess.
    pub fn discard_proposal(&mut self) -> Option<String> {
        let p = self.ai.proposal.take()?;
        let (agent, session_id, page) = (p.agent.clone(), p.session_id, p.page);
        // Versionen: der verworfene Vorschlag bleibt als Seitenzweig stehen (aus dem Speicher, die Datei bleibt unberührt)
        let title = self.task_title(session_id);
        let warn = self.ver_note(crate::docs::versions::VerKind::Verworfen, &title, &agent, true, None, false).map(|n| format!(" {n}"));
        // das Zurücknehmen ist kein Schritt des Nutzers
        let paused = self.pause_step();
        let kept = self.session.as_mut().map(|s| p.discard(s)).unwrap_or(0);
        self.resume_step(paused);
        self.selection.clear();
        self.finish_proposal_session(session_id, "Vorschlag verworfen.");
        // der Rückschritt kann jedes Blatt betreffen (z. B. neue Blätter des Agenten)
        let nums: Vec<i64> = self.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default();
        for n in nums {
            self.touch(n);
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

    /// Titel des Auftrags (für die Version), sonst „Vorschlag der KI“.
    fn task_title(&self, session_id: u64) -> String {
        // der erste Satz des ersten Auftrags (der Titel ist schon gekürzt), sonst der Titel
        self.ai
            .sessions
            .iter()
            .find(|s| s.id == session_id)
            .map(|s| s.msgs.iter().find(|m| matches!(m.who, Who::User) && !m.text.trim().is_empty()).map(|m| m.text.as_str()).unwrap_or(&s.title))
            .map(crate::docs::versions::headline)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Vorschlag der KI".into())
    }

    fn finish_proposal_session(&mut self, session_id: u64, note: &str) {
        if let Some(s) = self.ai.sessions.iter_mut().find(|s| s.id == session_id) {
            s.push(Who::System, note, vec![]);
            if s.status == Status::Waiting {
                s.status = Status::Done;
                s.done_at = Some(Instant::now());
            }
            // das Modell hat den Vorschlag gesehen: sagen, wie er ausging
            s.conversation.push(Message::user_text(format!("[System] {note}")));
        }
    }
}

/// Was der Anbieter im Web getan hat (Suchen, gelesene Seiten), als Schritte für den Chat.
fn web_steps(m: &Message) -> Vec<Item> {
    let mut v = Vec::new();
    for p in &m.parts {
        let Part::Opaque { data, .. } = p else { continue };
        let line = match data["type"].as_str() {
            Some("server_tool_use") => match data["name"].as_str() {
                Some("web_search") => format!("Websuche: „{}“", data["input"]["query"].as_str().unwrap_or("")),
                Some("web_fetch") => format!("Gelesen: {}", data["input"]["url"].as_str().unwrap_or("")),
                _ => continue,
            },
            Some("web_search_call") => {
                let a = &data["action"];
                match (a["type"].as_str(), a["query"].as_str().filter(|q| !q.is_empty()), a["url"].as_str().filter(|u| !u.is_empty())) {
                    (Some("open_page"), _, Some(u)) => format!("Gelesen: {u}"),
                    (_, Some(q), _) => format!("Websuche: „{q}“"),
                    _ => continue,
                }
            }
            _ => continue,
        };
        v.push(Item { warn: false, text: line });
    }
    v
}

/// Name eines Werkzeugs der KI im Verlauf (der Nutzer liest Deutsch, nicht die Namen der Schnittstelle).
pub(crate) fn tool_word(name: &str) -> &str {
    match name {
        "list_pages" => "Blätter",
        "get_page" => "Blatt lesen",
        "add_page" => "Neues Blatt",
        "build_typicals" => "Typicals",
        "list_typicals" => "Typicals lesen",
        "list_plants" => "Anlagen lesen",
        "list_symbol_libraries" => "Bibliotheken",
        "preview_symbol_import" => "Einlesen prüfen",
        "import_symbols" => "Symbole einlesen",
        "export_symbols" => "Symbole ausgeben",
        "search_article_master" => "Artikel suchen",
        "add_article" => "Artikel anlegen",
        "edit_article" => "Artikel ändern",
        "delete_articles" => "Artikel löschen",
        "take_project_articles" => "Artikel aus Projekt",
        "export_articles" => "Artikel ausgeben",
        "preview_price_list" => "Preisliste ansehen",
        "import_price_list" => "Preisliste einlesen",
        "read_list" => "Liste lesen",
        "set_list_cells" => "Liste ändern",
        "add_list_sheets" => "Listenblatt",
        "export_lists" => "Listen ausgeben",
        "copy_pages" => "Blätter kopieren",
        "delete_pages" => "Blätter löschen",
        "search_symbols" => "Symbole suchen",
        "get_symbol" => "Symbol",
        "place_symbol" => "Symbol setzen",
        "draw_wire" => "Leitung",
        "connect" => "Verbinden",
        "add_junction" => "Verbindungspunkt",
        "add_text" | "set_text" => "Text",
        "add_link" => "Verweis",
        "set_device_tag" => "Kennzeichen",
        "move_objects" => "Verschieben",
        "delete_objects" => "Löschen",
        "list_field_devices" => "Feldgeräte",
        "place_field_feeder" => "Feldabgang",
        "check_consistency" => "Prüfung",
        "check_standard" => "Firmenstandard",
        "fix_standard" => "Firmenstandard korrigieren",
        "make_plan" | "plan_step" => "Plan",
        "ask_user" => "Rückfrage",
        "run_agents" => "Unteraufträge",
        "run_command" => "Befehl",
        _ => name,
    }
}
