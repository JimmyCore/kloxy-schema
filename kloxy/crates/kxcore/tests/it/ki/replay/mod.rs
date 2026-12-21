//! Offline fixtures of agent runs: a recorded sequence of tool calls, as the models of a lead and its subtasks would
//! emit them, with the user working beside them, and the outcome the proposal must have. Every fixture runs twice on a
//! fresh copy of Mehrzweckhalle Nord, converted into a kloxy schematic (the write-back into EWF is tested in kxadapter):
//! once ending in discard, once in accept, undo and redo. No model, no network.
//!
//! A new case is one more entry in [`cases::all`]: the request, the calls (derived from the model of the sheet, never
//! from fixed positions) and what is expected. A faulty variant names its valid counterpart (`pair`) and is either
//! blocked by the gate ([`Verdict::Blocks`]) or has every call refused and leaves no proposal. Each run is also counted as
//! a [`kxagents::eval::Outcome`]: no faulty run may be accepted, no valid one blocked.

mod cases;

use super::both::on_kloxy_sample;
use kxagents::agents::ChatSession;
use kxagents::eval::Outcome;
use kxcore::{exec, exec_arg, InputEv, Workspace};
use kxmodel::{Class, ElementId, Field, Sheet};
use serde_json::Value;
use std::collections::{BTreeSet, HashSet};

/// The agent with the right to give subtasks.
const LEAD_AGENT: u64 = 7;
/// The drafter, the agent of every subtask.
const CHILD_AGENT: u64 = 1;

/// Who makes a call: the lead task, or its subtask number `n` (created on its first call).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    Lead,
    Child(u8),
    /// subtask number `n` of the lead run by agent `agent`
    Sub(u8, u64),
}

/// One recorded step of a run.
pub enum Step {
    /// a tool call of `by`, which must succeed
    Call { by: Actor, tool: &'static str, input: Value },
    /// the user places this text with the mouse beside the proposal
    UserNote(&'static str),
    /// the company keeps this beside the project from now on
    Company(Box<Company>),
    /// the user drops these open items of the lead's task, all open ones when empty
    UserDrops(Vec<&'static str>),
    /// a call of `by` that must be refused with a message containing `because`; it changes nothing
    Refused { by: Actor, tool: &'static str, input: Value, because: &'static str },
    /// a reading call of `by` whose answer must hold
    Read { by: Actor, tool: &'static str, input: Value, holds: fn(&Value) -> Result<(), String> },
    /// the user changes a text of a device by hand
    UserSetsText { page: i64, device: &'static str, field: Field, to: &'static str },
    /// the lead's next message: its context must name each of `has` and none of `lacks`
    Message { has: Vec<&'static str>, lacks: Vec<&'static str> },
}

/// What a company keeps beside its projects.
pub enum Company {
    /// an own typical in the company folder
    Typical(kxcore::ai::typicals::Typical),
    /// an article of the company catalogue
    Article(Box<kxcatalog::Product>),
}

/// What the check gate must say about the finished proposal.
#[derive(Default)]
pub enum Verdict {
    /// no new findings: automatic acceptance takes it
    #[default]
    Passes,
    /// a new finding containing this text blocks acceptance
    Blocks(String),
}

/// The expected outcome of a fixture.
#[derive(Default)]
pub struct Expect {
    /// free texts the AI adds: the preview shows each as new, exactly once
    pub texts: Vec<&'static str>,
    /// new objects the preview counts on the fixture's sheet, when the run says
    pub new_objects: Option<usize>,
    /// new devices of a class over all sheets
    pub devices: Vec<(Class, usize)>,
    /// sheets the run adds
    pub pages: usize,
    /// descriptions of new devices: each once, also after saving and reopening
    pub labels: Vec<&'static str>,
    /// articles of new devices: how many devices carry each
    pub articles: Vec<(&'static str, usize)>,
    /// requested items the lead's task holds: placed and open
    pub requests: Option<(usize, usize)>,
    /// requested items of the lead's task that are dropped
    pub dropped: usize,
    pub verdict: Verdict,
    /// the run only reads or is refused: no proposal is left
    pub no_proposal: bool,
}

pub struct Fixture {
    pub id: &'static str,
    /// the request in the words of a user
    pub prompt: &'static str,
    /// the sheet the user and the agents work on
    pub page: i64,
    /// a deliberately faulty variant names its valid counterpart
    pub pair: Option<&'static str>,
    /// the recorded run and its expected outcome, read from the sheet before the run
    pub run: fn(&Sheet) -> (Vec<Step>, Expect),
}

/// How the run ends.
#[derive(Clone, Copy, Debug)]
enum End {
    Discard,
    AcceptUndoRedo,
}

/// Runs fixture `id` with the end `end`; fails with what did not hold.
fn check(id: &str, end: End) {
    let f = cases::all().into_iter().find(|f| f.id == id).unwrap_or_else(|| panic!("no fixture {id}"));
    let tag = format!("replay-{}-{end:?}", f.id);
    if let Err(e) = on_kloxy_sample(&tag, |mut w| replay(&mut w, &f, end)) {
        panic!("{} „{}“ ({end:?}): {e}", f.id, f.prompt);
    }
}

/// Two tests per fixture (a module named by its id with underscores, one test per end), so they run side by side and
/// a failure names its fixture and end.
macro_rules! fixtures {
    ($($test:ident),* $(,)?) => {
        const TESTED: &[&str] = &[$(stringify!($test)),*];
        $(
            mod $test {
                use super::{check, End};

                fn id() -> String {
                    stringify!($test).replace('_', "-")
                }

                #[test]
                fn discard() {
                    check(&id(), End::Discard);
                }

                #[test]
                fn accept_undo_redo() {
                    check(&id(), End::AcceptUndoRedo);
                }
            }
        )*
    };
}

fixtures!(
    delegated_texts,
    delegated_short_circuit,
    delegated_script,
    pumps_partial,
    failed_dropped,
    failed_dropped_by_agent,
    pumps_retried,
    assembly_failed,
    assembly_complete,
    pt1000_from_pt100,
    pt1000_draft,
    sensor_generic,
    valve_on_off,
    pt1000_confirmed,
    point_similar,
    point_exact,
    follow_up_after_edit,
    tagger_draws,
    engineering_offer,
);

#[test]
fn every_fixture_has_a_test() {
    let missing: Vec<&str> = cases::all().iter().map(|f| f.id).filter(|id| !TESTED.contains(&id.replace('-', "_").as_str())).collect();
    assert!(missing.is_empty(), "fixtures without a test: {missing:?}");
}

/// A faulty variant stands next to a valid counterpart and is never accepted: blocked by the gate or left without a
/// proposal. Only those that open a proposal show the gate at work; the others are counted apart.
#[test]
fn every_faulty_case_has_a_valid_counterpart() {
    on_kloxy_sample("replay-pairs", |w| {
        let all = cases::all();
        let (mut gated, mut refused) = (Vec::new(), Vec::new());
        for f in all.iter().filter(|f| f.pair.is_some()) {
            let pair = all.iter().find(|g| Some(g.id) == f.pair).unwrap_or_else(|| panic!("{}: no fixture {:?}", f.id, f.pair));
            assert!(pair.pair.is_none(), "{}: its counterpart {} is faulty too", f.id, pair.id);
            let (_, e) = (f.run)(&w.doc.model(f.page).expect("sheet"));
            if e.no_proposal {
                refused.push(f.id);
            } else {
                assert!(matches!(e.verdict, Verdict::Blocks(_)), "{}: a faulty run the gate would pass", f.id);
                gated.push(f.id);
            }
        }
        assert!(gated.len() >= 7, "faulty runs with a proposal the gate blocks: {gated:?}");
        assert!(refused.len() >= 3, "faulty runs refused without a proposal: {refused:?}");
    });
}

/// The state the run checks against: ids on the sheet and the texts of the AI.
fn ids(w: &Workspace, page: i64) -> BTreeSet<ElementId> {
    ids_of(w, page)
}

fn ids_of(w: &Workspace, page: i64) -> BTreeSet<ElementId> {
    w.doc.model(page).map(|m| m.order.iter().copied().collect()).unwrap_or_default()
}

fn count_text(w: &Workspace, page: i64, text: &str) -> usize {
    w.doc.model(page).map(|m| m.texts.iter().filter(|t| t.text == text).count()).unwrap_or(0)
}

fn ensure(ok: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(what())
    }
}

fn replay(w: &mut Workspace, f: &Fixture, end: End) -> Result<(), String> {
    let page = f.page;
    let sheet = w.doc.model(page).ok_or(format!("sheet {page} missing"))?;
    let (steps, expect) = (f.run)(&sheet);
    let start = ids(w, page);
    let start_pages = w.doc.page_nums();
    let start_devices = devices(w);
    let start_all = all_ids(w);
    let lead = w.ai_new_task(LEAD_AGENT).ok_or("no lead agent")?;
    task(w, lead).ctx_page = page;
    let mut children: Vec<(u8, u64)> = Vec::new();
    let faulty = f.pair.is_some();
    let mut notes: Vec<ElementId> = Vec::new();
    for step in steps {
        match step {
            Step::Call { by, tool, input } => {
                let id = actor(w, lead, &mut children, by)?;
                w.ai_tool(id, tool, &input).map_err(|e| format!("{by:?} {tool}: {e}"))?;
            }
            Step::Refused { by, tool, input, because } => {
                let id = actor(w, lead, &mut children, by)?;
                match w.ai_tool(id, tool, &input) {
                    Ok(_) => return Err(format!("{by:?} {tool} ran, expected a refusal with „{because}“")),
                    Err(e) => ensure(e.contains(because), || format!("{by:?} {tool} refused with „{e}“, expected „{because}“"))?,
                }
            }
            Step::Read { by, tool, input, holds } => {
                let id = actor(w, lead, &mut children, by)?;
                let (v, _) = w.ai_tool(id, tool, &input).map_err(|e| format!("{by:?} {tool}: {e}"))?;
                holds(&v).map_err(|e| format!("{tool}: {e}: {v}"))?;
            }
            Step::UserSetsText { page, device, field, to } => {
                let m = w.doc.model(page).ok_or(format!("sheet {page} missing"))?;
                let text = m.devices.iter().find(|d| d.tag() == device).and_then(|d| d.text(&field)).map(|t| t.id).ok_or(format!("{device} has no {field:?}"))?;
                crate::projekt::apply_edit(w, page, |sheet| kxmodel::edit::Edit::SetText { sheet, text, to: to.into() });
            }
            Step::Message { has, lacks } => {
                let at = task(w, lead).ctx_page;
                let ctx = w.ai_message_context(lead, at).ok_or("no lead task")?;
                for h in has {
                    ensure(ctx.contains(h), || format!("the message context lacks „{h}“: {ctx}"))?;
                }
                for l in lacks {
                    ensure(!ctx.contains(l), || format!("the message context repeats „{l}“: {ctx}"))?;
                }
            }
            Step::UserNote(text) => notes.push(user_note(w, page, text)?),
            Step::Company(c) => keep(*c)?,
            Step::UserDrops(keys) => {
                w.ai_task_drop_items(lead, &keys.iter().map(|k| k.to_string()).collect::<Vec<_>>(), false)?;
            }
        }
    }

    if expect.no_proposal {
        ensure(w.ai_snapshot().proposal.is_none(), || "a proposal is open".into())?;
        return counted(Outcome { id: f.id.into(), checks_ok: true, faulty, ..Outcome::default() });
    }

    // the preview: one proposal of the lead, each text of the AI green once, the user's notes not
    let p = w.ai_snapshot().proposal.ok_or("no proposal open")?;
    ensure(p.session == lead, || format!("the proposal belongs to task {}, not to the lead {lead}", p.session))?;
    if let Some(n) = expect.new_objects {
        ensure(p.new_objects == n, || format!("preview counts {} new objects, expected {n}", p.new_objects))?;
    }
    let added = |w: &Workspace| w.doc.page_nums().len().saturating_sub(start_pages.len());
    ensure(added(w) == expect.pages, || format!("{} new sheets, expected {}", added(w), expect.pages))?;
    let new_of = |w: &Workspace, c: Class| devices(w).into_iter().filter(|d| d.2 == c && !start_devices.contains(d)).count();
    for (c, n) in &expect.devices {
        ensure(new_of(w, *c) == *n, || format!("{} new devices {c:?}, expected {n}", new_of(w, *c)))?;
    }
    labels_once(w, &expect.labels)?;
    for (article, n) in &expect.articles {
        let has: usize = w.doc.page_nums().into_iter().filter_map(|p| w.doc.model(p)).map(|m| m.devices.iter().filter(|d| d.article == *article).count()).sum();
        ensure(has == *n, || format!("article {article} on {has} devices, expected {n}"))?;
    }
    if let Some((placed, open)) = expect.requests {
        let r = task(w, lead).requests.clone();
        let has = (r.placed(), r.open().count());
        ensure(has == (placed, open), || format!("requests placed/open {has:?}, expected {:?}", (placed, open)))?;
        let dropped = r.items.iter().filter(|i| i.is_dropped()).count();
        ensure(dropped == expect.dropped, || format!("{dropped} requested items dropped, expected {}", expect.dropped))?;
        // a placed item names only what is new and there
        for i in r.items.iter() {
            if let kxagents::requests::ItemState::Placed { page, ids } = &i.state {
                let now = ids_of(w, *page);
                let fresh = |h: &u64| kxmodel::from_handle(*h).is_some_and(|id| now.contains(&id) && !start_all.contains(&(*page, id)));
                ensure(!ids.is_empty() && ids.iter().all(fresh), || format!("{} is placed, but not all of it is new", i.name()))?;
            }
        }
    }
    let m = w.doc.model(page).ok_or("sheet gone")?;
    for text in &expect.texts {
        let found: Vec<ElementId> = m.texts.iter().filter(|t| t.text == *text).map(|t| t.id).collect();
        ensure(found.len() == 1, || format!("„{text}“ {} times on the sheet", found.len()))?;
        ensure(p.new.contains(&kxmodel::handle(found[0])), || format!("„{text}“ is not in the preview"))?;
    }
    for n in &notes {
        ensure(!p.new.contains(&kxmodel::handle(*n)), || "a note of the user is in the preview".into())?;
    }

    // the gate: a faulty run is never accepted automatically; a second look at the same proposal evaluates nothing again
    let gate = w.gate_state();
    let evaluated = w.doc.proposal_evaluations();
    ensure(w.gate_state() == gate && w.doc.proposal_evaluations() == evaluated, || "the same proposal was checked twice".into())?;
    counted(Outcome { id: f.id.into(), accepted: gate.is_ok(), checks_ok: true, faulty, gate: gate.clone().err().unwrap_or_default(), ..Outcome::default() })?;
    let blocked = match (&expect.verdict, &gate) {
        (Verdict::Passes, Ok(())) => false,
        (Verdict::Passes, Err(found)) => return Err(format!("the gate blocks a valid run: {found:?}")),
        (Verdict::Blocks(what), Err(found)) => {
            ensure(found.iter().any(|x| x.contains(what.as_str())), || format!("no finding with „{what}“: {found:?}"))?;
            ensure(w.accept_proposal().is_err(), || "a blocked proposal was accepted".into())?;
            true
        }
        (Verdict::Blocks(what), Ok(())) => return Err(format!("the gate passes, expected a finding with „{what}“")),
    };

    let with_notes: BTreeSet<ElementId> = start.iter().copied().chain(notes.iter().copied()).collect();
    let ai_gone = |w: &Workspace| -> Result<(), String> {
        for text in &expect.texts {
            ensure(count_text(w, page, text) == 0, || format!("„{text}“ is still there"))?;
        }
        ensure(ids(w, page) == with_notes, || "the sheet is not as before with the user's notes".into())?;
        ensure(w.doc.page_nums() == start_pages, || format!("sheets {:?}, expected {start_pages:?}", w.doc.page_nums()))?;
        ensure(devices(w).iter().all(|d| start_devices.contains(d)), || "devices of the AI are still there".into())
    };
    match end {
        End::Discard => {
            w.discard_proposal().ok_or("nothing to discard")?;
            ai_gone(w)
        }
        End::AcceptUndoRedo => {
            w.accept_proposal_with(blocked)?;
            let accepted = ids(w, page);
            ensure(exec(w, "edit.undo").ok, || "undo failed".into())?;
            ai_gone(w)?;
            ensure(exec(w, "edit.redo").ok, || "redo failed".into())?;
            for text in &expect.texts {
                ensure(count_text(w, page, text) == 1, || format!("„{text}“ {} times after redo", count_text(w, page, text)))?;
            }
            ensure(ids(w, page) == accepted, || "redo does not give the accepted sheet".into())?;
            // what was accepted is in the project: saved and opened again, texts and descriptions are there once
            w.save()?;
            let path = w.doc.path.clone().ok_or("no project path")?;
            let again = Workspace::open(&path);
            for text in &expect.texts {
                ensure(count_text(&again, page, text) == 1, || format!("„{text}“ {} times after reopening", count_text(&again, page, text)))?;
            }
            labels_once(&again, &expect.labels).map_err(|e| format!("after reopening: {e}"))
        }
    }
}

/// The task of `by`; a subtask is created on its first call, on the sheet its lead is on.
fn actor(w: &mut Workspace, lead: u64, children: &mut Vec<(u8, u64)>, by: Actor) -> Result<u64, String> {
    let (n, agent) = match by {
        Actor::Lead => return Ok(lead),
        Actor::Child(n) => (n, CHILD_AGENT),
        Actor::Sub(n, agent) => (n, agent),
    };
    if let Some(c) = children.iter().find(|c| c.0 == n) {
        return Ok(c.1);
    }
    let c = w.ai_new_task(agent).ok_or(format!("no agent {agent}"))?;
    let at = task(w, lead).ctx_page;
    let s = task(w, c);
    s.parent = Some(lead);
    s.ctx_page = at;
    children.push((n, c));
    Ok(c)
}

/// A run as the benchmark counts it: a faulty one is never accepted, a valid one never blocked.
fn counted(o: Outcome) -> Result<(), String> {
    ensure(!o.faulty_accepted(), || "a faulty run would be accepted".into())?;
    ensure(!o.false_block(), || format!("a valid run is blocked: {:?}", o.gate))
}

/// Every element of every sheet with its sheet.
fn all_ids(w: &Workspace) -> HashSet<(i64, ElementId)> {
    w.doc.page_nums().into_iter().flat_map(|n| ids_of(w, n).into_iter().map(move |id| (n, id))).collect()
}

/// Every device of every sheet: sheet, id and class.
fn devices(w: &Workspace) -> HashSet<(i64, ElementId, Class)> {
    let mut out = HashSet::new();
    for n in w.doc.page_nums() {
        if let Some(m) = w.doc.model(n) {
            out.extend(m.devices.iter().map(|d| (n, d.id, d.class)));
        }
    }
    out
}

/// Each description is shown by exactly one device over all sheets.
fn labels_once(w: &Workspace, labels: &[&str]) -> Result<(), String> {
    for label in labels {
        let n: usize = w.doc.page_nums().into_iter().filter_map(|p| w.doc.model(p)).map(|m| m.devices.iter().filter(|d| d.text(&Field::Desc).is_some_and(|t| t.text == *label)).count()).sum();
        ensure(n == 1, || format!("description „{label}“ on {n} devices"))?;
    }
    Ok(())
}

/// The company keeps a typical or an article: written where the program reads them.
fn keep(c: Company) -> Result<(), String> {
    match c {
        Company::Typical(t) => {
            let dir = kxcore::ai::typicals::company_typicals_dir();
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let text = serde_json::to_string(&t).map_err(|e| e.to_string())?;
            std::fs::write(dir.join(format!("{}.json", t.name.replace(|c: char| !c.is_alphanumeric(), "_"))), text).map_err(|e| e.to_string())
        }
        Company::Article(a) => {
            let mut cat = kxcatalog::Catalog::open(&kxcore::settings::catalog_dir());
            cat.save_product(*a, None, &kxcatalog::Author("Firma".into()), "").map(|_| ()).map_err(|e| e.to_string())
        }
    }
}

fn task(w: &mut Workspace, id: u64) -> &mut ChatSession {
    w.ai.sessions.iter_mut().find(|s| s.id == id).expect("task")
}

/// The user places a text with the mouse in the top left of the drawing frame (an undo step of its own).
pub(crate) fn user_note(w: &mut Workspace, page: i64, text: &str) -> Result<ElementId, String> {
    let frame = w.doc.model(page).ok_or("sheet gone")?.header.frame;
    ensure(exec(w, "tool.text").ok, || "text tool".into())?;
    w.input(InputEv { kind: "down".into(), page, x: frame[0] + 20.0, y: frame[1] + 20.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    let r = exec_arg(w, "tool.text.commit", Some(&format!("10,5\n{text}")));
    ensure(r.ok, || r.message.clone())?;
    ensure(exec(w, "tool.select").ok, || "select tool".into())?;
    let m = w.doc.model(page).ok_or("sheet gone")?;
    m.texts.iter().find(|t| t.text == text).map(|t| t.id).ok_or_else(|| format!("note „{text}“ not placed"))
}
