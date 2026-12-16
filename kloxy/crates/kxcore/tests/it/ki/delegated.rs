//! Delegated edits in one proposal: a subtask writes into the proposal of its lead and stays the author of its change,
//! nested commands and scripts are one change each. On sheet 102 of Mehrzweckhalle Nord, without a model. What the
//! preview, the gate, discard, undo and redo make of such runs is checked by the fixtures in `replay`.

use super::both::{model, on_sample, PAGE};
use kxcore::Workspace;
use serde_json::json;

/// The agent with the right to give subtasks.
const LEAD: u64 = 7;
/// The drafter.
const DRAFTER: u64 = 1;

/// A lead task and a subtask of it, both on `PAGE`.
fn lead_and_child(w: &mut Workspace) -> (u64, u64) {
    let lead = w.ai_new_task(LEAD).unwrap();
    let child = w.ai_new_task(DRAFTER).unwrap();
    for s in w.ai.sessions.iter_mut() {
        if s.id == child {
            s.parent = Some(lead);
        }
        if s.id == lead || s.id == child {
            s.ctx_page = PAGE;
        }
    }
    (lead, child)
}

/// The handle of a text an AI tool placed.
fn add_text(w: &mut Workspace, task: u64, x: f64, text: &str) -> u64 {
    w.ai_tool(task, "add_text", &json!({"x": x, "y": 300, "text": text})).unwrap_or_else(|e| panic!("{e}"));
    kxmodel::handle(model(w).texts.iter().find(|t| t.text == text).expect("the new text").id)
}

fn texts(w: &Workspace, text: &str) -> usize {
    model(w).texts.iter().filter(|t| t.text == text).count()
}

/// Bug: a command the AI ran was recorded twice, once by the command and once by the tool around it; the proposal then
/// believed the user had worked in between.
#[test]
fn a_command_of_the_ai_is_recorded_once() {
    on_sample("delegated-command", |mut w| {
        let (lead, _) = lead_and_child(&mut w);
        w.ai_tool(lead, "run_command", &json!({"id": "term.number", "all": true, "start": 500})).unwrap_or_else(|e| panic!("{e}"));
        let p = w.doc.proposal.current.as_ref().expect("proposal open");
        let k = w.doc.kloxy.as_ref().unwrap();
        assert_eq!(p.steps().len(), 1, "one step for one command");
        assert!(!p.user_worked(k), "nobody but the AI worked");
    });
}

/// A command inside a script belongs to the script's one step.
#[test]
fn a_script_with_a_command_is_recorded_once() {
    on_sample("delegated-script", |mut w| {
        let (_, child) = lead_and_child(&mut w);
        let code = "kx.run_command({ id: \"term.number\", all: true, start: 500 });\nkx.add_text({ x: 200, y: 300, text: \"Aus dem Skript\" });";
        w.ai_tool(child, "run_script", &json!({ "code": code })).unwrap_or_else(|e| panic!("{e}"));
        let p = w.doc.proposal.current.as_ref().expect("proposal open");
        let k = w.doc.kloxy.as_ref().unwrap();
        assert_eq!(p.steps().len(), 1, "the script is one step");
        assert!(!p.user_worked(k));
        w.discard_proposal().unwrap();
        assert_eq!(texts(&w, "Aus dem Skript"), 0);
    });
}

/// Bug: a command recorded itself in the proposal, then the script around it aborted; the record kept a step the
/// schematic no longer had.
#[test]
fn an_aborted_script_leaves_no_step_of_its_command_behind() {
    on_sample("delegated-abort", |mut w| {
        let (lead, _) = lead_and_child(&mut w);
        add_text(&mut w, lead, 600.0, "Text des Leiters");
        let code = "kx.run_command({ id: \"term.number\", all: true, start: 500 });\nthrow new Error(\"halt\");";
        w.ai_tool(lead, "run_script", &json!({ "code": code })).unwrap_err();
        assert_eq!(w.doc.proposal.current.as_ref().expect("proposal open").steps().len(), 1, "only the lead's text");
    });
}

/// The proposal belongs to the lead's task and the person signed in; every change keeps the task and tool that made it.
#[test]
fn every_change_keeps_its_author_and_the_proposal_its_owner() {
    use kxcore::users::{Role, SignedIn, SignedInHere};
    on_sample("delegated-author", |mut w| {
        let _who = SignedInHere::enter(SignedIn::named("anna", "Anna Muster", &[Role::Draw]));
        let (lead, child) = lead_and_child(&mut w);
        let by_lead = add_text(&mut w, lead, 600.0, "Text des Leiters");
        let by_child = add_text(&mut w, child, 200.0, "Text des Unterauftrags");
        w.ai_tool(child, "run_script", &json!({ "code": "kx.add_text({ x: 300, y: 300, text: \"Aus dem Skript\" });" })).unwrap_or_else(|e| panic!("{e}"));
        let scripted = kxmodel::handle(model(&w).texts.iter().find(|t| t.text == "Aus dem Skript").expect("text of the script").id);
        let p = w.doc.proposal.current.as_ref().expect("proposal open");
        assert_eq!((p.session_id, p.person.as_str()), (lead, "Anna Muster"));
        let who = |h: u64| p.author_of(PAGE, kxmodel::from_handle(h).unwrap()).map(|a| (a.task, a.tool.clone()));
        assert_eq!(who(by_lead), Some((lead, "add_text".into())));
        assert_eq!(who(by_child), Some((child, "add_text".into())));
        assert_eq!(who(scripted), Some((child, "run_script".into())));
        let tasks: Vec<u64> = p.authors().iter().map(|a| a.task).collect();
        assert_eq!(tasks, [lead, child, child], "one author per step");
        assert!(p.authors().iter().all(|a| !a.agent.is_empty()));
    });
}
