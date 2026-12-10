//! Tools of the dispatcher, in the same typed register as the other tools (`kxsdk::tools::registry::Spec`): the tool
//! list for the model, the realtime tools and the execution come from one place. The dispatcher never draws; it starts
//! tasks, answers for the user, decides proposals, copies and deletes whole sheets (one undo step each) and assigns
//! articles. Descriptions are the text the model reads.

use super::{problem_file, status_word};
use crate::ai::prompt::registered;
use crate::ai::register::Call;
use kxagents::agents::{ChatSession, Status, Who};
use kxagents::flow::Card;
use kxai::ToolSpec;
use kxsdk::tools::registry::{Need, NoArgs, Spec, ToolResult};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize, JsonSchema)]
pub(crate) struct StartTask {
    #[schemars(
        description = "die Worte des Nutzers, möglichst wörtlich und vollständig (auch Bezüge wie 'wie auf Blatt 130'), ergänzt nur um das, was du sicher weisst (Blatt, Anlage, Produkt aus dem Katalog)"
    )]
    task: String,
    #[serde(default)]
    #[schemars(description = "nur wenn der Nutzer einen bestimmten Agenten beim Namen verlangt; sonst weglassen")]
    agent: Option<String>,
    #[serde(default)]
    #[schemars(description = "Blatt; ohne Angabe das Blatt, das der Nutzer gerade sieht")]
    page: Option<i64>,
    #[serde(default)]
    #[schemars(description = "true = neues Gespräch beginnen, wenn der Auftrag nichts mit dem bisherigen zu tun hat")]
    new: bool,
    #[serde(default)]
    #[schemars(description = "true = der Nutzer will jeden Vorschlag selbst freigeben; ohne Angabe übernimmt der Agent selbst, wenn die Prüfung nichts findet")]
    approve: bool,
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct TaskId {
    task_id: u64,
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct AnswerTask {
    task_id: u64,
    #[serde(default)]
    #[schemars(description = "Antwort oder Anweisung in den Worten des Nutzers")]
    text: String,
    #[serde(default)]
    #[schemars(description = "Plan freigeben und ausführen")]
    run_plan: bool,
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct DecideProposal {
    #[schemars(description = "true = übernehmen, false = verwerfen")]
    accept: bool,
    #[serde(default)]
    #[schemars(description = "trotz Befunden des Prüf-Tors übernehmen")]
    force: bool,
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct Page {
    page: i64,
}

// one word to replace in titles and texts
#[derive(Deserialize, JsonSchema)]
pub(crate) struct Swap {
    from: String,
    to: String,
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct CopyPlant {
    #[schemars(description = "Kürzel der Vorlage, z. B. 'H12'")]
    from: String,
    #[schemars(description = "neues Kürzel, z. B. 'H13'")]
    to: String,
    #[serde(default)]
    #[schemars(description = "erstes neues Blatt; ohne Angabe der nächste freie Zehnerblock")]
    start: Option<i64>,
    #[serde(default)]
    #[schemars(description = "weitere Wörter ersetzen, z. B. 'Gruppe FBH' → 'Gruppe Halle'")]
    replace: Vec<Swap>,
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct CopySheets {
    pages: Vec<i64>,
    #[serde(default)]
    #[schemars(description = "erstes neues Blatt; ohne Angabe der nächste freie Zehnerblock")]
    start: Option<i64>,
    #[serde(default)]
    replace: Vec<Swap>,
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct Pages {
    pages: Vec<i64>,
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct PageDevices {
    #[serde(default)]
    #[schemars(description = "ohne Angabe das Blatt, das der Nutzer sieht")]
    page: Option<i64>,
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct Query {
    query: String,
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct SetArticle {
    page: i64,
    #[schemars(description = "Kennzeichen des Geräts, z. B. '-M9'")]
    tag: String,
    #[schemars(description = "Kennung oder Typ aus search_articles, sonst der Typ, den der Nutzer nennt")]
    article: String,
}

#[derive(Deserialize, JsonSchema)]
pub(crate) struct ReportProblem {
    #[schemars(description = "was nicht ging, in den Worten des Nutzers")]
    text: String,
    #[serde(default)]
    #[schemars(description = "Auftrag, in dem der Fehler auftrat")]
    task_id: Option<u64>,
}

/// The dispatcher's tools, in the order the model sees them.
pub(crate) fn tools<'w>() -> Vec<Spec<'w, Call<'w>>> {
    vec![
        Spec::new(
            "start_task",
            "Gibt einen Auftrag am Schema weiter. Ohne 'agent' geht er an den Hauptagenten (der Normalfall): Er führt ein fortlaufendes Gespräch, weiss also, was vorher war, und arbeitet selbständig. Du wartest nicht darauf und bekommst eine Meldung, wenn er fertig ist oder den Nutzer braucht.",
            Need::Any,
            start_task,
        ),
        Spec::new("list_tasks", "Stand der Aufträge im Projekt (die neuesten zuerst): wer, was, Zustand, was er vom Nutzer braucht, und ob ein Vorschlag offen ist.", Need::Any, list_tasks),
        Spec::new("task_detail", "Einzelheiten eines Auftrags: letzter Bericht des Agenten, offene Rückfrage mit Antworten zur Auswahl, Plan, Vorschlag.", Need::Any, task_detail),
        Spec::new(
            "answer_task",
            "Gibt die Antwort des Nutzers an einen Auftrag weiter: auf seine Rückfrage, als Änderung seines Plans oder als weitere Anweisung. Mit run_plan=true gibt der Nutzer einen Plan zur Ausführung frei.",
            Need::Any,
            answer_task,
        ),
        Spec::new(
            "decide_proposal",
            "Übernimmt oder verwirft den offenen Vorschlag (grün im Blatt), wenn der Nutzer das sagt („übernimm“, „passt“, „verwirf“). Sperrt das Prüf-Tor (neue Befunde), kommen die Befunde zurück: erkläre sie kurz und frag, ob der Agent sie beheben soll oder ob du trotzdem übernehmen sollst (force=true nur, wenn der Nutzer das will).",
            Need::Any,
            decide_proposal,
        ),
        Spec::new(
            "show_page",
            "Zeigt dem Nutzer ein Blatt (springt im Editor hin; liegt dort ein Vorschlag, wird er markiert). Nutze das immer, wenn du über ein Blatt oder einen Vorschlag sprichst.",
            Need::Any,
            show_page,
        ),
        Spec::new(
            "typicals",
            "Welche Typicals es gibt (fertige Abgänge wie Pumpe 3~, Heizung 3~, Abgang 1~ und die Feldgeräte wie Fühler PT100, Stellantrieb). Ein Agent zeichnet eine ganze Liste davon in einem Schritt.",
            Need::Any,
            |c: &mut Call, _: NoArgs| c.w.ai_list_typicals(c.si),
        ),
        Spec::new("project_pages", "Alle Blätter des Projekts: Nummer, Titel, Art (Stromlauf, Prinzip, Liste …). Auch Blätter, die erst im Vorschlag stehen.", Need::Any, project_pages),
        Spec::new("plants", "Die Anlagen des Projekts nach den Blatttiteln: Kürzel (H12), Name (Gruppe FBH) und alle ihre Blätter (Deckblatt und Stromlaufblätter).", Need::Any, plants),
        Spec::new(
            "copy_plant",
            "Kopiert eine ganze Anlage sofort (in weniger als einer Sekunde): alle ihre Blätter in den nächsten freien Zehnerblock oder ab 'start'. Kürzel, AKS und Titel bekommen das neue Kürzel, Kennzeichen die neuen Blattnummern, Netzschienen werden verknüpft. Für „mach H13 wie H12“. Rückgängig mit Strg+Z.",
            Need::Any,
            copy_plant,
        ),
        Spec::new("copy_sheets", "Kopiert einzelne Blätter sofort (Titel und Texte mit 'replace' angepasst). Rückgängig mit Strg+Z.", Need::Any, copy_sheets),
        Spec::new("delete_sheets", "Löscht ganze Blätter sofort mit allem darauf, wenn der Nutzer es sagt. Rückgängig mit Strg+Z.", Need::Any, delete_sheets),
        Spec::new("page_devices", "Geräte eines Blatts mit Kennzeichen, Symbol und Artikeltyp (Übersicht, ohne Anschlüsse).", Need::Any, page_devices),
        Spec::new(
            "search_articles",
            "Sucht im Artikelkatalog und in den Artikeldaten der Hersteller nach Hersteller, Typ oder Bezeichnung, z. B. 'Biral A 401' oder 'Belimo LR24A'. Liefert Treffer mit Kennung, Hersteller, Typ und Anschlüssen.",
            Need::Any,
            search_articles,
        ),
        Spec::new(
            "set_article",
            "Weist einem vorhandenen Gerät einen Artikel zu: aus dem Katalog (Typ und Anschlussbezeichnungen) oder, wenn es ihn dort nicht gibt, nur den Artikeltyp. Geht nur, wenn kein Vorschlag offen ist.",
            Need::Any,
            set_article,
        ),
        Spec::new(
            "report_problem",
            "Hält einen Fehler des Programms im Fehlerbericht fest (Datei, die der Nutzer den Entwicklern schickt), mit den letzten Fehlermeldungen des Auftrags. Nutze das, wenn etwas im Programm nicht geht oder der Nutzer einen Fehler melden will.",
            Need::Any,
            report_problem,
        ),
    ]
}

/// Is `name` a tool of the dispatcher?
pub(crate) fn is_tool(name: &str) -> bool {
    tools().iter().any(|t| t.name == name)
}

/// The dispatcher's tool list as the providers expect it.
pub fn tool_specs() -> Vec<ToolSpec> {
    tools().iter().map(registered).collect()
}

/// The same tools in the format of the realtime model.
pub fn realtime_tools() -> Vec<Value> {
    tool_specs().into_iter().map(|t| json!({ "type": "function", "name": t.name, "description": t.description, "parameters": t.parameters })).collect()
}

/// Runs a dispatcher tool; `None` if there is none of that name.
pub(crate) fn run(c: &mut Call<'_>, name: &str, input: &Value) -> Option<ToolResult> {
    let t = tools().into_iter().find(|t| t.name == name)?;
    Some(t.call(c, input))
}

fn trimmed(s: &str, what: &str) -> Result<String, String> {
    let t = s.trim();
    if t.is_empty() {
        Err(format!("Parameter '{what}' fehlt"))
    } else {
        Ok(t.to_string())
    }
}

fn start_task(c: &mut Call<'_>, a: StartTask) -> ToolResult {
    let (w, si) = (&mut *c.w, c.si);
    let want = a.agent.as_deref().map(str::trim).unwrap_or("");
    let task = trimmed(&a.task, "task")?;
    let key = w.doc.task_key();
    let main = w.main_agent();
    // without a name: the main agent (one head for everything instead of guessing the right specialist)
    let agent = if want.is_empty() {
        main.clone().ok_or_else(|| format!("Es gibt keinen Agenten, der zeichnen darf. Agenten: {}", w.dispatch_team()))?
    } else {
        w.ai.agents
            .visible(key.as_deref())
            .into_iter()
            .find(|x| !x.perms.dispatch && x.name.eq_ignore_ascii_case(want))
            .cloned()
            .ok_or_else(|| format!("Agent „{want}“ gibt es nicht. Agenten: {}", w.dispatch_team()))?
    };
    if agent.builtin.is_none() {
        w.ai_access(&agent).map_err(|e| format!("„{}“ ist nicht bereit: {e}", agent.name))?;
    }
    if (agent.perms.draw || agent.perms.tag) && w.doc.session.is_none() {
        return Err("Es ist kein Schema geöffnet.".into());
    }
    let page = w.valid_page(a.page.unwrap_or(w.view.page()));
    let origin = w.ai.sessions[si].id;
    // the main agent keeps one running conversation: the next task goes into the same one, so it knows what came
    // before ("wie vorhin", "das gleiche auf Blatt 141"); if it is working, the message is queued
    if !a.new && main.as_ref().is_some_and(|m| m.id == agent.id) {
        if let Some(open) = w.open_conversation(agent.id, origin) {
            // the new task is for the page the user sees now (unless the agent is working or its proposal is
            // still open: then it stays where it is)
            if let Some(i) = w.session_index(open) {
                let busy = w.ai.sessions[i].pending.is_some() || w.ai.sessions[i].status == Status::Running;
                let own = w.doc.proposal.current.as_ref().is_some_and(|p| p.session_id == open);
                if !busy && !own {
                    w.ai.sessions[i].ctx_page = page;
                }
            }
            if w.ai_send(open, &task, page).is_ok() {
                let t = w
                    .session_index(open)
                    .map(|i| {
                        // the next report of this task counts again
                        w.ai.sessions[i].told.clear();
                        w.ai.sessions[i].title.clone()
                    })
                    .unwrap_or_default();
                return Ok((
                    json!({ "ok": true, "task_id": open, "agent": agent.name, "title": t, "page": page, "continued": true, "next": "Sag dem Nutzer in einem Satz, dass es läuft. Du bekommst eine [Meldung], wenn der Auftrag fertig ist oder ihn braucht." }),
                    format!("Weiter an {}: {}", agent.name, kxagents::tasks::title_from(&task)),
                ));
            }
        }
    }
    let id = w.new_task_id_pub();
    let title = w.doc.session.as_ref().map(|s| s.title()).unwrap_or_default();
    let mut s = ChatSession::new(id, &agent, key, title, crate::ai::agents::task_defaults());
    s.origin = Some(origin);
    // on its own: drawing agents accept by themselves when the check finds nothing new (if allowed)
    if (agent.perms.draw || agent.perms.tag) && !a.approve && crate::base::settings::with(|x| x.tasks.allow_auto) {
        s.mode = kxagents::flow::Mode::Auto;
    }
    w.ai.sessions.push(s);
    if let Err(e) = w.ai_send(id, &task, page) {
        if let Some(i) = w.session_index(id) {
            w.ai.sessions[i].status = Status::Done;
        }
        return Err(format!("Nicht gestartet: {e}"));
    }
    let t = w.session_index(id).map(|i| w.ai.sessions[i].title.clone()).unwrap_or_default();
    Ok((
        json!({ "ok": true, "task_id": id, "agent": agent.name, "title": t, "page": page, "next": "Sag dem Nutzer in einem Satz, wer daran arbeitet. Du bekommst eine [Meldung], wenn der Auftrag fertig ist oder ihn braucht." }),
        format!("Auftrag an {}: {t}", agent.name),
    ))
}

fn list_tasks(c: &mut Call<'_>, _: NoArgs) -> ToolResult {
    let t = c.w.dispatch_tasks(12);
    let proposal = c.w.doc.proposal.current.as_ref().map(|p| json!({ "task_id": p.session_id, "agent": p.agent, "page": p.page }));
    let n = t.len();
    Ok((json!({ "tasks": t, "open_proposal": proposal }), format!("{n} Aufträge gelesen")))
}

/// Index of the loaded task `id`, loading it first if needed.
fn task_index(w: &mut crate::workspace::Workspace, id: u64) -> Result<usize, String> {
    if w.session_index(id).is_none() {
        w.ai_open_task(id)?;
    }
    w.session_index(id).ok_or_else(|| "Auftrag gibt es nicht.".into())
}

fn task_detail(c: &mut Call<'_>, a: TaskId) -> ToolResult {
    let w = &mut *c.w;
    let id = a.task_id;
    let i = task_index(w, id)?;
    let s = &w.ai.sessions[i];
    let agent = w.ai.agents.get(s.agent).map(|a| a.name.clone()).unwrap_or_default();
    let report: String = s.msgs.iter().rev().find(|m| m.who == Who::Agent && !m.text.trim().is_empty()).map(|m| m.text.chars().take(1500).collect()).unwrap_or_default();
    let notes: Vec<String> = s.msgs.iter().rev().filter(|m| m.who == Who::System).take(3).map(|m| m.text.chars().take(300).collect()).collect();
    // failed steps with the program's message (the exact cause for the user)
    let errors: Vec<String> = s.msgs.iter().flat_map(|m| m.items.iter()).filter(|it| it.warn).map(|it| it.text.chars().take(200).collect()).collect::<Vec<_>>().into_iter().rev().take(8).collect();
    let card = match &s.card {
        Some(Card::Question { question, options, .. }) => json!({ "kind": "Rückfrage", "question": question, "options": options }),
        Some(Card::Plan { .. }) => json!({ "kind": "Plan zur Freigabe", "steps": s.plan.iter().map(|p| p.0.clone()).collect::<Vec<_>>() }),
        Some(c) => json!({ "kind": c.need() }),
        None => Value::Null,
    };
    let summary = kxagents::tasks::summary_of(s);
    let proposal = w.doc.proposal.current.as_ref().filter(|p| p.session_id == id).map(|p| p.page);
    let gate = if proposal.is_some() { Some(w.gate_state().err().map(|v| v.into_iter().take(5).collect::<Vec<_>>()).unwrap_or_default()) } else { None };
    Ok((
        json!({ "task_id": id, "agent": agent, "title": summary.title, "status": status_word(&summary.status, &summary.need), "report": report, "notes": notes, "errors": errors, "card": card, "proposal_page": proposal, "gate_findings": gate }),
        format!("Auftrag „{}“ gelesen", summary.title),
    ))
}

fn answer_task(c: &mut Call<'_>, a: AnswerTask) -> ToolResult {
    let w = &mut *c.w;
    let id = a.task_id;
    let i = task_index(w, id)?;
    let text = a.text.trim();
    let pg = w.ai.sessions[i].ctx_page;
    match (&w.ai.sessions[i].card, a.run_plan) {
        (Some(Card::Plan { .. }), true) => w.ai_answer(id, kxagents::flow::Answer::Run, pg)?,
        _ if text.is_empty() => return Err("Parameter 'text' fehlt.".into()),
        _ => w.ai_send(id, text, pg)?,
    }
    if let Some(s) = w.session_index(id).map(|i| &mut w.ai.sessions[i]) {
        // the next report of this task counts again
        s.told.clear();
    }
    Ok((json!({ "ok": true, "next": "Der Auftrag arbeitet weiter; du bekommst eine Meldung." }), "Antwort weitergegeben".into()))
}

fn decide_proposal(c: &mut Call<'_>, a: DecideProposal) -> ToolResult {
    let w = &mut *c.w;
    let page = w.doc.proposal.current.as_ref().map(|p| p.page);
    if a.accept && !a.force {
        if let Err(found) = w.gate_state() {
            let shown: Vec<String> = found.iter().take(6).cloned().collect();
            return Ok((
                json!({ "ok": false, "blocked": true, "findings": shown, "count": found.len(), "next": "Erklär dem Nutzer kurz, was die Prüfung bemängelt, und frag: soll der Agent es beheben (answer_task), oder trotzdem übernehmen (force)?" }),
                format!("Übernehmen gesperrt: {} Befunde", found.len()),
            ));
        }
    }
    let msg = if a.accept { w.accept_proposal_with(a.force)? } else { w.discard_proposal().ok_or("Kein Vorschlag offen.")? };
    if let Some(p) = page {
        w.ai.goto = Some(p);
    }
    Ok((json!({ "ok": true, "message": msg, "page": page }), if a.accept { "Vorschlag übernommen".into() } else { "Vorschlag verworfen".into() }))
}

fn show_page(c: &mut Call<'_>, a: Page) -> ToolResult {
    let p = a.page;
    let exists = c.w.doc.session.as_ref().is_some_and(|s| s.page_list().iter().any(|x| x.0 == p));
    if !exists {
        return Err(format!("Blatt {p} gibt es nicht."));
    }
    c.w.ai.goto = Some(p);
    c.w.ai.bump();
    Ok((json!({ "ok": true, "page": p }), format!("Blatt {p} gezeigt")))
}

fn project_pages(c: &mut Call<'_>, _: NoArgs) -> ToolResult {
    let (v, _) = c.w.run_tool(c.si, "list_pages", &json!({}))?;
    Ok((v, "Blätter gelesen".into()))
}

fn plants(c: &mut Call<'_>, _: NoArgs) -> ToolResult {
    let v: Vec<Value> = c.w.doc.plants_by_title().into_iter().map(|(code, name, pages)| json!({ "plant": code, "name": name, "pages": pages })).collect();
    let n = v.len();
    Ok((json!({ "plants": v }), format!("Anlagen gelesen ({n})")))
}

/// The replacements the model gave, trimmed, without empty ones.
fn swaps(list: Vec<Swap>) -> Vec<(String, String)> {
    list.into_iter().map(|s| (s.from.trim().to_string(), s.to.trim().to_string())).filter(|(a, _)| !a.is_empty()).collect()
}

/// A plant code as the model may write it (`=H12`, ` H12 `).
fn plant_code(s: &str, what: &str) -> Result<String, String> {
    trimmed(s.trim().trim_start_matches('='), what)
}

fn copy_plant(c: &mut Call<'_>, a: CopyPlant) -> ToolResult {
    let w = &mut *c.w;
    let from = plant_code(&a.from, "from")?;
    let to = plant_code(&a.to, "to")?;
    if !w.doc.plant_page_list(&to).is_empty() {
        return Err(format!("Die Anlage {to} gibt es schon (Blätter {}). Erst löschen oder ein anderes Kürzel nehmen.", kxewf::session::pages::compact_pages(&w.doc.plant_page_list(&to))));
    }
    let src = w.doc.plant_page_list(&from);
    if src.is_empty() {
        let have: Vec<String> = w.doc.plants_by_title().into_iter().map(|p| p.0).collect();
        return Err(format!("Die Anlage {from} gibt es nicht. Anlagen: {}.", have.join(", ")));
    }
    let mut list = swaps(a.replace);
    list.insert(0, (from, to));
    copy(w, &src, a.start, &list)
}

fn copy_sheets(c: &mut Call<'_>, a: CopySheets) -> ToolResult {
    copy(c.w, &a.pages, a.start, &swaps(a.replace))
}

/// Copies the sheets `src` and shows the first copy; PLC boxes without a channel are reported.
fn copy(w: &mut crate::workspace::Workspace, src: &[i64], start: Option<i64>, swaps: &[(String, String)]) -> ToolResult {
    let (out, map) = w.pages_copy(src, start, swaps)?;
    let boxes: usize = {
        let s = w.doc.session.as_ref();
        map.iter().map(|(_, p)| s.and_then(|s| s.model(*p)).map(|m| m.devices.iter().filter(|d| d.role == kxmodel::Role::Linked && d.class.is_reference()).count()).unwrap_or(0)).sum()
    };
    for (_, n) in &map {
        w.ai.changed_pages.insert(*n);
    }
    w.ai.pages_dirty = true;
    w.ai.goto = map.first().map(|m| m.1);
    w.ai.bump();
    let plc = if boxes > 0 { format!(" {boxes} SPS-Boxen haben noch keinen Kanal: die neuen Datenpunkte braucht die SPS noch.") } else { String::new() };
    Ok((
        json!({ "ok": true, "copied": map.iter().map(|(o, n)| json!({ "from": o, "to": n })).collect::<Vec<_>>(), "message": format!("{}{plc}", out.message), "plc_boxes_without_channel": boxes, "next": "Sag in einem Satz, welche Blätter neu sind; das erste ist schon gezeigt." }),
        out.message,
    ))
}

fn delete_sheets(c: &mut Call<'_>, a: Pages) -> ToolResult {
    let w = &mut *c.w;
    let mut list = a.pages;
    list.sort();
    list.dedup();
    let titles: Vec<(i64, String)> = w.doc.session.as_ref().map(|s| s.page_list()).unwrap_or_default();
    if let Some(n) = list.iter().find(|n| !titles.iter().any(|p| p.0 == **n)) {
        return Err(format!("Blatt {n} gibt es nicht (mehr). Vorhandene Blätter zeigt die Blattliste."));
    }
    let named: Vec<String> = list.iter().map(|n| format!("{n} „{}“", titles.iter().find(|p| p.0 == *n).map(|p| p.1.as_str()).unwrap_or(""))).collect();
    // ask first, then delete: the second call with the same sheets counts only after an answer of the user
    let asked = w.ai.pending_delete.as_ref().is_some_and(|(l, at)| *l == list && at.elapsed() >= std::time::Duration::from_secs(2));
    if !asked {
        w.ai.pending_delete = Some((list.clone(), std::time::Instant::now()));
        return Ok((
            json!({ "ok": false, "needs_confirmation": true, "pages": named, "next": "Noch nichts gelöscht. Nenn dem Nutzer diese Blätter mit Titel und frag, ob du sie löschen sollst. Nur wenn er klar ja sagt, rufst du delete_sheets noch einmal mit denselben Blättern auf." }),
            format!("Löschen angefragt: {}", named.join(", ")),
        ));
    }
    w.ai.pending_delete = None;
    let out = w.pages_remove(&list)?;
    w.ai.pages_dirty = true;
    w.ai.bump();
    Ok((json!({ "ok": true, "deleted": named, "message": out.message, "undo": "Strg+Z holt die Blätter zurück." }), format!("Gelöscht: {}", named.join(", "))))
}

fn page_devices(c: &mut Call<'_>, a: PageDevices) -> ToolResult {
    let p = a.page.unwrap_or(c.w.view.page());
    let (v, _) = c.w.run_tool(c.si, "get_page", &json!({ "page": p, "overview": true }))?;
    Ok((v, format!("Geräte auf Blatt {p} gelesen")))
}

fn search_articles(c: &mut Call<'_>, a: Query) -> ToolResult {
    let q = trimmed(&a.query, "query")?;
    let src = crate::docs::articles::ArtSources::default();
    let catalog: Vec<Value> =
        c.w.doc
            .article_products(&q, 8, &src)
            .into_iter()
            .map(|p| json!({ "id": p.id, "maker": p.maker, "type": p.typ, "article_no": p.article_no, "released": p.released, "connection": p.summary }))
            .collect();
    let words: Vec<String> = q.to_lowercase().split_whitespace().map(String::from).collect();
    let data = kxdocs::articles::articles_data(&src.paths());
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

fn set_article(c: &mut Call<'_>, a: SetArticle) -> ToolResult {
    let w = &mut *c.w;
    let p = a.page;
    let tag = trimmed(&a.tag, "tag")?;
    let art = trimmed(&a.article, "article")?;
    let obj = w.doc.device_by_tag(p, &tag).ok_or_else(|| format!("Auf Blatt {p} gibt es kein Gerät {tag}."))?;
    // the user's selection (fixed ids) stays valid across the change
    let (sel_page, sel) = w.view.take_selection();
    w.select_ids(p, [obj]);
    let src = crate::docs::articles::ArtSources::default();
    let in_catalog = !w.doc.article_products(&art, 1, &src).is_empty();
    let r = if in_catalog { w.device_assign_article(&art, &src) } else { w.device_set_type(&art, &src) };
    w.view.set_selection(sel_page, sel);
    let msg = r?;
    w.ai.changed_pages.insert(p);
    w.ai.goto = Some(p);
    w.ai.bump();
    Ok((json!({ "ok": true, "message": msg, "from_catalog": in_catalog }), format!("{tag}: {msg}")))
}

fn report_problem(c: &mut Call<'_>, a: ReportProblem) -> ToolResult {
    let w = &mut *c.w;
    let text = trimmed(&a.text, "text")?;
    let (title, errors) = match a.task_id.and_then(|t| w.session_index(t)) {
        Some(i) => {
            let s = &w.ai.sessions[i];
            let e: Vec<String> =
                s.msgs.iter().flat_map(|m| m.items.iter()).filter(|it| it.warn).map(|it| it.text.clone()).chain(s.msgs.iter().filter(|m| m.who == Who::System).map(|m| m.text.clone())).collect();
            let n = e.len();
            (s.title.clone(), e.into_iter().skip(n.saturating_sub(12)).collect::<Vec<_>>())
        }
        None => (String::new(), Vec::new()),
    };
    let path = problem_file().ok_or("Kein Ordner für den Fehlerbericht (APPDATA fehlt).")?;
    let entry = format!(
        "\n## {} {}\n\n{}\n{}{}\n",
        kxagents::agents::now_secs(),
        if title.is_empty() { String::new() } else { format!("Auftrag „{title}“") },
        text,
        if w.view.page() > 0 { format!("\nBlatt: {}\n", w.view.page()) } else { String::new() },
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_schema_comes_from_the_argument_types() {
        let specs = tool_specs();
        assert_eq!(specs.len(), 16);
        let start = specs.iter().find(|t| t.name == "start_task").unwrap();
        assert_eq!(start.parameters["required"], json!(["task"]));
        assert!(start.parameters["properties"]["task"]["description"].as_str().unwrap().contains("Worte des Nutzers"));
        assert_eq!(start.parameters["properties"]["approve"]["type"], "boolean");
        let copy = specs.iter().find(|t| t.name == "copy_plant").unwrap();
        assert_eq!(copy.parameters["properties"]["replace"]["items"]["required"], json!(["from", "to"]));
        assert!(is_tool("delete_sheets") && !is_tool("get_page"));
        assert_eq!(realtime_tools().len(), 16);
    }

    #[test]
    fn swaps_are_trimmed_and_empty_ones_dropped() {
        let got = swaps(vec![Swap { from: " FBH ".into(), to: " Halle".into() }, Swap { from: " ".into(), to: "x".into() }]);
        assert_eq!(got, vec![("FBH".to_string(), "Halle".to_string())]);
        assert_eq!(plant_code(" =H12 ", "from").unwrap(), "H12");
        assert!(plant_code("=", "from").is_err());
    }
}
