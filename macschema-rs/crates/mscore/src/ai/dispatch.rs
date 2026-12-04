//! Zentrale „kloxy“: der Gesprächspartner, mit dem der Nutzer redet (getippt oder gesprochen). Sie zeichnet nie selbst,
//! sondern startet Aufträge bei den anderen Agenten, behält den Stand im Blick, gibt Rückfragen und Antworten weiter und
//! übernimmt oder verwirft einen Vorschlag, wenn der Nutzer es sagt.
//!
//! - **Aufträge, keine Unteraufträge**: Was die Zentrale startet, ist ein gewöhnlicher Auftrag (in der Liste, mit eigenem
//!   Verlauf und Vorschlag). Sie wartet nicht darauf; `origin` merkt sich, wer ihn gestartet hat.
//! - **Meldungen**: Wird so ein Auftrag fertig, hält an oder braucht den Nutzer (Rückfrage, Plan, Vorschlag), bekommt die
//!   Zentrale eine Meldung (`notify_dispatch`) und sagt es dem Nutzer von selbst. Läuft gerade das Echtzeit-Gespräch
//!   (`voice_live`), gehen die Meldungen dorthin (`voice_notes`, die Oberfläche reicht sie an das Sprachmodell weiter).
//! - **Echtzeit**: Das Sprachmodell (OpenAI Realtime) bekommt dieselbe Anweisung und dieselben Werkzeuge
//!   (`realtime_session`) und ruft sie über `ai_dispatch_call` auf. Was gesagt wurde, steht im Verlauf der Zentrale
//!   (`ai_dispatch_log`), damit das getippte Gespräch daran anschliesst.

use super::agents::{ChatSession, Status, Who};
use super::flow::Card;
use crate::workspace::Workspace;
use msai::{Message, ToolSpec};
use serde_json::{json, Value};

/// Werkzeuge der Zentrale. Sie zeichnet nicht selbst; ganze Blätter kopiert und löscht sie direkt (je ein Rückgängig-Schritt),
/// dazu Übernehmen/Verwerfen und Artikel auf Wunsch des Nutzers.
pub(crate) const DISPATCH_TOOLS: [&str; 16] = [
    "typicals",
    "start_task",
    "list_tasks",
    "task_detail",
    "answer_task",
    "decide_proposal",
    "show_page",
    "project_pages",
    "plants",
    "copy_plant",
    "copy_sheets",
    "delete_sheets",
    "page_devices",
    "search_articles",
    "set_article",
    "report_problem",
];

/// Werkzeugliste der Zentrale.
pub fn tool_specs() -> Vec<ToolSpec> {
    vec![
        ToolSpec::new(
            "start_task",
            "Gibt einen Auftrag am Schema weiter. Ohne 'agent' geht er an den Hauptagenten (der Normalfall): Er führt ein fortlaufendes Gespräch, weiss also, was vorher war, und arbeitet selbständig. Du wartest nicht darauf und bekommst eine Meldung, wenn er fertig ist oder den Nutzer braucht.",
            json!({
                "task": { "type": "string", "description": "die Worte des Nutzers, möglichst wörtlich und vollständig (auch Bezüge wie 'wie auf Blatt 130'), ergänzt nur um das, was du sicher weisst (Blatt, Anlage, Produkt aus dem Katalog)" },
                "agent": { "type": "string", "description": "nur wenn der Nutzer einen bestimmten Agenten beim Namen verlangt; sonst weglassen" },
                "page": { "type": "integer", "description": "Blatt; ohne Angabe das Blatt, das der Nutzer gerade sieht" },
                "new": { "type": "boolean", "description": "true = neues Gespräch beginnen, wenn der Auftrag nichts mit dem bisherigen zu tun hat" },
                "approve": { "type": "boolean", "description": "true = der Nutzer will jeden Vorschlag selbst freigeben; ohne Angabe übernimmt der Agent selbst, wenn die Prüfung nichts findet" }
            }),
            &["task"],
        ),
        ToolSpec::new("list_tasks", "Stand der Aufträge im Projekt (die neuesten zuerst): wer, was, Zustand, was er vom Nutzer braucht, und ob ein Vorschlag offen ist.", json!({}), &[]),
        ToolSpec::new(
            "task_detail",
            "Einzelheiten eines Auftrags: letzter Bericht des Agenten, offene Rückfrage mit Antworten zur Auswahl, Plan, Vorschlag.",
            json!({ "task_id": { "type": "integer" } }),
            &["task_id"],
        ),
        ToolSpec::new(
            "answer_task",
            "Gibt die Antwort des Nutzers an einen Auftrag weiter: auf seine Rückfrage, als Änderung seines Plans oder als weitere Anweisung. Mit run_plan=true gibt der Nutzer einen Plan zur Ausführung frei.",
            json!({
                "task_id": { "type": "integer" },
                "text": { "type": "string", "description": "Antwort oder Anweisung in den Worten des Nutzers" },
                "run_plan": { "type": "boolean", "description": "Plan freigeben und ausführen" }
            }),
            &["task_id"],
        ),
        ToolSpec::new(
            "decide_proposal",
            "Übernimmt oder verwirft den offenen Vorschlag (grün im Blatt), wenn der Nutzer das sagt („übernimm“, „passt“, „verwirf“). Sperrt das Prüf-Tor (neue Befunde), kommen die Befunde zurück: erkläre sie kurz und frag, ob der Agent sie beheben soll oder ob du trotzdem übernehmen sollst (force=true nur, wenn der Nutzer das will).",
            json!({ "accept": { "type": "boolean", "description": "true = übernehmen, false = verwerfen" }, "force": { "type": "boolean", "description": "trotz Befunden des Prüf-Tors übernehmen" } }),
            &["accept"],
        ),
        ToolSpec::new(
            "show_page",
            "Zeigt dem Nutzer ein Blatt (springt im Editor hin; liegt dort ein Vorschlag, wird er markiert). Nutze das immer, wenn du über ein Blatt oder einen Vorschlag sprichst.",
            json!({ "page": { "type": "integer" } }),
            &["page"],
        ),
        ToolSpec::new("typicals", "Welche Typicals es gibt (fertige Abgänge wie Pumpe 3~, Heizung 3~, Abgang 1~ und die Feldgeräte wie Fühler PT100, Stellantrieb). Ein Agent zeichnet eine ganze Liste davon in einem Schritt.", json!({}), &[]),
        ToolSpec::new("project_pages", "Alle Blätter des Projekts: Nummer, Titel, Art (Stromlauf, Prinzip, Liste …). Auch Blätter, die erst im Vorschlag stehen.", json!({}), &[]),
        ToolSpec::new("plants", "Die Anlagen des Projekts nach den Blatttiteln: Kürzel (H12), Name (Gruppe FBH) und alle ihre Blätter (Deckblatt und Stromlaufblätter).", json!({}), &[]),
        ToolSpec::new(
            "copy_plant",
            "Kopiert eine ganze Anlage sofort (in weniger als einer Sekunde): alle ihre Blätter in den nächsten freien Zehnerblock oder ab 'start'. Kürzel, AKS und Titel bekommen das neue Kürzel, Kennzeichen die neuen Blattnummern, Netzschienen werden verknüpft. Für „mach H13 wie H12“. Rückgängig mit Strg+Z.",
            json!({
                "from": { "type": "string", "description": "Kürzel der Vorlage, z. B. 'H12'" },
                "to": { "type": "string", "description": "neues Kürzel, z. B. 'H13'" },
                "start": { "type": "integer", "description": "erstes neues Blatt; ohne Angabe der nächste freie Zehnerblock" },
                "replace": { "type": "array", "items": { "type": "object", "properties": { "from": { "type": "string" }, "to": { "type": "string" } }, "required": ["from", "to"] }, "description": "weitere Wörter ersetzen, z. B. 'Gruppe FBH' → 'Gruppe Halle'" }
            }),
            &["from", "to"],
        ),
        ToolSpec::new(
            "copy_sheets",
            "Kopiert einzelne Blätter sofort (Titel und Texte mit 'replace' angepasst). Rückgängig mit Strg+Z.",
            json!({
                "pages": { "type": "array", "items": { "type": "integer" } },
                "start": { "type": "integer", "description": "erstes neues Blatt; ohne Angabe der nächste freie Zehnerblock" },
                "replace": { "type": "array", "items": { "type": "object", "properties": { "from": { "type": "string" }, "to": { "type": "string" } }, "required": ["from", "to"] } }
            }),
            &["pages"],
        ),
        ToolSpec::new(
            "delete_sheets",
            "Löscht ganze Blätter sofort mit allem darauf, wenn der Nutzer es sagt. Rückgängig mit Strg+Z.",
            json!({ "pages": { "type": "array", "items": { "type": "integer" } } }),
            &["pages"],
        ),
        ToolSpec::new(
            "page_devices",
            "Geräte eines Blatts mit Kennzeichen, Symbol und Artikeltyp (Übersicht, ohne Anschlüsse).",
            json!({ "page": { "type": "integer", "description": "ohne Angabe das Blatt, das der Nutzer sieht" } }),
            &[],
        ),
        ToolSpec::new(
            "search_articles",
            "Sucht im Artikelkatalog und in den Artikeldaten der Hersteller nach Hersteller, Typ oder Bezeichnung, z. B. 'Biral A 401' oder 'Belimo LR24A'. Liefert Treffer mit Kennung, Hersteller, Typ und Anschlüssen.",
            json!({ "query": { "type": "string" } }),
            &["query"],
        ),
        ToolSpec::new(
            "set_article",
            "Weist einem vorhandenen Gerät einen Artikel zu: aus dem Katalog (Typ und Anschlussbezeichnungen) oder, wenn es ihn dort nicht gibt, nur den Artikeltyp. Geht nur, wenn kein Vorschlag offen ist.",
            json!({
                "page": { "type": "integer" },
                "tag": { "type": "string", "description": "Kennzeichen des Geräts, z. B. '-M9'" },
                "article": { "type": "string", "description": "Kennung oder Typ aus search_articles, sonst der Typ, den der Nutzer nennt" }
            }),
            &["page", "tag", "article"],
        ),
        ToolSpec::new(
            "report_problem",
            "Hält einen Fehler des Programms im Fehlerbericht fest (Datei, die der Nutzer den Entwicklern schickt), mit den letzten Fehlermeldungen des Auftrags. Nutze das, wenn etwas im Programm nicht geht oder der Nutzer einen Fehler melden will.",
            json!({ "text": { "type": "string", "description": "was nicht ging, in den Worten des Nutzers" }, "task_id": { "type": "integer", "description": "Auftrag, in dem der Fehler auftrat" } }),
            &["text"],
        ),
    ]
}

/// Dieselben Werkzeuge im Format des Echtzeit-Modells.
pub fn realtime_tools() -> Vec<Value> {
    tool_specs().into_iter().map(|t| json!({ "type": "function", "name": t.name, "description": t.description, "parameters": t.parameters })).collect()
}

/// Rahmen der Zentrale (Systemprompt); `voice` = Echtzeit-Gespräch (gesprochen).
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
Projekt: {project_title}. Der Nutzer sieht gerade Blatt {page}.\n\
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
    /// Id der Zentrale (Agent mit dem Recht „Gespräch und Verteilen“).
    pub fn ai_dispatcher(&self) -> Option<u64> {
        self.ai.agents.agents.iter().find(|a| a.perms.dispatch).map(|a| a.id)
    }

    /// Der Auftrag, in dem das Gespräch mit der Zentrale läuft (der letzte im Projekt, sonst ein neuer).
    pub fn ai_dispatch_session(&mut self) -> Option<u64> {
        let a = self.ai_dispatcher()?;
        self.ai_session_for(a)
    }

    /// Agenten für die Zentrale (ohne sie selbst), mit „Wann einsetzen“.
    pub(crate) fn dispatch_team(&self) -> String {
        let key = self.task_key();
        let main = self.main_agent().map(|a| a.id);
        let mut list: Vec<&super::agents::Agent> = self.ai.agents.visible(key.as_deref()).into_iter().filter(|a| !a.perms.dispatch).collect();
        // der Hauptagent steht zuoberst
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

    /// Der Hauptagent: bekommt die Aufträge der Zentrale, wenn kein Agent genannt ist. Der erste sichtbare Agent, der
    /// zeichnen und Unteraufträge vergeben darf (mitgeliefert: der Leiter), sonst der erste, der zeichnet.
    pub fn main_agent(&self) -> Option<super::agents::Agent> {
        let key = self.task_key();
        let list: Vec<&super::agents::Agent> = self.ai.agents.visible(key.as_deref()).into_iter().filter(|a| !a.perms.dispatch && a.builtin.is_none()).collect();
        list.iter().find(|a| a.perms.draw && a.perms.delegate).or_else(|| list.iter().find(|a| a.perms.draw)).map(|a| (*a).clone())
    }

    /// Das laufende Gespräch der Zentrale mit dem Hauptagenten in diesem Projekt: derselbe Agent, von dieser Zentrale
    /// gestartet, kein Unterauftrag, in den letzten 45 Minuten benutzt und noch nicht zu lang.
    fn open_conversation(&self, agent: u64, origin: u64) -> Option<u64> {
        let key = self.task_key();
        let now = super::agents::now_secs();
        self.ai
            .sessions
            .iter()
            .filter(|s| s.agent == agent && s.origin == Some(origin) && s.parent.is_none() && s.project == key)
            .filter(|s| now.saturating_sub(s.updated) < 45 * 60 && s.conversation.len() < 120)
            .max_by_key(|s| s.updated)
            .map(|s| s.id)
    }

    /// Kurzer Stand der Aufträge (ohne die Zentrale und Unteraufträge), für Systemprompt und `list_tasks`.
    fn dispatch_tasks(&mut self, max: usize) -> Vec<Value> {
        let me = self.ai_dispatcher();
        let open = self.ai.proposal.as_ref().map(|p| (p.session_id, p.page));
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

    /// Systemprompt der Zentrale für die Sitzung an Stelle `i` (Text-Gespräch).
    pub(crate) fn dispatch_prompt(&mut self, i: usize, prompt: &str) -> String {
        let title = self.session.as_ref().map(|s| s.title()).unwrap_or_default();
        let page = self.ai.sessions[i].sys_page;
        let team = self.dispatch_team();
        let tasks = self.dispatch_tasks_text();
        system_prompt(prompt, &title, page, &team, &tasks, false)
    }

    /// Sitzung des Echtzeit-Gesprächs: Anweisung (mit Agenten und Aufträgen), Stimme, Erkennung, Werkzeuge.
    /// Modell und Schlüssel setzt die Hülle (`EndpointRealtime`).
    pub fn ai_realtime_session(&mut self) -> Value {
        let title = self.session.as_ref().map(|s| s.title()).unwrap_or_default();
        let prompt = self.ai_dispatcher().and_then(|id| self.ai.agents.get(id)).map(|a| a.prompt.clone()).unwrap_or_else(|| super::agents::DISPATCH_PROMPT.into());
        let team = self.dispatch_team();
        let tasks = self.dispatch_tasks_text();
        let page = self.view_page;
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
            "tools": realtime_tools(),
            "tool_choice": "auto"
        })
    }

    /// Ein Werkzeug der Zentrale für das Echtzeit-Gespräch (läuft im Gesprächsauftrag der Zentrale).
    pub fn ai_dispatch_call(&mut self, name: &str, input: &Value) -> Result<Value, String> {
        let id = self.ai_dispatch_session().ok_or("Die Zentrale „kloxy“ fehlt in der Agentenliste.")?;
        let i = self.session_index(id).ok_or("Gespräch nicht geladen.")?;
        let (v, line) = self.dispatch_tool(i, name, input)?;
        self.ai.sessions[i].push(Who::Agent, String::new(), vec![super::agents::Item { warn: false, text: line }]);
        self.ai.bump();
        Ok(v)
    }

    /// Gesagtes ins Gespräch der Zentrale schreiben (Echtzeit): `user` = der Nutzer, sonst kloxy. Geht auch ins Gespräch für
    /// das Textmodell, damit getippt weitergeredet werden kann.
    pub fn ai_dispatch_log(&mut self, user: bool, text: &str) -> Result<(), String> {
        let t = text.trim();
        if t.is_empty() {
            return Ok(());
        }
        let id = self.ai_dispatch_session().ok_or("Die Zentrale „kloxy“ fehlt in der Agentenliste.")?;
        let i = self.session_index(id).ok_or("Gespräch nicht geladen.")?;
        let s = &mut self.ai.sessions[i];
        if s.msgs.is_empty() && user {
            s.title = super::tasks::title_from(t);
        }
        s.push(if user { Who::User } else { Who::Agent }, t.to_string(), vec![]);
        // das Gespräch für das Textmodell: Rollen wechseln sich ab, Gleiches hängt an
        let role = if user { msai::Role::User } else { msai::Role::Assistant };
        match s.conversation.last_mut() {
            Some(last) if last.role == role && matches!(last.parts.last(), Some(msai::Part::Text(_))) => {
                if let Some(msai::Part::Text(x)) = last.parts.last_mut() {
                    x.push('\n');
                    x.push_str(t);
                }
            }
            Some(last) if last.role == role => last.parts.push(msai::Part::Text(t.to_string())),
            None if !user => {}
            _ => s.conversation.push(Message { role, parts: vec![msai::Part::Text(t.to_string())] }),
        }
        self.ai.bump();
        Ok(())
    }

    /// Echtzeit-Gespräch läuft (Meldungen gehen an die Oberfläche statt an das Textmodell).
    pub fn ai_voice_live(&mut self, on: bool) {
        self.ai.voice_live = on;
        if !on {
            self.ai.voice_notes.clear();
        }
    }

    /// Meldungen für das Echtzeit-Gespräch abholen.
    pub fn ai_take_voice_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.ai.voice_notes)
    }

    /// Werkzeug der Zentrale ausführen (Text-Gespräch und Echtzeit).
    pub(crate) fn dispatch_tool(&mut self, si: usize, name: &str, input: &Value) -> Result<(Value, String), String> {
        let page = self.view_page;
        match name {
            "start_task" => {
                let want = input.get("agent").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
                let task = input.get("task").and_then(|v| v.as_str()).map(str::trim).filter(|t| !t.is_empty()).ok_or("Parameter 'task' fehlt")?.to_string();
                let key = self.task_key();
                let main = self.main_agent();
                // ohne Namen: der Hauptagent (ein Kopf für alles, statt den passenden Fachagenten zu erraten)
                let agent = if want.is_empty() {
                    main.clone().ok_or_else(|| format!("Es gibt keinen Agenten, der zeichnen darf. Agenten: {}", self.dispatch_team()))?
                } else {
                    self.ai
                        .agents
                        .visible(key.as_deref())
                        .into_iter()
                        .find(|a| !a.perms.dispatch && a.name.eq_ignore_ascii_case(want))
                        .cloned()
                        .ok_or_else(|| format!("Agent „{want}“ gibt es nicht. Agenten: {}", self.dispatch_team()))?
                };
                if agent.builtin.is_none() {
                    self.ai_access(&agent).map_err(|e| format!("„{}“ ist nicht bereit: {e}", agent.name))?;
                }
                if (agent.perms.draw || agent.perms.tag) && self.session.is_none() {
                    return Err("Es ist kein Schema geöffnet.".into());
                }
                let page = self.valid_page(input.get("page").and_then(|v| v.as_i64()).unwrap_or(page));
                let origin = self.ai.sessions[si].id;
                // der Hauptagent führt ein fortlaufendes Gespräch: der nächste Auftrag geht in dasselbe, damit er weiss,
                // was vorher war („wie vorhin“, „das gleiche auf Blatt 141“); läuft er gerade, wird die Nachricht vorgemerkt
                let fresh = input.get("new").and_then(|v| v.as_bool()).unwrap_or(false);
                if !fresh && main.as_ref().is_some_and(|m| m.id == agent.id) {
                    if let Some(open) = self.open_conversation(agent.id, origin) {
                        // der neue Auftrag gilt für das Blatt, das der Nutzer jetzt sieht (ausser der Agent arbeitet
                        // gerade oder sein Vorschlag ist noch offen: dann bleibt er, wo er ist)
                        if let Some(i) = self.session_index(open) {
                            let busy = self.ai.sessions[i].pending.is_some() || self.ai.sessions[i].status == Status::Running;
                            let own = self.ai.proposal.as_ref().is_some_and(|p| p.session_id == open);
                            if !busy && !own {
                                self.ai.sessions[i].ctx_page = page;
                            }
                        }
                        if self.ai_send(open, &task, page).is_ok() {
                            let t = self
                                .session_index(open)
                                .map(|i| {
                                    // die nächste Meldung dieses Auftrags gilt wieder
                                    self.ai.sessions[i].told.clear();
                                    self.ai.sessions[i].title.clone()
                                })
                                .unwrap_or_default();
                            return Ok((
                                json!({ "ok": true, "task_id": open, "agent": agent.name, "title": t, "page": page, "continued": true, "next": "Sag dem Nutzer in einem Satz, dass es läuft. Du bekommst eine [Meldung], wenn der Auftrag fertig ist oder ihn braucht." }),
                                format!("Weiter an {}: {}", agent.name, super::tasks::title_from(&task)),
                            ));
                        }
                    }
                }
                let id = self.new_task_id_pub();
                let title = self.session.as_ref().map(|s| s.title()).unwrap_or_default();
                let mut s = ChatSession::new(id, &agent, key, title);
                s.origin = Some(origin);
                // selbständig: zeichnende Agenten übernehmen selbst, wenn die Prüfung nichts Neues findet (wenn erlaubt)
                let approve = input.get("approve").and_then(|v| v.as_bool()).unwrap_or(false);
                if (agent.perms.draw || agent.perms.tag) && !approve && crate::base::settings::with(|x| x.tasks.allow_auto) {
                    s.mode = super::flow::Mode::Auto;
                }
                self.ai.sessions.push(s);
                if let Err(e) = self.ai_send(id, &task, page) {
                    if let Some(i) = self.session_index(id) {
                        self.ai.sessions[i].status = Status::Done;
                    }
                    return Err(format!("Nicht gestartet: {e}"));
                }
                let t = self.session_index(id).map(|i| self.ai.sessions[i].title.clone()).unwrap_or_default();
                Ok((
                    json!({ "ok": true, "task_id": id, "agent": agent.name, "title": t, "page": page, "next": "Sag dem Nutzer in einem Satz, wer daran arbeitet. Du bekommst eine [Meldung], wenn der Auftrag fertig ist oder ihn braucht." }),
                    format!("Auftrag an {}: {t}", agent.name),
                ))
            }
            "list_tasks" => {
                let t = self.dispatch_tasks(12);
                let proposal = self.ai.proposal.as_ref().map(|p| json!({ "task_id": p.session_id, "agent": p.agent, "page": p.page }));
                let n = t.len();
                Ok((json!({ "tasks": t, "open_proposal": proposal }), format!("{n} Aufträge gelesen")))
            }
            "task_detail" => {
                let id = input.get("task_id").and_then(|v| v.as_u64()).ok_or("Parameter 'task_id' fehlt")?;
                if self.session_index(id).is_none() {
                    self.ai_open_task(id)?;
                }
                let i = self.session_index(id).ok_or("Auftrag gibt es nicht.")?;
                let s = &self.ai.sessions[i];
                let agent = self.ai.agents.get(s.agent).map(|a| a.name.clone()).unwrap_or_default();
                let report: String = s.msgs.iter().rev().find(|m| m.who == Who::Agent && !m.text.trim().is_empty()).map(|m| m.text.chars().take(1500).collect()).unwrap_or_default();
                let notes: Vec<String> = s.msgs.iter().rev().filter(|m| m.who == Who::System).take(3).map(|m| m.text.chars().take(300).collect()).collect();
                // fehlgeschlagene Schritte mit der Meldung des Programms (die genaue Ursache für den Nutzer)
                let errors: Vec<String> =
                    s.msgs.iter().flat_map(|m| m.items.iter()).filter(|it| it.warn).map(|it| it.text.chars().take(200).collect()).collect::<Vec<_>>().into_iter().rev().take(8).collect();
                let card = match &s.card {
                    Some(Card::Question { question, options, .. }) => json!({ "kind": "Rückfrage", "question": question, "options": options }),
                    Some(Card::Plan { .. }) => json!({ "kind": "Plan zur Freigabe", "steps": s.plan.iter().map(|p| p.0.clone()).collect::<Vec<_>>() }),
                    Some(c) => json!({ "kind": c.need() }),
                    None => Value::Null,
                };
                let summary = super::tasks::summary_of(s);
                let proposal = self.ai.proposal.as_ref().filter(|p| p.session_id == id).map(|p| p.page);
                let gate = if proposal.is_some() { Some(self.gate_state().err().map(|v| v.into_iter().take(5).collect::<Vec<_>>()).unwrap_or_default()) } else { None };
                Ok((
                    json!({ "task_id": id, "agent": agent, "title": summary.title, "status": status_word(&summary.status, &summary.need), "report": report, "notes": notes, "errors": errors, "card": card, "proposal_page": proposal, "gate_findings": gate }),
                    format!("Auftrag „{}“ gelesen", summary.title),
                ))
            }
            "answer_task" => {
                let id = input.get("task_id").and_then(|v| v.as_u64()).ok_or("Parameter 'task_id' fehlt")?;
                if self.session_index(id).is_none() {
                    self.ai_open_task(id)?;
                }
                let i = self.session_index(id).ok_or("Auftrag gibt es nicht.")?;
                let text = input.get("text").and_then(|v| v.as_str()).map(str::trim).unwrap_or("").to_string();
                let run = input.get("run_plan").and_then(|v| v.as_bool()).unwrap_or(false);
                let pg = self.ai.sessions[i].ctx_page;
                match (&self.ai.sessions[i].card, run) {
                    (Some(Card::Plan { .. }), true) => self.ai_answer(id, super::flow::Answer::Run, pg)?,
                    _ if text.is_empty() => return Err("Parameter 'text' fehlt.".into()),
                    _ => self.ai_send(id, &text, pg)?,
                }
                if let Some(s) = self.session_index(id).map(|i| &mut self.ai.sessions[i]) {
                    // die nächste Meldung dieses Auftrags gilt wieder
                    s.told.clear();
                }
                Ok((json!({ "ok": true, "next": "Der Auftrag arbeitet weiter; du bekommst eine Meldung." }), "Antwort weitergegeben".into()))
            }
            "decide_proposal" => {
                let accept = input.get("accept").and_then(|v| v.as_bool()).ok_or("Parameter 'accept' fehlt")?;
                let force = input.get("force").and_then(|v| v.as_bool()).unwrap_or(false);
                let page = self.ai.proposal.as_ref().map(|p| p.page);
                if accept && !force {
                    if let Err(found) = self.gate_state() {
                        let shown: Vec<String> = found.iter().take(6).cloned().collect();
                        return Ok((
                            json!({ "ok": false, "blocked": true, "findings": shown, "count": found.len(), "next": "Erklär dem Nutzer kurz, was die Prüfung bemängelt, und frag: soll der Agent es beheben (answer_task), oder trotzdem übernehmen (force)?" }),
                            format!("Übernehmen gesperrt: {} Befunde", found.len()),
                        ));
                    }
                }
                let msg = if accept { self.accept_proposal_with(force)? } else { self.discard_proposal().ok_or("Kein Vorschlag offen.")? };
                if let Some(p) = page {
                    self.ai.goto = Some(p);
                }
                Ok((json!({ "ok": true, "message": msg, "page": page }), if accept { "Vorschlag übernommen".into() } else { "Vorschlag verworfen".into() }))
            }
            "show_page" => {
                let p = input.get("page").and_then(|v| v.as_i64()).ok_or("Parameter 'page' fehlt")?;
                let exists = self.session.as_ref().is_some_and(|s| s.page_list().iter().any(|x| x.0 == p));
                if !exists {
                    return Err(format!("Blatt {p} gibt es nicht."));
                }
                self.ai.goto = Some(p);
                self.ai.bump();
                Ok((json!({ "ok": true, "page": p }), format!("Blatt {p} gezeigt")))
            }
            "typicals" => self.ai_list_typicals(si),
            "plants" => {
                let v: Vec<Value> = self.plants_by_title().into_iter().map(|(code, name, pages)| json!({ "plant": code, "name": name, "pages": pages })).collect();
                let n = v.len();
                Ok((json!({ "plants": v }), format!("Anlagen gelesen ({n})")))
            }
            "copy_plant" | "copy_sheets" => {
                let swaps_of = |v: Option<&Value>| -> Vec<(String, String)> {
                    v.and_then(|v| v.as_array())
                        .map(|a| a.iter().filter_map(|r| Some((r.get("from")?.as_str()?.trim().to_string(), r.get("to")?.as_str()?.trim().to_string()))).filter(|(a, _)| !a.is_empty()).collect())
                        .unwrap_or_default()
                };
                let mut swaps = swaps_of(input.get("replace"));
                let src: Vec<i64> = if name == "copy_plant" {
                    let from = input.get("from").and_then(|v| v.as_str()).map(|v| v.trim().trim_start_matches('=').to_string()).filter(|v| !v.is_empty()).ok_or("Parameter 'from' fehlt")?;
                    let to = input.get("to").and_then(|v| v.as_str()).map(|v| v.trim().trim_start_matches('=').to_string()).filter(|v| !v.is_empty()).ok_or("Parameter 'to' fehlt")?;
                    if !self.plant_page_list(&to).is_empty() {
                        return Err(format!(
                            "Die Anlage {to} gibt es schon (Blätter {}). Erst löschen oder ein anderes Kürzel nehmen.",
                            msformat::session::pages::compact_pages(&self.plant_page_list(&to))
                        ));
                    }
                    let src = self.plant_page_list(&from);
                    if src.is_empty() {
                        let have: Vec<String> = self.plants_by_title().into_iter().map(|p| p.0).collect();
                        return Err(format!("Die Anlage {from} gibt es nicht. Anlagen: {}.", have.join(", ")));
                    }
                    swaps.insert(0, (from, to));
                    src
                } else {
                    input.get("pages").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default()
                };
                let start = input.get("start").and_then(|v| v.as_i64());
                let (out, map) = self.pages_copy(&src, start, &swaps)?;
                let boxes: usize = {
                    let s = self.session.as_ref();
                    map.iter()
                        .map(|(_, p)| {
                            s.and_then(|s| s.doc(*p))
                                .map(|d| d.objects.iter().filter(|o| o.raw_kind() == "Symb" && o.raw_get("kind").is_some_and(|k| k.trim().starts_with("LAbb_"))).count())
                                .unwrap_or(0)
                        })
                        .sum()
                };
                for (_, n) in &map {
                    self.ai.changed_pages.insert(*n);
                }
                self.ai.pages_dirty = true;
                self.ai.goto = map.first().map(|m| m.1);
                self.ai.bump();
                let plc = if boxes > 0 { format!(" {boxes} SPS-Boxen haben noch keinen Kanal: die neuen Datenpunkte braucht die SPS noch.") } else { String::new() };
                Ok((
                    json!({ "ok": true, "copied": map.iter().map(|(o, n)| json!({ "from": o, "to": n })).collect::<Vec<_>>(), "message": format!("{}{plc}", out.message), "plc_boxes_without_channel": boxes, "next": "Sag in einem Satz, welche Blätter neu sind; das erste ist schon gezeigt." }),
                    out.message,
                ))
            }
            "delete_sheets" => {
                let mut list: Vec<i64> = input.get("pages").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).ok_or("Parameter 'pages' fehlt")?;
                list.sort();
                list.dedup();
                let titles: Vec<(i64, String)> = self.session.as_ref().map(|s| s.page_list()).unwrap_or_default();
                if let Some(n) = list.iter().find(|n| !titles.iter().any(|p| p.0 == **n)) {
                    return Err(format!("Blatt {n} gibt es nicht (mehr). Vorhandene Blätter zeigt die Blattliste."));
                }
                let named: Vec<String> = list.iter().map(|n| format!("{n} „{}“", titles.iter().find(|p| p.0 == *n).map(|p| p.1.as_str()).unwrap_or(""))).collect();
                // erst fragen, dann löschen: der zweite Aufruf mit denselben Blättern gilt nur nach einer Antwort des Nutzers
                let asked = self.ai.pending_delete.as_ref().is_some_and(|(l, at)| *l == list && at.elapsed() >= std::time::Duration::from_secs(2));
                if !asked {
                    self.ai.pending_delete = Some((list.clone(), std::time::Instant::now()));
                    return Ok((
                        json!({ "ok": false, "needs_confirmation": true, "pages": named, "next": "Noch nichts gelöscht. Nenn dem Nutzer diese Blätter mit Titel und frag, ob du sie löschen sollst. Nur wenn er klar ja sagt, rufst du delete_sheets noch einmal mit denselben Blättern auf." }),
                        format!("Löschen angefragt: {}", named.join(", ")),
                    ));
                }
                self.ai.pending_delete = None;
                let out = self.pages_remove(&list)?;
                self.ai.pages_dirty = true;
                self.ai.bump();
                Ok((json!({ "ok": true, "deleted": named, "message": out.message, "undo": "Strg+Z holt die Blätter zurück." }), format!("Gelöscht: {}", named.join(", "))))
            }
            "project_pages" => {
                let (v, _) = self.run_tool(si, "list_pages", &json!({}))?;
                Ok((v, "Blätter gelesen".into()))
            }
            "page_devices" => {
                let p = input.get("page").and_then(|v| v.as_i64()).unwrap_or(page);
                let (v, _) = self.run_tool(si, "get_page", &json!({ "page": p, "overview": true }))?;
                Ok((v, format!("Geräte auf Blatt {p} gelesen")))
            }
            "search_articles" => {
                let q = input.get("query").and_then(|v| v.as_str()).map(str::trim).filter(|q| !q.is_empty()).ok_or("Parameter 'query' fehlt")?;
                let src = crate::docs::articles::ArtSources::default();
                let catalog: Vec<Value> = self
                    .article_products(q, 8, &src)
                    .into_iter()
                    .map(|p| json!({ "id": p.id, "maker": p.maker, "type": p.typ, "article_no": p.article_no, "released": p.released, "connection": p.summary }))
                    .collect();
                let words: Vec<String> = q.to_lowercase().split_whitespace().map(String::from).collect();
                let data = crate::docs::articles::articles_data(&src);
                let makers: Vec<Value> = data
                    .iter()
                    .filter(|a| {
                        let hay = format!("{a:?}").to_lowercase();
                        words.iter().all(|w| hay.contains(w.as_str()))
                    })
                    .take(8)
                    .map(|a| json!(format!("{a:?}").chars().take(240).collect::<String>()))
                    .collect();
                let n = catalog.len() + makers.len();
                Ok((
                    json!({ "catalog": catalog, "maker_data": makers, "hint": if n == 0 { "Nichts gefunden: frag nach dem genauen Typ oder nimm den Typ, den der Nutzer nennt." } else { "" } }),
                    format!("Artikel gesucht: „{q}“ ({n})"),
                ))
            }
            "report_problem" => {
                let text = input.get("text").and_then(|v| v.as_str()).map(str::trim).filter(|t| !t.is_empty()).ok_or("Parameter 'text' fehlt")?.to_string();
                let task = input.get("task_id").and_then(|v| v.as_u64());
                let (title, errors) = match task.and_then(|t| self.session_index(t)) {
                    Some(i) => {
                        let s = &self.ai.sessions[i];
                        let e: Vec<String> = s
                            .msgs
                            .iter()
                            .flat_map(|m| m.items.iter())
                            .filter(|it| it.warn)
                            .map(|it| it.text.clone())
                            .chain(s.msgs.iter().filter(|m| m.who == Who::System).map(|m| m.text.clone()))
                            .collect();
                        let n = e.len();
                        (s.title.clone(), e.into_iter().skip(n.saturating_sub(12)).collect::<Vec<_>>())
                    }
                    None => (String::new(), Vec::new()),
                };
                let path = problem_file().ok_or("Kein Ordner für den Fehlerbericht (APPDATA fehlt).")?;
                let entry = format!(
                    "\n## {} {}\n\n{}\n{}{}\n",
                    super::agents::now_secs(),
                    if title.is_empty() { String::new() } else { format!("Auftrag „{title}“") },
                    text,
                    if self.view_page > 0 { format!("\nBlatt: {}\n", self.view_page) } else { String::new() },
                    errors.iter().map(|e| format!("\n- {}", e.replace('\n', " "))).collect::<String>()
                );
                use std::io::Write;
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|e| format!("Fehlerbericht nicht beschreibbar: {e}"))?;
                f.write_all(entry.as_bytes()).map_err(|e| e.to_string())?;
                Ok((
                    json!({ "ok": true, "file": path.to_string_lossy(), "next": "Sag dem Nutzer, dass der Fehler im Fehlerbericht steht und er die Datei den Entwicklern schicken kann." }),
                    "Fehler im Fehlerbericht festgehalten".into(),
                ))
            }
            "set_article" => {
                let p = input.get("page").and_then(|v| v.as_i64()).ok_or("Parameter 'page' fehlt")?;
                let tag = input.get("tag").and_then(|v| v.as_str()).map(str::trim).filter(|t| !t.is_empty()).ok_or("Parameter 'tag' fehlt")?;
                let art = input.get("article").and_then(|v| v.as_str()).map(str::trim).filter(|t| !t.is_empty()).ok_or("Parameter 'article' fehlt")?.to_string();
                let obj = self.device_by_tag(p, tag).ok_or_else(|| format!("Auf Blatt {p} gibt es kein Gerät {tag}."))?;
                let (sel, sel_page) = (std::mem::replace(&mut self.selection, vec![obj]), std::mem::replace(&mut self.sel_page, p));
                let src = crate::docs::articles::ArtSources::default();
                let in_catalog = !self.article_products(&art, 1, &src).is_empty();
                let r = if in_catalog { self.device_assign_article(&art, &src) } else { self.device_set_type(&art, &src) };
                self.selection = sel;
                self.sel_page = sel_page;
                let msg = r?;
                self.ai.changed_pages.insert(p);
                self.ai.goto = Some(p);
                self.ai.bump();
                Ok((json!({ "ok": true, "message": msg, "from_catalog": in_catalog }), format!("{tag}: {msg}")))
            }
            _ => Err(format!("Werkzeug „{name}“ gibt es nicht.")),
        }
    }

    /// Ein Blatt, das es gibt: `p`, sonst das zuletzt gewählte, sonst das erste (0 = noch keines gemeldet).
    pub(crate) fn valid_page(&self, p: i64) -> i64 {
        let Some(s) = self.session.as_ref() else { return p };
        let list = s.page_list();
        let has = |n: i64| list.iter().any(|x| x.0 == n);
        if has(p) {
            p
        } else if has(self.sel_page) {
            self.sel_page
        } else {
            list.first().map(|x| x.0).unwrap_or(p)
        }
    }

    /// Objekt (Symbol) des Geräts mit diesem Kennzeichen auf dem Blatt; „-M9“ und „M9“ gelten gleich.
    pub(crate) fn device_by_tag(&mut self, page: i64, tag: &str) -> Option<usize> {
        let want = tag.trim().trim_start_matches(['-', '=', '+']).to_lowercase();
        let s = self.session.as_mut()?;
        s.ensure_loaded(page).ok()?;
        let doc = s.doc(page)?;
        (0..doc.objects.len()).find(|&i| {
            let o = &doc.objects[i];
            o.raw_kind() == "Symb" && o.raw_int("sym").filter(|x| *x > 0).is_some_and(|sym| s.tag_of_sym(sym, page).trim().trim_start_matches(['-', '=', '+']).to_lowercase() == want)
        })
    }

    /// Aufträge der Zentrale beobachten: Fertig, Halt oder „braucht dich“ geht einmal als Meldung an die Zentrale (Text-
    /// Gespräch: sie antwortet von selbst; Echtzeit: an die Oberfläche).
    pub(crate) fn notify_dispatch(&mut self) {
        for k in 0..self.ai.sessions.len() {
            let s = &self.ai.sessions[k];
            let Some(origin) = s.origin else { continue };
            if s.parent.is_some() || s.pending.is_some() {
                continue;
            }
            let summary = super::tasks::summary_of(s);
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
            let proposal = self.ai.proposal.as_ref().filter(|p| p.session_id == s.id).map(|p| format!(" Vorschlag liegt grün auf Blatt {}.", p.page)).unwrap_or_default();
            let (id, title) = (s.id, s.title.clone());
            // sperrt die Prüfung das Übernehmen, steht gleich dabei, warum (kloxy soll es erklären, nicht raten)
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
                // die Zentrale ist beschäftigt: beim nächsten Mal
                continue;
            }
            self.ai.sessions[k].told = state.clone();
            let d = &mut self.ai.sessions[di];
            d.push(Who::System, format!("„{title}“ ({agent}): {state}"), vec![]);
            match d.conversation.last_mut() {
                Some(last) if last.role == msai::Role::User => last.parts.push(msai::Part::Text(note)),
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

/// Fehlerbericht für die Entwickler: `%APPDATA%\SchemaGPT\fehlerbericht.md` (nur lokal, der Nutzer schickt ihn selbst).
pub fn problem_file() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("SchemaGPT").join("fehlerbericht.md"))
}
