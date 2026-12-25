//! Dispatcher "kloxy": the partner the user talks to (typed or spoken). It never draws itself
//! but starts tasks with the other agents, keeps track of their state, passes questions and answers on and
//! accepts or discards a proposal when the user says so.
//!
//! - **Tasks, not subtasks**: what the dispatcher starts is an ordinary task (in the list, with its own
//!   history and proposal). It does not wait for it; `origin` remembers who started it.
//! - **Reports**: when such a task is done, stops or needs the user (question, plan, proposal), the
//!   dispatcher gets a report (`notify_dispatch`) and tells the user by itself. While the realtime conversation runs
//!   (`voice_live`), the reports go there (`voice_notes`; the UI hands them to the speech model).
//! - **Realtime**: the speech model (OpenAI Realtime) gets the same instruction and the same tools
//!   (`realtime_session`) and calls them through `ai_dispatch_call`. What was said is in the dispatcher's history
//!   (`ai_dispatch_log`), so the typed conversation can carry on from it.

use crate::ai::register::Call;
use crate::workspace::{Document, Workspace};
use kxagents::agents::{Status, Who};
use kxagents::flow::Card;
use kxai::Message;
use serde_json::{json, Value};

mod tools;

pub(crate) use tools::is_tool;
pub use tools::{realtime_tools, tool_specs};

/// Frame of the dispatcher (system prompt); `voice` = realtime conversation (spoken).
pub fn system_prompt(agent_prompt: &str, project_title: &str, page: i64, team: &str, tasks: &str, voice: bool) -> String {
    let style = if voice {
        "Du sprichst mit dem Nutzer. Sprich lebendig, warm und natürlich wie eine Kollegin am Telefon, mit Betonung und Gefühl, in flüssigem Tempo. Antworte kurz: ein, höchstens zwei Sätze, dann hörst du zu. Keine Aufzählungen, keine Zahlenkolonnen. Der Nutzer spricht oft Schweizerdeutsch; du verstehst es und antwortest auf Hochdeutsch. Kennzeichen wie -K1 sprichst du „K eins“."
    } else {
        "Antworte kurz: meist ein, höchstens zwei Sätze, ohne Aufzählungen und ohne Markdown."
    };
    format!(
        "{agent_prompt}\n\
\n\
Sprich den Nutzer mit du an. {style} Nenne nie die Namen deiner Werkzeuge. Beginne Antworten nie mit Floskeln wie „Alles klar“, „Okay“, „Gerne“ oder „Kein Problem“: komm direkt zur Sache und klinge jedes Mal anders, wie ein Mensch im Gespräch.\n\
\n\
So arbeitest du:\n\
- Du bist Ohr und Stimme, gearbeitet und nachgedacht wird beim Hauptagenten (der erste in der Liste unten). Alles am Schema gibst du sofort an ihn weiter: zeichnen, ergänzen, ändern, Aussehen und Schrift, prüfen, nummerieren, Listen, Fragen zum Inhalt der Blätter. Er kennt das Projekt, schaut selbst nach und holt sich Helfer, wenn er sie braucht. Such nicht selbst einen Fachagenten aus; einen anderen nimmst du nur, wenn der Nutzer ihn beim Namen verlangt. Sag in einem Satz, dass es läuft.\n\
- Gib die Worte des Nutzers wörtlich und vollständig weiter, auch Bezüge wie „wie auf Blatt 130“ oder „wie vorhin“, und ergänze nur, was du sicher weisst: das Blatt, das er sieht, die Anlage, ein Produkt aus dem Katalog. Deute nicht um, kürze nicht, erfinde keine Einzelheiten. Aufträge hintereinander landen im selben Gespräch des Hauptagenten: er weiss, was vorher war. Frag nur nach, wenn du das Gesagte nicht verstanden hast; fehlt eine fachliche Angabe, fragt er selbst. Der Titel eines neuen Blatts beginnt mit dem Kürzel der Anlage, wie bei den Nachbarblättern: daran erkennt das Programm, wohin das Blatt gehört. Er übernimmt seinen Vorschlag selbst, wenn die Prüfung nichts findet; sonst meldet er sich. Nennt er in seiner Meldung etwas, das ihm aufgefallen ist, gib es dem Nutzer als Vorschlag weiter.\n\
- Ganze Anlagen und Blätter machst du selbst, sofort, ohne Agent: „mach H13 wie H12“ = Anlage kopieren (alle Blätter der Anlage, Deckblatt und Stromlauf, nie nur eines); „kopier Blatt 132“ = Blätter kopieren; „lösch Blatt 3“ = Blätter löschen. Weisst du nicht, welche Blätter zu einer Anlage gehören, schau in die Anlagen. Ist ein Vorschlag offen, sag das und frag, ob du ihn zuerst übernehmen oder verwerfen sollst.\n\
- Neue Anlage, die es ähnlich schon gibt (Heizgruppe, Lüftung …): kopier die ähnliche Anlage mit neuem Kürzel, statt sie neu zeichnen zu lassen. Gibt es keine, geht der Auftrag an den Hauptagenten. Ein Deckblatt allein ist nie das Ergebnis.\n\
- Fragt der Nutzer nach dem Stand, schau in die Aufträge. Weisst du etwas nicht (wo ein Blatt ist, warum etwas nicht geht), schau nach statt zu raten: Aufträge, Einzelheiten, Blätter, Geräte.\n\
- Zeig dem Nutzer, worüber du sprichst: springe zum Blatt oder zum Vorschlag.\n\
- Nennt der Nutzer ein Produkt (z. B. „Pumpe Biral …“, „Stellantrieb Belimo …“), such es im Artikelkatalog. Gib dem Agenten Hersteller, Typ und die Daten aus dem Katalog im Auftrag mit. Ist das Gerät gezeichnet und übernommen, weist du ihm den Artikel selbst zu.\n\
- Meldungen, die mit [Meldung] beginnen, kommen vom Programm, nicht vom Nutzer: sag in einem Satz, was passiert ist und was er tun kann, z. B. „Der Vorschlag für Blatt 34 ist fertig und geprüft. Soll ich ihn übernehmen?“\n\
- Sagt der Nutzer „übernimm“, „passt“ oder „ja“ zu einem Vorschlag, übernimm ihn; „verwirf“ verwirft. Sperrt die Prüfung, erklär die Befunde in einfachen Worten und biete an: der Agent behebt sie, oder du übernimmst trotzdem. Rückfragen eines Auftrags stellst du dem Nutzer und gibst seine Antwort weiter.\n\
- Was deine Werkzeuge getan haben, hast du getan: es steht im Verlauf. Streite es nie ab und erfinde keine Ursachen („vielleicht läuft noch ein Vorschlag“). Gibt ein Werkzeug einen Fehler, sag die Meldung so, wie sie ist. Ob ein Blatt da ist, sagt dir die Blattliste, nicht deine Erinnerung.
- Löschen nur auf ausdrücklichen Wunsch: nenn die Blätter mit Titel, frag, und lösch erst nach einem klaren Ja. Ist das Gesagte unklar (schlecht verstanden), frag nach statt zu handeln.
- Fehler: Fragt der Nutzer, was schiefging, lies die Einzelheiten des Auftrags und nenne die genaue Meldung in einfachen Worten. Einen Entwickler erreichst du nicht direkt; du kannst den Fehler aber im Fehlerbericht festhalten. Behaupte nie etwas, das du nicht getan hast oder nicht kannst.\n\
- Ehrlich bleiben: Prinzipschemas (Hydraulik mit Rohren und Aggregaten) kann noch kein Agent zeichnen, die Agenten zeichnen Stromlaufpläne. Sag das, statt einen Auftrag zu starten, der nur ein leeres Blatt ergibt. Erfinde keine Ergebnisse.\n\
\n\
Agenten:\n{team}\n\
\n\
Schema: {project_title}. Der Nutzer sieht gerade Blatt {page}.\n\
Aufträge jetzt:\n{tasks}"
    )
}

fn status_word(s: &str, need: &str) -> String {
    if s == "wartet" && !need.is_empty() {
        format!("braucht dich: {need}")
    } else {
        s.to_string()
    }
}

impl Workspace {
    /// Id of the dispatcher (the agent with the right "Gespräch und Verteilen").
    pub fn ai_dispatcher(&self) -> Option<u64> {
        self.ai.agents.agents.iter().find(|a| a.perms.dispatch).map(|a| a.id)
    }

    /// The task the conversation with the dispatcher runs in (the last one in the project, otherwise a new one).
    pub fn ai_dispatch_session(&mut self) -> Option<u64> {
        let a = self.ai_dispatcher()?;
        self.ai_session_for(a)
    }

    /// Agents for the dispatcher (without itself), with "Wann einsetzen".
    pub(crate) fn dispatch_team(&self) -> String {
        let key = self.doc.task_key();
        let main = self.main_agent().map(|a| a.id);
        let mut list: Vec<&kxagents::agents::Agent> = self.ai.agents.visible(key.as_deref()).into_iter().filter(|a| !a.perms.dispatch).collect();
        // the main agent comes first
        list.sort_by_key(|a| Some(a.id) != main);
        list.into_iter()
            .map(|a| {
                let can = if a.builtin.is_some() {
                    "ohne KI, prüft nur"
                } else if a.perms.draw {
                    "zeichnet"
                } else if a.perms.tag {
                    "ändert Kennzeichen"
                } else {
                    "liest nur"
                };
                let ready = if a.builtin.is_none() && self.ai_access(a).is_err() { ", nicht eingerichtet" } else { "" };
                let role = if Some(a.id) == main { "Hauptagent, bekommt alle Aufträge; " } else { "nur auf Wunsch des Nutzers; " };
                format!("- {} ({role}{can}{ready}): {}", a.name, if a.when.trim().is_empty() { a.desc.as_str() } else { a.when.as_str() })
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The main agent: gets the dispatcher's tasks when no agent is named. The first visible agent that may
    /// draw and give subtasks (bundled: the lead), otherwise the first that draws.
    pub fn main_agent(&self) -> Option<kxagents::agents::Agent> {
        let key = self.doc.task_key();
        let list: Vec<&kxagents::agents::Agent> = self.ai.agents.visible(key.as_deref()).into_iter().filter(|a| !a.perms.dispatch && a.builtin.is_none()).collect();
        list.iter().find(|a| a.perms.draw && a.perms.delegate).or_else(|| list.iter().find(|a| a.perms.draw)).map(|a| (*a).clone())
    }

    /// The dispatcher's running conversation with the main agent in this project: the same agent, started by this
    /// dispatcher, no subtask, used in the last 45 minutes and not too long yet.
    fn open_conversation(&self, agent: u64, origin: u64) -> Option<u64> {
        let key = self.doc.task_key();
        let now = kxagents::agents::now_secs();
        self.ai
            .sessions
            .iter()
            .filter(|s| s.agent == agent && s.origin == Some(origin) && s.parent.is_none() && s.project == key)
            .filter(|s| now.saturating_sub(s.updated) < 45 * 60 && s.conversation.len() < 120)
            .max_by_key(|s| s.updated)
            .map(|s| s.id)
    }

    /// Short state of the tasks (without the dispatcher and subtasks), for the system prompt and `list_tasks`.
    fn dispatch_tasks(&mut self, max: usize) -> Vec<Value> {
        let me = self.ai_dispatcher();
        let open = self.doc.proposal.current.as_ref().map(|p| (p.session_id, p.page));
        let names: Vec<(u64, String)> = self.ai.agents.agents.iter().map(|a| (a.id, a.name.clone())).collect();
        self.ai_tasks()
            .into_iter()
            .filter(|t| t.parent.is_none() && Some(t.agent) != me)
            .take(max)
            .map(|t| {
                let agent = names.iter().find(|(id, _)| *id == t.agent).map(|(_, n)| n.clone()).unwrap_or_default();
                let mut v = json!({ "task_id": t.id, "agent": agent, "title": t.title, "status": status_word(&t.status, &t.need), "last": t.last });
                if let Some((_, page)) = open.filter(|(s, _)| *s == t.id) {
                    v["proposal_page"] = page.into();
                }
                v
            })
            .collect()
    }

    fn dispatch_tasks_text(&mut self) -> String {
        let t = self.dispatch_tasks(8);
        if t.is_empty() {
            return "(keine)".into();
        }
        t.iter()
            .map(|v| {
                let page = v.get("proposal_page").and_then(|p| p.as_i64()).map(|p| format!(", Vorschlag auf Blatt {p}")).unwrap_or_default();
                format!("- #{} {} „{}“: {}{page}", v["task_id"], v["agent"].as_str().unwrap_or(""), v["title"].as_str().unwrap_or(""), v["status"].as_str().unwrap_or(""))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// System prompt of the dispatcher for the session at index `i` (typed conversation).
    pub(crate) fn dispatch_prompt(&mut self, i: usize, prompt: &str) -> String {
        let title = self.doc.open_title();
        let page = self.ai.sessions[i].sys_page;
        let team = self.dispatch_team();
        let tasks = self.dispatch_tasks_text();
        system_prompt(prompt, &title, page, &team, &tasks, false)
    }

    /// Session of the realtime conversation: instruction (with agents and tasks), voice, recognition, tools.
    /// Model and key are set by the shell (`EndpointRealtime`).
    pub fn ai_realtime_session(&mut self) -> Value {
        let title = self.doc.open_title();
        let prompt = self.ai_dispatcher().and_then(|id| self.ai.agents.get(id)).map(|a| a.prompt.clone()).unwrap_or_else(|| kxagents::agents::DISPATCH_PROMPT.into());
        let team = self.dispatch_team();
        let tasks = self.dispatch_tasks_text();
        let page = self.view.page();
        let v = &self.ai.config.voice;
        let instructions = format!("{}\n\nSo klingt deine Stimme: {}", system_prompt(&prompt, &title, page, &team, &tasks, true), v.tts_instructions.trim());
        let lang = if v.language.trim().is_empty() { "de".to_string() } else { v.language.trim().to_string() };
        json!({
            "instructions": instructions,
            "output_modalities": ["audio"],
            "audio": {
                "input": {
                    "transcription": { "model": "gpt-4o-mini-transcribe", "language": lang },
                    "turn_detection": { "type": "semantic_vad", "eagerness": "high" },
                    "noise_reduction": { "type": "near_field" }
                },
                "output": { "voice": v.realtime_voice() }
            },
            "tools": realtime_tools().into_iter().filter(|tool| {
                self.ai_dispatcher().and_then(|id| self.ai.agents.get(id)).and_then(|a| a.tools.as_ref())
                    .is_none_or(|names| names.iter().any(|name| tool["name"] == *name))
            }).collect::<Vec<_>>(),
            "tool_choice": "auto"
        })
    }

    /// A dispatcher tool for the realtime conversation (runs in the dispatcher's conversation task).
    pub fn ai_dispatch_call(&mut self, name: &str, input: &Value) -> Result<Value, String> {
        let id = self.ai_dispatch_session().ok_or("Die Zentrale „kloxy“ fehlt in der Agentenliste.")?;
        let i = self.session_index(id).ok_or("Gespräch nicht geladen.")?;
        self.may_call(i, name, input)?;
        let (v, line) = self.dispatch_tool(i, name, input)?;
        self.ai.sessions[i].push(Who::Agent, String::new(), vec![kxagents::agents::Item { warn: false, text: line }]);
        self.ai.bump();
        Ok(v)
    }

    /// Writes what was said into the dispatcher's conversation (realtime): `user` = the user, otherwise kloxy. Also goes into the
    /// conversation for the text model, so it can go on typed.
    pub fn ai_dispatch_log(&mut self, user: bool, text: &str) -> Result<(), String> {
        let t = text.trim();
        if t.is_empty() {
            return Ok(());
        }
        let id = self.ai_dispatch_session().ok_or("Die Zentrale „kloxy“ fehlt in der Agentenliste.")?;
        let i = self.session_index(id).ok_or("Gespräch nicht geladen.")?;
        let s = &mut self.ai.sessions[i];
        if s.msgs.is_empty() && user {
            s.title = kxagents::tasks::title_from(t);
        }
        s.push(if user { Who::User } else { Who::Agent }, t.to_string(), vec![]);
        // the conversation for the text model: roles alternate, the same role appends
        let role = if user { kxai::Role::User } else { kxai::Role::Assistant };
        match s.conversation.last_mut() {
            Some(last) if last.role == role && matches!(last.parts.last(), Some(kxai::Part::Text(_))) => {
                if let Some(kxai::Part::Text(x)) = last.parts.last_mut() {
                    x.push('\n');
                    x.push_str(t);
                }
            }
            Some(last) if last.role == role => last.parts.push(kxai::Part::Text(t.to_string())),
            None if !user => {}
            _ => s.conversation.push(Message { role, parts: vec![kxai::Part::Text(t.to_string())] }),
        }
        self.ai.bump();
        Ok(())
    }

    /// The realtime conversation runs (reports go to the UI instead of the text model).
    pub fn ai_voice_live(&mut self, on: bool) {
        self.ai.voice_live = on;
        if !on {
            self.ai.voice_notes.clear();
        }
    }

    /// Takes the reports for the realtime conversation.
    pub fn ai_take_voice_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.ai.voice_notes)
    }

    /// Runs a dispatcher tool (typed conversation and realtime).
    pub(crate) fn dispatch_tool(&mut self, si: usize, name: &str, input: &Value) -> Result<(Value, String), String> {
        if name == "decide_proposal" && self.planner_decision_required() {
            return Err("Anlagenvorschlag direkt im geöffneten Vergleich übernehmen oder verwerfen.".into());
        }
        if self.plant_conversation(si) && matches!(name, "start_task" | "answer_task" | "copy_plant" | "copy_sheets" | "delete_sheets" | "set_article") {
            return Err("Anlagenumfang im Planungsgespräch klären. Keine Änderungen über die Zentrale.".into());
        }
        tools::run(&mut Call { w: self, si }, name, input).unwrap_or_else(|| Err(format!("Werkzeug „{name}“ gibt es nicht.")))
    }

    /// A page that exists: `p`, otherwise the last selected, otherwise the first (0 = none reported yet).
    pub(crate) fn valid_page(&self, p: i64) -> i64 {
        if !self.doc.is_open() {
            return p;
        }
        let list = self.doc.page_nums();
        let has = |n: i64| list.contains(&n);
        if has(p) {
            p
        } else if has(self.view.sel_page()) {
            self.view.sel_page()
        } else {
            list.first().copied().unwrap_or(p)
        }
    }

    /// Watches the dispatcher's tasks: done, stopped or "braucht dich" goes once as a report to the dispatcher (typed
    /// conversation: it answers by itself; realtime: to the UI).
    pub(crate) fn notify_dispatch(&mut self) {
        for k in 0..self.ai.sessions.len() {
            let s = &self.ai.sessions[k];
            let Some(origin) = s.origin else { continue };
            if s.parent.is_some() || s.pending.is_some() {
                continue;
            }
            let summary = kxagents::tasks::summary_of(s);
            let state = match s.status {
                Status::Done => "fertig".to_string(),
                Status::Waiting if !summary.need.is_empty() && !summary.need.starts_with("wartet auf") => format!("braucht den Nutzer: {}", summary.need),
                Status::Ready if s.msgs.last().is_some_and(|m| m.who == Who::System) => "angehalten".to_string(),
                _ => String::new(),
            };
            if state.is_empty() || state == s.told {
                continue;
            }
            let agent = self.ai.agents.get(s.agent).map(|a| a.name.clone()).unwrap_or_default();
            let report: String = s.msgs.iter().rev().find(|m| m.who == Who::Agent && !m.text.trim().is_empty()).map(|m| m.text.chars().take(700).collect()).unwrap_or_default();
            let last_sys: String = s.msgs.iter().rev().find(|m| m.who == Who::System).map(|m| m.text.chars().take(300).collect()).unwrap_or_default();
            let question = match &s.card {
                Some(Card::Question { question, options, .. }) => format!(" Rückfrage: {question}{}", if options.is_empty() { String::new() } else { format!(" (Antworten: {})", options.join(", ")) }),
                _ => String::new(),
            };
            let proposal = self.doc.proposal.current.as_ref().filter(|p| p.session_id == s.id).map(|p| format!(" Vorschlag liegt grün auf Blatt {}.", p.page)).unwrap_or_default();
            let (id, title) = (s.id, s.title.clone());
            // if the check blocks accepting, the reason comes with it (kloxy should explain it, not guess)
            let gate = if proposal.is_empty() {
                String::new()
            } else {
                match self.gate_state() {
                    Ok(()) => " Prüfung: keine neuen Befunde, kann übernommen werden.".to_string(),
                    Err(f) => format!(" Prüfung sperrt das Übernehmen, {} neue Befunde: {}.", f.len(), f.iter().take(3).cloned().collect::<Vec<_>>().join("; ")),
                }
            };
            let note = format!("[Meldung] Auftrag #{id} „{title}“ ({agent}) ist {state}.{question}{proposal}{gate} Bericht: {report} Programm: {last_sys}");
            if self.ai.voice_live {
                self.ai.voice_notes.push(note);
                self.ai.sessions[k].told = state;
                self.ai.bump();
                continue;
            }
            let Some(di) = self.session_index(origin) else {
                self.ai.sessions[k].told = state;
                continue;
            };
            let d = &self.ai.sessions[di];
            if d.pending.is_some() || d.card.is_some() || d.status == Status::Running {
                // the dispatcher is busy: next time
                continue;
            }
            self.ai.sessions[k].told = state.clone();
            let d = &mut self.ai.sessions[di];
            d.push(Who::System, format!("„{title}“ ({agent}): {state}"), vec![]);
            match d.conversation.last_mut() {
                Some(last) if last.role == kxai::Role::User => last.parts.push(kxai::Part::Text(note)),
                _ => d.conversation.push(Message::user_text(note)),
            }
            d.rounds = 0;
            d.status = Status::Running;
            d.done_at = None;
            self.send_round(di);
            self.ai.bump();
        }
    }
}

impl Document {
    /// Object (symbol) of the device with this tag on the page; "-M9" and "M9" count the same.
    pub(crate) fn device_by_tag(&mut self, page: i64, tag: &str) -> Option<kxmodel::ElementId> {
        let want = tag.trim().trim_start_matches(['-', '=', '+']).to_lowercase();
        if !self.have_page(page) {
            return None;
        }
        let m = self.model(page)?;
        let book = self.book()?;
        m.devices.iter().find(|d| d.placement.is_some_and(|sym| book.tag_of(sym, page).trim().trim_start_matches(['-', '=', '+']).to_lowercase() == want)).map(|d| d.symbol)
    }
}

/// Problem report for the developers: `%APPDATA%\kloxy\fehlerbericht.md` (local only, the user sends it).
pub fn problem_file() -> Option<std::path::PathBuf> {
    kxsdk::api::files::user_dir().map(|d| d.join("fehlerbericht.md"))
}
