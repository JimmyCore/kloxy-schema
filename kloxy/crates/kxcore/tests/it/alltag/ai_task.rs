//! An AI task without a model: the tools a model would call run through the app's path on a sheet the user made. The
//! proposal waits for the user, is accepted as one step or discarded without a trace; accepted and saved, the work is in
//! the EWF project.

use super::hilfe::*;
use kxcore::settings::SettingsHere;
use kxcore::workspace::PROPOSAL_OPEN;
use kxcore::{exec, Workspace};
use serde_json::json;

/// A task of the first agent that works on `page`.
fn task_on(w: &mut Workspace, page: i64) -> u64 {
    w.ai.agents = kxagents::agents::Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    let z = w.ai_new_task(1).expect("a task");
    w.ai.sessions.iter_mut().find(|s| s.id == z).expect("its session").ctx_page = page;
    z
}

#[test]
fn a_proposal_with_a_contactor_and_a_feeder_is_accepted_in_one_step_and_is_in_the_ewf_project_after_save() {
    let _settings = SettingsHere::enter();
    let (mut w, p) = open("ai-accept");
    let (num, _) = new_sheet(&mut w, "Auftrag", "elektro");
    let z = task_on(&mut w, num);
    let contactor = w.doc.book.search("Schütz", false, 5).first().expect("a contactor symbol").id.clone();
    let devices0 = w.doc.model(num).unwrap().devices.len();

    // what a model does: look at the sheet, place a contactor and a feeder, wire the coil to both terminals
    let (page, _) = w.ai_tool(z, "get_page", &json!({ "page": num })).expect("get_page");
    assert!(page["devices"].as_array().is_some_and(|d| d.is_empty()), "the sheet is empty: {page}");
    let (v, _) = w.ai_tool(z, "place_symbol", &json!({ "symbol_id": contactor, "path": 2 })).expect("place_symbol");
    assert!(w.proposal_open(), "the first tool opens the proposal: {v}");
    let (v, line) = w.ai_tool(z, "place_field_feeder", &json!({ "device": "Magnetventil", "x": 600 })).expect("place_field_feeder");
    assert!(line.contains("Feldabgang") || line.contains("gesetzt"), "{line}");
    let m = w.doc.model(num).unwrap();
    let strip = m.devices.iter().find(|d| d.class == kxmodel::Class::Terminal && !d.tag().is_empty()).expect("the strip").tag();
    let coil = m.devices.iter().find(|d| d.class == kxmodel::Class::Coil).expect("the contactor").tag();
    let r = w.ai_tool(z, "connect", &json!({ "links": [{ "from": format!("{coil}:A1"), "to": format!("{strip}:1") }, { "from": format!("{coil}:A2"), "to": format!("{strip}:2") }] }));
    assert!(r.is_ok(), "connect: {r:?} after {v}");
    assert!(w.doc.model(num).unwrap().devices.len() > devices0 + 3, "contactor and feeder are drawn");

    // while the proposal is open the project is not saved; it is a state of its own, one undo step when accepted
    let saving = exec(&mut w, "file.save");
    assert!(!saving.ok && saving.message.contains(PROPOSAL_OPEN), "{}", saving.message);
    if let Err(open) = w.gate_state() {
        panic!("the gate holds the finished proposal: {open:?}");
    }
    let drawn = w.doc.model(num).unwrap();
    w.accept_proposal().expect("accepted");
    assert!(!w.proposal_open());
    assert_eq!(w.doc.model(num).unwrap().devices.len(), drawn.devices.len());
    save(&mut w);
    let e = ewf_sheet(p.path(), num);
    assert_same_drawing(&w.doc.model(num).unwrap(), &e);
    assert_eq!(tags(&e), tags(&w.doc.model(num).unwrap()));
    // the path rule named the new devices when the proposal was accepted: the EWF sheet has the names and the connections
    let named = |m: &kxmodel::Sheet, class| m.devices.iter().find(|d| d.class == class && !d.tag().is_empty()).map(|d| d.tag()).expect("a device of the class");
    let (coil, strip) = (named(&w.doc.model(num).unwrap(), kxmodel::Class::Coil), named(&w.doc.model(num).unwrap(), kxmodel::Class::Terminal));
    assert_eq!((named(&e, kxmodel::Class::Coil), named(&e, kxmodel::Class::Terminal)), (coil.clone(), strip.clone()));
    let pin = |m: &kxmodel::Sheet, tag: &str, name: &str| m.devices.iter().find(|d| d.tag() == tag).and_then(|d| d.pin(name)).map(|p| p.id).unwrap_or_else(|| panic!("{tag}:{name}"));
    let terminal = |m: &kxmodel::Sheet, n: &str| {
        m.devices.iter().find(|d| d.class == kxmodel::Class::Terminal && d.pin(n).is_some()).and_then(|d| d.pin(n)).map(|p| p.id).unwrap_or_else(|| panic!("terminal {n}"))
    };
    for (a, n) in [("A1", "1"), ("A2", "2")] {
        assert!(same_net(&e, pin(&e, &coil, a), terminal(&e, n)), "{coil}:{a} reaches terminal {n} in the EWF sheet");
    }

    // one undo step takes the whole AI work back, redo brings it again
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(w.doc.model(num).unwrap().devices.len(), devices0, "the accepted proposal is one step");
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(w.doc.model(num).unwrap().devices.len(), drawn.devices.len());
}

#[test]
fn a_discarded_proposal_leaves_neither_the_sheet_nor_the_ewf_project_changed() {
    let _settings = SettingsHere::enter();
    let (mut w, p) = open("ai-discard");
    let (num, _) = new_sheet(&mut w, "Auftrag", "elektro");
    save(&mut w);
    let saved = ewf_sheet(p.path(), num);
    let before = w.doc.model(num).unwrap();
    let z = task_on(&mut w, num);
    w.ai_tool(z, "place_field_feeder", &json!({ "device": "Magnetventil", "x": 400 })).expect("place_field_feeder");
    assert!(w.proposal_open() && w.doc.model(num).unwrap().devices.len() > before.devices.len());
    assert!(w.discard_proposal().is_some());
    assert!(!w.proposal_open());
    let after = w.doc.model(num).unwrap();
    assert_eq!((after.devices.len(), after.wires.len(), after.order.len()), (before.devices.len(), before.wires.len(), before.order.len()), "the sheet is as before");
    assert!(!w.info().dirty, "nothing to save after the discard");
    save(&mut w);
    assert_eq!(ewf_sheet(p.path(), num).order.len(), saved.order.len(), "the EWF sheet is as before");
}
