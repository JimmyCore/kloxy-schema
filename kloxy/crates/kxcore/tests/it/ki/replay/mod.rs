//! Offline fixtures of agent runs: a recorded sequence of tool calls, as the models of a lead and its subtasks would
//! emit them, with the user working beside them, and the outcome the proposal must have. Every fixture runs twice on a
//! fresh copy of Mehrzweckhalle Nord: once ending in discard, once in accept, undo and redo. No model, no network.
//!
//! A new case is one more entry in [`cases::all`]: the request, the calls (derived from the model of the sheet, never
//! from fixed positions) and what is expected. A faulty variant expects [`Verdict::Blocks`], its valid counterpart
//! [`Verdict::Passes`].

mod cases;

use super::both::on_sample;
use kxagents::agents::ChatSession;
use kxcore::{exec, exec_arg, InputEv, Workspace};
use kxmodel::{ElementId, Sheet};
use serde_json::Value;
use std::collections::BTreeSet;

/// The agent with the right to give subtasks.
const LEAD_AGENT: u64 = 7;
/// The drafter, the agent of every subtask.
const CHILD_AGENT: u64 = 1;

/// Who makes a call: the lead task, or its subtask number `n` (created on its first call).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    Lead,
    Child(u8),
}

/// One recorded step of a run.
pub enum Step {
    /// a tool call of `by`, which must succeed
    Call { by: Actor, tool: &'static str, input: Value },
    /// the user places this text with the mouse beside the proposal
    UserNote(&'static str),
}

/// What the check gate must say about the finished proposal.
pub enum Verdict {
    /// no new findings: automatic acceptance takes it
    Passes,
    /// a new finding containing this text blocks acceptance
    Blocks(String),
}

/// The expected outcome of a fixture.
pub struct Expect {
    /// free texts the AI adds: the preview shows each as new, exactly once
    pub texts: Vec<&'static str>,
    /// new objects the preview counts
    pub new_objects: usize,
    pub verdict: Verdict,
}

pub struct Fixture {
    pub id: &'static str,
    /// the request in the words of a user
    pub prompt: &'static str,
    /// the sheet the user and the agents work on
    pub page: i64,
    /// the recorded run and its expected outcome, read from the sheet before the run
    pub run: fn(&Sheet) -> (Vec<Step>, Expect),
}

/// How the run ends.
#[derive(Clone, Copy, Debug)]
enum End {
    Discard,
    AcceptUndoRedo,
}

/// Runs every fixture with both ends; returns what did not hold, one line each.
fn replay_all() -> Vec<String> {
    let mut failed = Vec::new();
    for f in cases::all() {
        for end in [End::Discard, End::AcceptUndoRedo] {
            let tag = format!("replay-{}-{end:?}", f.id);
            if let Err(e) = on_sample(&tag, |mut w| replay(&mut w, &f, end)) {
                failed.push(format!("{} „{}“ ({end:?}): {e}", f.id, f.prompt));
            }
        }
    }
    failed
}

/// The state the run checks against: ids on the sheet and the texts of the AI.
fn ids(w: &Workspace, page: i64) -> BTreeSet<ElementId> {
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
    let lead = w.ai_new_task(LEAD_AGENT).ok_or("no lead agent")?;
    task(w, lead).ctx_page = page;
    let mut children: Vec<(u8, u64)> = Vec::new();
    let mut notes: Vec<ElementId> = Vec::new();
    for step in steps {
        match step {
            Step::Call { by, tool, input } => {
                let id = match by {
                    Actor::Lead => lead,
                    Actor::Child(n) => match children.iter().find(|c| c.0 == n) {
                        Some(c) => c.1,
                        None => {
                            let c = w.ai_new_task(CHILD_AGENT).ok_or("no drafter")?;
                            let s = task(w, c);
                            s.parent = Some(lead);
                            s.ctx_page = page;
                            children.push((n, c));
                            c
                        }
                    },
                };
                w.ai_tool(id, tool, &input).map_err(|e| format!("{by:?} {tool}: {e}"))?;
            }
            Step::UserNote(text) => notes.push(user_note(w, page, text)?),
        }
    }

    // the preview: one proposal of the lead, each text of the AI green once, the user's notes not
    let p = w.ai_snapshot().proposal.ok_or("no proposal open")?;
    ensure(p.session == lead, || format!("the proposal belongs to task {}, not to the lead {lead}", p.session))?;
    ensure(p.new_objects == expect.new_objects, || format!("preview counts {} new objects, expected {}", p.new_objects, expect.new_objects))?;
    let m = w.doc.model(page).ok_or("sheet gone")?;
    for text in &expect.texts {
        let found: Vec<ElementId> = m.texts.iter().filter(|t| t.text == *text).map(|t| t.id).collect();
        ensure(found.len() == 1, || format!("„{text}“ {} times on the sheet", found.len()))?;
        ensure(p.new.contains(&kxmodel::handle(found[0])), || format!("„{text}“ is not in the preview"))?;
    }
    for n in &notes {
        ensure(!p.new.contains(&kxmodel::handle(*n)), || "a note of the user is in the preview".into())?;
    }

    // the gate: a faulty run is never accepted automatically
    let gate = w.gate_state();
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
        ensure(ids(w, page) == with_notes, || "the sheet is not as before with the user's notes".into())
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
            ensure(ids(w, page) == accepted, || "redo does not give the accepted sheet".into())
        }
    }
}

fn task(w: &mut Workspace, id: u64) -> &mut ChatSession {
    w.ai.sessions.iter_mut().find(|s| s.id == id).expect("task")
}

/// The user places a text with the mouse in the top left of the drawing frame (an undo step of its own).
fn user_note(w: &mut Workspace, page: i64, text: &str) -> Result<ElementId, String> {
    let frame = w.doc.model(page).ok_or("sheet gone")?.header.frame;
    ensure(exec(w, "tool.text").ok, || "text tool".into())?;
    w.input(InputEv { kind: "down".into(), page, x: frame[0] + 20.0, y: frame[1] + 20.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    let r = exec_arg(w, "tool.text.commit", Some(&format!("10,5\n{text}")));
    ensure(r.ok, || r.message.clone())?;
    ensure(exec(w, "tool.select").ok, || "select tool".into())?;
    let m = w.doc.model(page).ok_or("sheet gone")?;
    m.texts.iter().find(|t| t.text == text).map(|t| t.id).ok_or_else(|| format!("note „{text}“ not placed"))
}

#[test]
fn every_fixture_ends_as_expected() {
    let failed = replay_all();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
