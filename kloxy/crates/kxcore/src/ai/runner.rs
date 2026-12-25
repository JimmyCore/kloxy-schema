//! Agent loop: send (streaming or in one piece), run tools, go on until done.

use super::register::tool_word;
use crate::workspace::Workspace;
use kxagents::agents::{Agent, Item, Status, Who};
use kxagents::flow::{Card, Mode};
use kxai::{Message, Part};
use std::sync::mpsc::TryRecvError;
use std::time::Instant;

const MAX_ROUNDS: u32 = 40;

pub struct Access {
    pub provider: kxai::ProviderConfig,
    pub model: String,
    pub key: Option<String>,
}

impl Workspace {
    // ------------------------------------------------------------ Sessions

    pub(crate) fn session_index(&self, id: u64) -> Option<usize> {
        self.ai.sessions.iter().position(|s| s.id == id)
    }

    /// Provider, model and key `agent` works with.
    pub fn ai_access(&self, agent: &Agent) -> Result<Access, String> {
        let r = self.ai.config.resolve(&agent.provider, agent.tier, &agent.model)?;
        let mut key = kxai::secrets::key_for(&r.provider);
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

    /// A message of the user to a session; `page` is the page they are looking at.
    pub fn ai_send(&mut self, session_id: u64, text: &str, page: i64) -> Result<(), String> {
        let i = self.session_index(session_id).ok_or("Sitzung gibt es nicht mehr.")?;
        self.ensure_task_project(i)?;
        let mut text = text.trim().to_string();
        if text.is_empty() {
            // attachments only: the task is in the files
            if self.ai.sessions[i].files.is_empty() {
                return Ok(());
            }
            text = "Siehe Anhang.".into();
        }
        // while the agent works, the message goes into the queue
        if self.ai.sessions[i].pending.is_some() {
            let s = &mut self.ai.sessions[i];
            if s.queue.len() >= 5 {
                return Err("Es warten schon 5 Nachrichten. Bitte warten, bis der Agent fertig ist.".into());
            }
            s.queue.push(text);
            self.ai.bump();
            return Ok(());
        }
        // an open card: the text is the answer to it
        match self.ai.sessions[i].card.clone() {
            Some(Card::Question { .. }) => return self.ai_answer(session_id, kxagents::flow::Answer::Reply { text }, page),
            Some(Card::Plan { .. }) => return self.ai_answer(session_id, kxagents::flow::Answer::Change { text }, page),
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
                s.title = kxagents::tasks::title_from(&text);
            }
            s.push(Who::User, text.clone(), vec![]);
        }
        self.ai.bump();
        let agent = self.ai.agents.get(self.ai.sessions[i].agent).cloned().ok_or("Agent gibt es nicht mehr.")?;
        // the checker without AI: check the project for consistency
        if agent.builtin.as_deref() == Some("check") {
            // an EWF project is checked against its project database too; a kloxy project has its connections
            let checked = match self.doc.kloxy.is_some() {
                true => {
                    let mut found: Vec<String> = self.doc.gate(None).findings.into_iter().collect();
                    found.sort();
                    Some((self.doc.page_nums().len(), found))
                }
                _ => None,
            };
            let s = &mut self.ai.sessions[i];
            match checked {
                None => s.push(Who::System, "Kein Schema geöffnet. Der Prüfer arbeitet auf einem Schema.", vec![]),
                Some((pages, findings)) => {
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
        if self.ai.sessions[i].conversation.is_empty() {
            // a page that does not exist (0: the UI has not reported one yet) would be the place of all tools:
            // then the last selected or the first page; set before the access is checked, so the task has it either way
            self.ai.sessions[i].ctx_page = self.valid_page(page);
        }
        // the user's choice for this session (model, effort, internet) overrides the agent
        let agent = self.effective_agent(i).unwrap_or(agent);
        if let Err(e) = self.ai_access(&agent) {
            self.ai.sessions[i].push(Who::System, e.clone(), vec![]);
            self.ai.bump();
            return Err(e);
        }
        if (agent.perms.draw || agent.perms.tag) && !self.doc.is_open() {
            self.ai.sessions[i].push(Who::System, "Kein Dokument geöffnet.", vec![]);
            self.ai.bump();
            return Err("Kein Dokument geöffnet.".into());
        }
        // after a restart: the model should know that the state of back then no longer holds
        let resumed = self.ai.sessions[i].status == Status::Interrupted;
        let page = self.ai.sessions[i].ctx_page;
        // handles of selected devices help the agent to name them
        let sel = self.sel_ids();
        let handles: Vec<u64> = self.doc.model(page).map(|m| m.devices.iter().filter(|d| sel.contains(&d.id)).map(|d| kxmodel::handle(d.id)).collect()).unwrap_or_default();
        let mut ctx = if resumed {
            "[System] kloxy.ai wurde neu gestartet. Ein Vorschlag von vorher ist nicht mehr im Blatt; lies das Blatt neu, bevor du weiterarbeitest.\n".to_string()
        } else {
            String::new()
        };
        // the dispatcher works without a mode (it never draws itself)
        if !agent.perms.dispatch {
            ctx.push_str(self.ai.sessions[i].mode.context());
            ctx.push('\n');
        }
        ctx.push_str(&format!("[Kontext] Blatt des Nutzers: {page}."));
        if !handles.is_empty() {
            ctx.push_str(&format!(" Ausgewählte Geräte (Handles): {handles:?}."));
        }
        // the page layout goes once into the system prompt; with every message what changed since the task's last
        // request, its plant, rules and open items (both save the agent reading rounds)
        let draws = (agent.perms.draw || agent.perms.tag) && !agent.perms.dispatch;
        if draws {
            let c = self.message_context(i, page);
            ctx.push_str(&c);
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
        // attachments go with this message; the input's chips are empty afterwards
        let files = std::mem::take(&mut s.files);
        let files = if attach_ok { files } else { Vec::new() };
        if let Some(m) = s.msgs.iter_mut().rev().find(|m| m.who == Who::User) {
            m.files = files.iter().map(|f| format!("{} ({})", f.name, f.size_label())).collect();
        }
        let msg = Message::user_with(format!("{ctx}\n\n{text}"), files);
        // if the conversation ended with a user message (stopped, interrupted), the new one joins it: the roles alternate
        match s.conversation.last_mut() {
            Some(last) if last.role == kxai::Role::User => {
                for p in msg.parts {
                    // append text to text, else some providers make two messages of it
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
        let title = self.doc.open_title();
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
        // role: a subtask with an area = helper; a parent with the right to create subtasks = lead (with its team)
        let team = if agent.perms.delegate && s.parent.is_none() { Some(self.team_text(agent.id)) } else { None };
        let lead_name = s.parent.and_then(|p| self.ai.sessions.iter().find(|x| x.id == p)).and_then(|p| self.ai.agents.get(p.agent)).map(|a| a.name.clone()).unwrap_or_default();
        let role = match (s.area, &team) {
            (Some(area), _) if s.parent.is_some() => super::prompt::Role::Helper { name: &s.title, area, lead: &lead_name },
            (_, Some(t)) => super::prompt::Role::Lead { team: t },
            _ => super::prompt::Role::Solo,
        };
        let rights = self.rights(i);
        let abilities = super::prompt::Abilities { web: web.any(), reads_pdf: access.provider.kind.reads_pdf(), draw: agent.perms.draw };
        let (mut system, mut tools) = if agent.perms.dispatch {
            (self.dispatch_prompt(i, &agent.prompt), super::dispatch::tool_specs())
        } else {
            (super::prompt::system_prompt(&agent.prompt, &title, s.sys_page, abilities, role, &s.brief), super::prompt::tool_specs(&rights, role))
        };
        let s = &self.ai.sessions[i];
        let route = self.conversation_route(i);
        tools.retain(|t| self.declared(i, &t.name, false) && route.offers(&t.name));
        if tools.iter().any(|t| t.name == "run_script") {
            system.push_str("\nNutze für zusammenhängende Arbeiten ein Skript. Lies erst den Ist-Zustand, verwende Namen und stabile Referenzen und prüfe das Ergebnis. Bei unklaren Zuordnungen frage nach. Gib Änderungen, offene Punkte und die geprüften Blätter kompakt zurück. Beachte die verfügbaren Werkzeuge auch innerhalb von Skripten. Für wiederkehrende Aufgaben auf Wunsch run_script mit automation als Entwurf ausführen. Die Freigabe erteilt der Nutzer im Skripteditor.");
        }
        let mut req = kxai::ChatRequest { model: access.model.clone(), effort: agent.effort.clone(), system, tools, messages: Vec::new(), max_tokens: 16000, web };
        let budget = kxagents::budget::prepare(&mut req, &s.conversation);
        let backend = kxai::connect(&access.provider, access.key);
        let s = &mut self.ai.sessions[i];
        s.last_budget = budget;
        s.clear_live();
        if access.provider.stream {
            let st = kxai::spawn_stream(backend, req, || {});
            s.stream_rx = Some(st.deltas);
            s.pending = Some(st.done);
        } else {
            s.pending = Some(kxai::spawn(backend, req, || {}));
        }
        s.used_model = format!("{} / {}", access.provider.name, access.model);
        s.pending_access = Some((access.provider, access.model));
        self.ai.bump();
    }

    /// Collects finished requests and takes over fragments of the stream. Called every few milliseconds.
    pub fn poll_ai(&mut self) {
        for i in 0..self.ai.sessions.len() {
            let Some(rx) = &self.ai.sessions[i].pending else { continue };
            // ask for the result first, then drain the fragments: all fragments are in the channel before the result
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

    /// After `poll_ai` and `ai_stop`: waiting parents get the reports of finished subtasks.
    fn after_poll(&mut self) {
        self.check_children();
        self.notify_dispatch();
    }

    /// The user stops the running request: its answer is ignored.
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

    /// Resets a session (new conversation); an open proposal of this session is discarded.
    pub fn ai_reset(&mut self, session_id: u64) {
        let Some(i) = self.session_index(session_id) else { return };
        if self.doc.proposal.current.as_ref().map(|p| p.session_id) == Some(session_id) {
            self.discard_proposal();
        }
        let name = self.ai.agents.get(self.ai.sessions[i].agent).map(|a| a.name.clone()).unwrap_or_default();
        self.ai.sessions[i].pending = None;
        self.ai.sessions[i].stream_rx = None;
        self.ai.sessions[i].reset(&name);
        // a new conversation knows nothing: the next request carries everything again
        self.ai.seen.remove(&session_id);
        self.ai.bump();
    }

    fn handle_reply(&mut self, i: usize, outcome: kxai::Outcome) {
        let access = self.ai.sessions[i].pending_access.take();
        let reply = match outcome {
            Ok(r) => r,
            Err(e) => {
                let open = self.doc.proposal.current.as_ref().map(|p| p.session_id) == Some(self.ai.sessions[i].id);
                let s = &mut self.ai.sessions[i];
                s.push(Who::System, e.to_string(), vec![]);
                s.status = if open { Status::Waiting } else { Status::Ready };
                return;
            }
        };
        {
            let s = &mut self.ai.sessions[i];
            s.tokens.0 += reply.usage.input_total();
            s.tokens_cached += reply.usage.cache_read;
            s.tokens.1 += reply.usage.output;
            let c = access.and_then(|(p, m)| kxai::pricing::cost(&p, &m, &reply.usage));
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
        let sources = kxagents::chat::sources_of(&reply.message);

        // long web search paused: the same request again, the provider goes on
        if reply.stop == kxai::Stop::Pause {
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

        if reply.stop == kxai::Stop::ToolUse && !uses.is_empty() {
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
                    match (self.may_call(i, &name, &input), card.is_none(), self.parse_subs(i, &input)) {
                        (Err(e), _, _) => results.push(Part::ToolResult { id, content: e, is_error: true }),
                        (Ok(()), false, _) => results.push(Part::ToolResult { id, content: "run_agents allein in einer Antwort aufrufen (es wartet schon etwas).".into(), is_error: true }),
                        (Ok(()), true, Err(e)) => {
                            items.push(Item { warn: true, text: format!("{}: {e}", tool_word("run_agents")) });
                            results.push(Part::ToolResult { id, content: e, is_error: true });
                        }
                        (Ok(()), true, Ok(v)) => {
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
                // another task's proposal is open: wait instead of failing (the other calls run afterwards)
                if super::team::writes(&name) && card.is_none() {
                    if let Some(owner) = self.write_blocked(i) {
                        items.push(Item { warn: false, text: format!("Wartet auf Schreibrecht (Vorschlag von {owner})") });
                        card = Some(Card::Lock { calls: calls[k - 1..].to_vec(), owner });
                        break;
                    }
                }
                if name == "ask_user" {
                    // a question stops; a second one in the same answer is told at once
                    match (card.is_none(), kxagents::flow::parse_question(&id, &input)) {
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
                // a plan that needs approval: its result waits for the user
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
                    // subtasks without AI (checker) are done at once
                    self.check_children();
                }
                return;
            }
            s.conversation.push(Message::tool_results(results));
            s.rounds += 1;
            if s.rounds >= 3 && repeated_failures(&s.conversation) {
                s.push(Who::System, "Dreimal dieselben Werkzeugfehler. Bitte den Auftrag und den bisherigen Vorschlag prüfen.", vec![]);
                self.finish_with_mode(i, false);
            } else if s.rounds >= MAX_ROUNDS {
                s.push(Who::System, "Abgebrochen: zu viele Schritte in einer Aufgabe. Ein bisheriger Vorschlag bleibt zur Prüfung stehen.", vec![]);
                self.finish_task(i);
            } else if let Some(stop) = self.budget_hit(i) {
                let s = &mut self.ai.sessions[i];
                match stop {
                    // a subtask just stops at its parent's limit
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
            kxai::Stop::MaxTokens => s.push(Who::System, "Die Antwort wurde wegen der Längenbegrenzung abgeschnitten. Die Aufgabe in kleinere Schritte teilen.", vec![]),
            kxai::Stop::Refusal => s.push(Who::System, "Die Anfrage wurde vom Anbieter abgelehnt.", vec![]),
            _ => {}
        }
        self.finish_task(i);
        self.drain_queue(i);
    }

    /// Cost limit reached? `Some(Some(limit))` = this task stops with a card; `Some(None)` = a subtask whose
    /// parent is at the limit (it stops without a card); `None` = go on.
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

    /// Does the plan just written need approval first? Always in planning mode; else when it names several pages
    /// and the setting to approve plans from more than one page applies.
    fn plan_needs_approval(&self, i: usize) -> bool {
        let s = &self.ai.sessions[i];
        match s.mode {
            Mode::Plan => true,
            Mode::Ask => false,
            Mode::Approve | Mode::Auto => crate::base::settings::TASKS_PLAN_MULTI.value() && kxagents::plan::pages_named(&s.plan_pages) > 1,
        }
    }

    /// Task finished: waits for approval when a proposal is open, else done.
    pub(crate) fn finish_task(&mut self, i: usize) {
        self.finish_with_mode(i, true);
    }

    fn finish_with_mode(&mut self, i: usize, allow_auto: bool) {
        let open = self.doc.proposal.current.as_ref().map(|p| p.session_id) == Some(self.ai.sessions[i].id);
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
            // automatic mode: accept at once when the gate passes (one undo step as by hand)
            let auto = self.ai.sessions[i].mode == Mode::Auto && crate::base::settings::TASKS_ALLOW_AUTO.value();
            if self.doc.proposal.current.as_ref().is_some_and(|p| !p.settings.is_empty()) {
                self.ai.sessions[i].push(Who::System, "Projekteinstellungen bitte prüfen und ausdrücklich übernehmen oder verwerfen.", vec![]);
            } else if self.planner_decision_required() {
                self.ai.sessions[i].push(Who::System, "Anlagenvorschlag mit Änderungen und Prüfbefunden vergleichen. Nur du kannst ihn übernehmen oder verwerfen.", vec![]);
            } else if allow_auto && auto && self.gate_state().is_ok() {
                match self.accept_proposal() {
                    Ok(m) => self.ai.sessions[i].push(Who::System, format!("Automatisch übernommen: {m}"), vec![]),
                    Err(e) => self.ai.sessions[i].push(Who::System, format!("Automatisch übernehmen ging nicht: {e}"), vec![]),
                }
            }
        }
    }
}

/// What the provider did on the web (searches, pages read), as steps for the chat.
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

/// Stop a retry loop only if every call failed with the same diagnostics for three consecutive rounds.
fn repeated_failures(history: &[Message]) -> bool {
    let Some(last) = history.last() else { return false };
    let errors = |m: &Message| {
        m.parts
            .iter()
            .map(|p| match p {
                Part::ToolResult { is_error: true, content, .. } => Some(content.clone()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
    };
    let Some(now) = errors(last).filter(|v| !v.is_empty()) else { return false };
    history.len() >= 6 && history.iter().rev().step_by(2).take(3).all(|m| errors(m).as_ref() == Some(&now))
}

#[cfg(test)]
mod engineering_retries {
    use super::*;
    #[test]
    fn three_failed_rounds_stop_but_progress_resets_the_count() {
        let mut messages = Vec::new();
        for i in 0..3 {
            messages.push(Message::user_text("Versuch"));
            messages.push(Message::tool_results(vec![Part::ToolResult { id: i.to_string(), content: "Fehler".into(), is_error: true }]));
            assert_eq!(repeated_failures(&messages), i == 2);
        }
        messages[3] = Message::tool_results(vec![Part::ToolResult { id: "1".into(), content: "ok".into(), is_error: false }]);
        assert!(!repeated_failures(&messages));
    }
}
