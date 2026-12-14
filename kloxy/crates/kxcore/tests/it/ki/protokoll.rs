//! Every changing AI tool is a transaction. Its result names the operations (`changes`, one line per operation with
//! its handle), the proposal counts new, deleted and changed objects from the operations, and discarding takes
//! everything back. On the sample project Mehrzweckhalle Nord, without symbol library.

use kxagents::agents::Store;
use kxcore::{exec, Workspace};
use serde_json::{json, Value};

/// Working copy of the sample project Mehrzweckhalle Nord, opened; hold the project as long as the workspace.
fn mehrzweckhalle(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("protokoll-{tag}"));
    let mut w = Workspace::open_ewf(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    (w, p)
}

fn changes(v: &Value) -> Vec<String> {
    v["changes"].as_array().map(|a| a.iter().filter_map(|l| l.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// The handle in square brackets at the end of a line.
fn handle_in(line: &str) -> u64 {
    line.rsplit('[').next().and_then(|r| r.strip_suffix(']')).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("no handle in \"{line}\""))
}

#[test]
fn every_changing_tool_reports_its_operations_and_the_proposal_counts_them() {
    let (mut w, _p) = mehrzweckhalle("ops");
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = 102;
    let original = w.doc.session.as_ref().unwrap().model(102).unwrap();

    // reading changes nothing and reports nothing
    let (page, _) = w.ai_tool(z, "get_page", &json!({"page": 102})).unwrap();
    assert!(page.get("changes").is_none());
    let dev = page["devices"].as_array().unwrap().iter().find(|d| d["tag"].as_str().is_some_and(|t| t.starts_with('-'))).expect("a device with a tag").clone();
    let (dh, tag) = (dev["handle"].as_u64().unwrap(), dev["tag"].as_str().unwrap().to_string());

    // a new wire: the result names it with its handle
    let (v, _) = w.ai_tool(z, "draw_wire", &json!({"points": [[200, 300], [200, 400]]})).unwrap();
    let lines = changes(&v);
    let new = lines.iter().find(|l| l.starts_with("neu: Leitung (200, 300)–(200, 400)")).unwrap_or_else(|| panic!("{lines:?}"));
    let wire = handle_in(new);
    let m = w.doc.session.as_ref().unwrap().model(102).unwrap();
    assert!(m.wires.iter().any(|x| kxewf::model::handle(x.id) == wire), "the handle is the new wire");

    // moving a device: the device as one operation, the wires dragged along with it
    let (v, _) = w.ai_tool(z, "move_objects", &json!({"handles": [dh], "dx": 0, "dy": 20})).unwrap();
    let lines = changes(&v);
    assert!(lines.iter().any(|l| l.starts_with(&format!("verschoben um (0, 20): Gerät {tag}")) && handle_in(l) == dh), "{lines:?}");

    // a text: old and new stand in the report
    let (v, _) = w.ai_tool(z, "add_text", &json!({"x": 300, "y": 300, "text": "Probe"})).unwrap();
    let text = handle_in(changes(&v).iter().find(|l| l.starts_with("neu: Text „Probe“")).unwrap());
    let (v, _) = w.ai_tool(z, "set_text", &json!({"handle": text, "text": "Probe 2"})).unwrap();
    assert_eq!(changes(&v), vec![format!("„Probe“ → „Probe 2“: Text „Probe 2“ [{text}]")]);

    // the proposal counts from the operations: wire and text new, the device changed; exactly the new ones are green
    let p = w.ai_snapshot().proposal.expect("proposal open");
    assert_eq!(p.new_objects, 2);
    assert!(p.modified >= 1 && p.removed == 0, "{} changed, {} deleted", p.modified, p.removed);
    assert!(p.new.contains(&wire) && p.new.contains(&text) && !p.new.contains(&dh), "{:?}", p.new);

    // discarding takes everything back; the ids the proposal used are not given again
    w.discard_proposal();
    let now = w.doc.session.as_ref().unwrap().model(102).unwrap();
    assert!(now.next_id > original.next_id, "{:?} after {:?}", now.next_id, original.next_id);
    assert_eq!(kxmodel::Sheet { next_id: original.next_id, ..(*now).clone() }, *original);
}

/// Bytes and ids of all loaded sheets.
fn pages_now(w: &Workspace) -> Vec<(i64, Vec<u8>, Vec<u32>)> {
    let s = w.doc.session.as_ref().unwrap();
    let mut v: Vec<(i64, Vec<u8>, Vec<u32>)> = s.page_list().iter().filter_map(|(n, _)| s.doc(*n).map(|d| (*n, d.to_bytes(), d.ids()))).collect();
    v.sort_by_key(|x| x.0);
    v
}

#[test]
fn undo_and_redo_run_on_the_changes_and_say_what_they_take_back() {
    let (mut w, _p) = mehrzweckhalle("undo");
    w.doc.session.as_mut().unwrap().ensure_loaded(102).unwrap();
    let original = pages_now(&w);
    let m = w.doc.session.as_ref().unwrap().model(102).unwrap();
    let dev = m.devices.iter().find(|d| d.tag().starts_with('-')).unwrap().clone();
    let wire = m.wires.iter().find(|x| !dev.pins.iter().any(|p| x.ends_at(p.at))).unwrap().id;

    // two steps: move a device (the wires go along), then delete a wire
    w.doc.checkpoint();
    w.doc.session.as_mut().unwrap().move_objects(102, &dev.members, 20.0, 0.0);
    let moved = pages_now(&w);
    w.doc.checkpoint();
    w.doc.session.as_mut().unwrap().delete_objects(102, &[wire]);
    let deleted = pages_now(&w);

    let out = exec(&mut w, "edit.undo");
    assert!(out.ok && out.message.starts_with("Rückgängig: Leitung") && out.message.ends_with("gelöscht."), "{}", out.message);
    assert!(pages_now(&w) == moved, "first step back: as after moving");
    let out = exec(&mut w, "edit.undo");
    assert!(out.ok && out.message.starts_with("Rückgängig: "), "{}", out.message);
    assert!(pages_now(&w) == original, "both steps back: bytes and ids as before");
    assert!(!exec(&mut w, "edit.undo").ok, "nothing left");

    let out = exec(&mut w, "edit.redo");
    assert!(out.ok && out.message.starts_with("Wiederholt: "), "{}", out.message);
    assert!(pages_now(&w) == moved);
    exec(&mut w, "edit.redo");
    assert!(pages_now(&w) == deleted, "redone up to the last state");

    // and back again, after redoing
    exec(&mut w, "edit.undo");
    exec(&mut w, "edit.undo");
    assert!(pages_now(&w) == original);
}
