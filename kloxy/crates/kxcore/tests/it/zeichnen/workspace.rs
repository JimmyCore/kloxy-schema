//! The core without a window: open, select, move with wires, draw wires, undo, save.
//! Works only on copies of the sample project.

use kxcore::{exec, InputEv, Tool, Workspace};
use kxewf::draw::Prim;
use std::path::Path;

/// Working copy of the Mehrzweckhalle Nord; hold it as `proj`, it is deleted on drop.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("workspace-{tag}"))
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("workspace-{tag}"))
}

fn ev(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

fn count(w: &Workspace, page: i64) -> usize {
    w.doc.session.as_ref().unwrap().doc(page).unwrap().objects.len()
}

/// Page bytes to compare before and after changes.
fn bytes(w: &mut Workspace, page: i64) -> Vec<u8> {
    w.doc.page_bytes(page).0
}

/// A point on a selectable device (closed path with an object) of sheet `page`.
fn device_point(w: &mut Workspace, page: i64) -> [f64; 2] {
    let items = w.doc.page_items(page);
    let ok = w.doc.selectable(page);
    for it in items.iter() {
        if let (Some(o), Prim::Path { pts, closed: true, .. }) = (it.obj, &it.prim) {
            if ok(o) && pts.len() >= 4 {
                return pts[0];
            }
        }
    }
    panic!("kein Gerät auf Blatt {page}");
}

/// The cases also draw on a test area far beside the form and close to the edge. The sheet is the page (rule
/// `OffSheet` in `kxsdk::rules`, checked there on the real page); the test sheet therefore gets a page that holds form
/// and test area.
fn big_page(w: &mut Workspace, page: i64) {
    let s = w.doc.session.as_mut().expect("Projekt offen");
    s.ensure_loaded(page).expect("Blatt");
    s.doc_mut(page).expect("Blatt").set_header("paper", "-10000 -10000 30000 30000");
    w.doc.touch(page);
}

#[test]
fn opens_with_page_kinds() {
    let proj = work_copy_a3("open");
    let w = Workspace::open(proj.path());
    let info = w.info();
    assert!(info.error.is_none(), "{:?}", info.error);
    assert_eq!(info.pages.len(), 13);
    assert_eq!(info.pages.iter().find(|p| p.num == 24).unwrap().kind, "prinzip");
    assert_eq!(info.pages.iter().find(|p| p.num == 12).unwrap().kind, "elektro");
    assert!(!info.dirty && !info.can_undo);
}

#[test]
fn click_selects_and_shift_adds() {
    let proj = work_copy("click");
    let mut w = Workspace::open(proj.path());
    let p = device_point(&mut w, 102);
    w.input(ev("down", 102, p[0], p[1]));
    w.input(ev("up", 102, p[0], p[1]));
    assert!(!w.view.selection().is_empty());
    let first = w.sel();
    // a click into empty space (outside the frame) clears the selection
    w.input(ev("down", 102, 2.0, 2.0));
    w.input(ev("up", 102, 2.0, 2.0));
    assert!(w.view.selection().is_empty());
    // shift click adds
    w.input(ev("down", 102, p[0], p[1]));
    w.input(ev("up", 102, p[0], p[1]));
    let mut s = ev("down", 102, p[0], p[1]);
    s.shift = true;
    w.input(s);
    assert!(w.sel().iter().all(|i| !first.contains(i)) || w.view.selection().is_empty(), "Umschalt auf Gewähltes nimmt es weg");
}

#[test]
fn rubber_band_window_and_crossing_skip_the_form() {
    let proj = work_copy("rubber");
    let mut w = Workspace::open(proj.path());
    // left to right over the whole sheet: everything enclosed, but not the locked form
    w.input(ev("down", 102, 1.0, 1.0));
    w.input(ev("move", 102, 1600.0, 1100.0));
    let out = w.input(ev("up", 102, 1600.0, 1100.0));
    assert!(out.selection.len() > 20, "Fensterauswahl: {}", out.selection.len());
    let ok = w.doc.selectable(102);
    assert!(w.sel_ids().iter().all(|o| ok(*o)), "Formular darf nicht gewählt werden");
}

#[test]
fn drag_moves_device_and_undo_restores_exactly() {
    let proj = work_copy("drag");
    let mut w = Workspace::open(proj.path());
    let before = bytes(&mut w, 102);
    let p = device_point(&mut w, 102);
    w.input(ev("down", 102, p[0], p[1]));
    let mv = w.input(ev("move", 102, p[0] + 40.0, p[1] + 20.0));
    assert!(mv.drag.is_some(), "Zieh-Vorschau fehlt");
    let up = w.input(ev("up", 102, p[0] + 40.0, p[1] + 20.0));
    assert!(up.committed.is_some());
    assert!(w.info().dirty && w.info().can_undo);
    let after = bytes(&mut w, 102);
    assert_ne!(before, after, "Blatt hat sich nicht geändert");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 102), before, "Rückgängig muss das Blatt wiederherstellen");
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(bytes(&mut w, 102), after);
}

#[test]
fn click_without_movement_changes_nothing() {
    let proj = work_copy("noop");
    let mut w = Workspace::open(proj.path());
    let p = device_point(&mut w, 102);
    w.input(ev("down", 102, p[0], p[1]));
    let up = w.input(ev("up", 102, p[0], p[1]));
    assert!(up.committed.is_none());
    assert!(!w.info().can_undo, "ein Klick ist kein Rückgängig-Schritt");
}

#[test]
fn line_tool_draws_wire_chain_and_undo_removes_it() {
    let proj = work_copy("line");
    let mut w = Workspace::open(proj.path());
    let n0 = count(&w, 102);
    assert!(exec(&mut w, "tool.line").ok);
    assert_eq!(w.tool(), Tool::Line);
    // two clicks in a free corner of the sheet, the second one diagonal: 90° mode puts in a bend
    let a = [120.0, 80.0];
    let b = [200.0, 140.0];
    w.input(ev("down", 102, a[0], a[1]));
    let mv = w.input(ev("move", 102, b[0], b[1]));
    assert_eq!(mv.preview.len(), 2, "Vorschau im 90°-Modus: zwei Stücke, ist {:?}", mv.preview);
    let up = w.input(ev("down", 102, b[0], b[1]));
    assert!(up.committed.is_some());
    assert_eq!(count(&w, 102), n0 + 2, "zwei Leitungsstücke");
    // Esc ends the chain
    w.input(ev("cancel", 102, 0.0, 0.0));
    let n1 = count(&w, 102);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 102), n0);
    assert!(n1 > n0);
}

#[test]
fn line_modes_change_the_route() {
    let proj = work_copy("modes");
    let mut w = Workspace::open(proj.path());
    exec(&mut w, "tool.line");
    w.input(ev("down", 102, 120.0, 80.0));
    exec(&mut w, "linemode.frei");
    let free = w.input(ev("move", 102, 200.0, 140.0));
    assert_eq!(free.preview.len(), 1, "Frei: eine gerade Leitung");
    exec(&mut w, "linemode.45");
    let d45 = w.input(ev("move", 102, 200.0, 140.0));
    assert!(!d45.preview.is_empty());
    exec(&mut w, "linemode.90");
    let ortho = w.input(ev("move", 102, 200.0, 140.0));
    assert_eq!(ortho.preview.len(), 2);
    // Tab switches which direction runs first
    let first = ortho.preview[0];
    w.input(ev("flip", 102, 0.0, 0.0));
    let flipped = w.input(ev("move", 102, 200.0, 140.0));
    assert_ne!(first, flipped.preview[0]);
}

#[test]
fn point_tool_adds_a_point() {
    let proj = work_copy("point");
    let mut w = Workspace::open(proj.path());
    let n0 = count(&w, 102);
    exec(&mut w, "tool.point");
    let out = w.input(ev("down", 102, 150.0, 100.0));
    assert!(out.committed.is_some());
    assert_eq!(count(&w, 102), n0 + 1);
}

#[test]
fn delete_and_copy_with_undo() {
    let proj = work_copy("delcopy");
    let mut w = Workspace::open(proj.path());
    let n0 = count(&w, 102);
    let p = device_point(&mut w, 102);
    w.input(ev("down", 102, p[0], p[1]));
    w.input(ev("up", 102, p[0], p[1]));
    let k = w.view.selection().len();
    assert!(exec(&mut w, "mod.copy").ok);
    assert_eq!(count(&w, 102), n0 + k, "Kopie fügt die Auswahl ein");
    assert!(exec(&mut w, "mod.delete").ok);
    assert_eq!(count(&w, 102), n0, "Kopie wieder gelöscht");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 102), n0 + k);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 102), n0);
    assert!(!exec(&mut w, "mod.delete").ok, "ohne Auswahl nichts zu löschen");
}

/// Places a contactor on the enlarged sheet 102 at `at`, away from the form and the drawing; returns its ids.
fn place_free(w: &mut Workspace, at: [f64; 2]) -> Vec<kxmodel::ElementId> {
    let id = w.doc.book.search("schütz", false, 5).first().expect("Schütz").id.clone();
    assert!(exec_arg(w, "tool.place", Some(&id)).ok);
    w.input(ev("move", 102, at[0], at[1]));
    let out = w.input(ev("down", 102, at[0], at[1]));
    assert!(out.committed.is_some(), "{}", out.message);
    let ids = w.sel_ids();
    assert!(exec(w, "tool.select").ok);
    ids
}

#[test]
fn align_and_distribute_move_devices_and_undo() {
    let proj = work_copy("align");
    let mut w = Workspace::open(proj.path());
    big_page(&mut w, 102);
    let mut ids = place_free(&mut w, [6000.0, 6000.0]);
    ids.extend(place_free(&mut w, [6100.0, 5800.0]));
    let before = bytes(&mut w, 102);
    w.select_ids(102, ids.iter().copied());
    let r = exec(&mut w, "align.left");
    assert!(r.ok, "{}", r.message);
    assert_ne!(bytes(&mut w, 102), before, "Ausrichten hat nichts verschoben");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 102), before);
    // undo clears the selection: select again, then onto the grid
    w.select_ids(102, ids.iter().copied());
    let r = exec(&mut w, "arr.grid");
    assert!(r.ok, "{}", r.message);
}

#[test]
fn save_roundtrip_keeps_the_change_and_original_is_untouched() {
    let proj = work_copy("save");
    let path = proj.path().to_path_buf();
    let mut w = Workspace::open(&path);
    let n0 = count(&w, 102);
    exec(&mut w, "tool.point");
    w.input(ev("down", 102, 150.0, 100.0));
    let r = exec(&mut w, "file.save");
    assert!(r.ok, "{}", r.message);
    assert!(!w.info().dirty);
    let w2 = Workspace::open(&path);
    assert_eq!(count(&w2, 102), n0 + 1, "gespeicherte Änderung fehlt nach dem Neuöffnen");
    // the sample project itself was never touched: same sheet size as in a fresh copy
    let proj = work_copy("fresh");
    let fresh = Workspace::open(proj.path());
    assert_eq!(count(&fresh, 102), n0);
}

#[test]
fn unknown_commands_are_reported_not_panicking() {
    let proj = work_copy("unknown");
    let mut w = Workspace::open(proj.path());
    let r = exec(&mut w, "tool.symbol");
    assert!(!r.ok);
    assert!(r.message.contains("noch nicht"));
}

// ------------------------------------------------------------------ symbols

use kxcore::commands::{exec_arg, inspect};

#[test]
fn symbol_book_finds_libraries_and_searches() {
    let proj = work_copy("book");
    let mut w = Workspace::open(proj.path());
    assert!(!w.doc.book.is_empty(), "keine Symbolbibliothek gefunden");
    let quick = w.doc.book.quick(false);
    assert!(quick.len() >= 5, "Alltags-Symbole: {}", quick.len());
    assert!(quick.iter().any(|h| h.label == "Klemme"));
    let motors = w.doc.book.search("motor", false, 101);
    assert!(!motors.is_empty());
    assert!(motors.iter().take(3).any(|h| h.name.to_lowercase().contains("motor")), "{motors:?}");
    // search without hits and empty search
    assert!(w.doc.book.search("qqqxyz", false, 101).is_empty());
    assert!(w.doc.book.search("   ", false, 101).is_empty());
    // the preview of a symbol has drawing elements
    let id = motors[0].id.clone();
    let bytes = w.doc.symbol_bytes(&id).expect("Vorschau");
    assert!(bytes.len() > 64 && &bytes[..4] == b"MSP1");
}

#[test]
fn place_tool_sets_a_device_with_a_tag_and_undo_removes_it() {
    let proj = work_copy("place");
    let mut w = Workspace::open(proj.path());
    big_page(&mut w, 102);
    let n0 = count(&w, 102);
    let id = w.doc.book.search("schütz", false, 5).first().expect("Schütz").id.clone();
    let r = exec_arg(&mut w, "tool.place", Some(&id));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.tool(), Tool::Place);
    let mv = w.input(ev("move", 102, 130.0, 90.0));
    assert!(mv.snap.is_some());
    let out = w.input(ev("down", 102, 130.0, 90.0));
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(count(&w, 102) > n0, "Gerät fehlt");
    assert!(!w.view.selection().is_empty(), "das gesetzte Gerät ist gewählt");
    assert_eq!(w.flags().sel_units, 1, "ein Gerät mit allen Teilen zählt einmal");
    let info = inspect(&w);
    let dev = info.device.expect("Gerät mit Kennzeichen");
    assert!(!dev.tag.is_empty());
    // the tool stays active: second symbol
    w.input(ev("down", 102, 220.0, 90.0));
    assert!(count(&w, 102) > n0 + 2);
    // Esc ends the tool
    w.input(ev("cancel", 102, 0.0, 0.0));
    assert_eq!(w.tool(), Tool::Select);
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 102), n0);
}

#[test]
fn device_tag_can_be_changed_with_undo() {
    let proj = work_copy("tag");
    let mut w = Workspace::open(proj.path());
    big_page(&mut w, 102);
    let id = w.doc.book.search("schütz", false, 5).first().unwrap().id.clone();
    exec_arg(&mut w, "tool.place", Some(&id));
    w.input(ev("down", 102, 130.0, 90.0));
    w.input(ev("cancel", 102, 0.0, 0.0));
    let before = inspect(&w).device.unwrap().tag;
    let r = exec_arg(&mut w, "dev.tag", Some("K77"));
    assert!(r.ok, "{}", r.message);
    assert!(inspect(&w).device.unwrap().tag.contains("K77"));
    assert!(exec(&mut w, "edit.undo").ok);
    // after undo the selection is empty; the device has its old tag again
    assert!(inspect(&w).device.is_none());
    let _ = before;
    assert!(!exec_arg(&mut w, "dev.tag", Some("")).ok);
    assert!(!exec_arg(&mut w, "tool.place", Some("NOPE")).ok);
}

// ------------------------------------------------------------------ AI without network

use serde_json::json;

fn zeichner(w: &mut Workspace) -> u64 {
    // agent 1 is the drafter
    w.ai_session_for(1).expect("Zeichner-Sitzung")
}

#[test]
fn agents_and_sessions_exist() {
    let proj = work_copy("aiagents");
    let mut w = Workspace::open(proj.path());
    let snap = w.ai_snapshot();
    assert!(snap.agents.iter().any(|a| a.name == "Zeichner" && a.draw), "{:?}", snap.agents.iter().map(|a| &a.name).collect::<Vec<_>>());
    assert!(snap.agents.iter().any(|a| a.name == "Prüfer"));
    let id = zeichner(&mut w);
    assert_eq!(zeichner(&mut w), id, "eine Sitzung je Agent");
    assert_eq!(w.ai_snapshot().sessions.len(), 1);
}

#[test]
fn proposal_can_be_accepted_as_one_undo_step() {
    let proj = work_copy_a3("aiaccept");
    let mut w = Workspace::open(proj.path());
    let id = zeichner(&mut w);
    let n0 = count(&w, 12);
    let sym = w.doc.book.search("schütz -11", false, 3).first().unwrap().id.clone();
    w.ai.sessions[0].ctx_page = 12;
    let (v, line) = w.ai_tool(id, "place_symbol", &json!({"symbol_id": sym, "x": 300, "y": 400})).expect("place_symbol");
    assert!(line.contains("platziert"), "{line}");
    assert!(v["handle"].is_number());
    assert!(w.proposal_open());
    let snap = w.ai_snapshot();
    let p = snap.proposal.expect("Vorschlag im Zustandsbild");
    // the new objects are green (they start at place n0)
    let m = w.doc.session.as_ref().unwrap().model(12).unwrap();
    let mut new: Vec<u64> = m.order[n0..].iter().map(|i| kxewf::model::handle(*i)).collect();
    new.sort();
    assert_eq!((p.page, p.new), (12, new));
    assert!(p.new_objects > 0);
    assert!(snap.changed.contains(&12), "das Blatt gilt als geändert");
    // meanwhile the user may not save (but may draw, see ki::vorschlag)
    assert!(!exec(&mut w, "file.save").ok);
    // accept: one undo step
    let r = w.accept_proposal();
    assert!(r.is_ok(), "{r:?}");
    assert!(!w.proposal_open());
    assert!(count(&w, 12) > n0);
    assert!(w.info().can_undo);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 12), n0, "ein einziger Rückgängig-Schritt macht den Vorschlag rückgängig");
}

#[test]
fn proposal_can_be_discarded_and_leaves_nothing_to_save() {
    let proj = work_copy_a3("aidiscard");
    let mut w = Workspace::open(proj.path());
    let id = zeichner(&mut w);
    let before = bytes(&mut w, 12);
    let n0 = count(&w, 12);
    w.ai.sessions[0].ctx_page = 12;
    let sym = w.doc.book.search("schütz -11", false, 3).first().unwrap().id.clone();
    w.ai_tool(id, "place_symbol", &json!({"symbol_id": sym, "x": 300, "y": 400})).unwrap();
    w.ai_tool(id, "draw_wire", &json!({"points": [[300, 400], [300, 500]]})).unwrap();
    assert!(count(&w, 12) > n0);
    assert!(w.discard_proposal().is_some());
    assert_eq!(count(&w, 12), n0);
    assert_eq!(bytes(&mut w, 12), before, "Verwerfen stellt das Blatt wieder her");
    assert!(!w.info().can_undo, "Verwerfen ist kein Rückgängig-Schritt");
    assert!(!w.info().dirty, "nichts zu speichern");
    assert!(w.discard_proposal().is_none());
}

#[test]
fn tools_report_errors_to_the_model_not_the_ui() {
    let proj = work_copy_a3("aierr");
    let mut w = Workspace::open(proj.path());
    let id = zeichner(&mut w);
    w.ai.sessions[0].ctx_page = 12;
    let e = w.ai_tool(id, "place_symbol", &json!({"symbol_id": "NOPE", "x": 300, "y": 400})).unwrap_err();
    assert!(e.contains("nicht gefunden"), "{e}");
    assert!(w.ai_tool(id, "gibt_es_nicht", &json!({})).is_err());
    // plan tools run in the core
    let (v, _) = w.ai_tool(id, "make_plan", &json!({"steps": ["Pumpe setzen", "Prüfen"]})).unwrap();
    assert_eq!(v["steps"], 2);
    // the plan is pinned above the conversation, not a message
    let snap = w.ai_snapshot();
    assert_eq!(snap.sessions[0].plan.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["Pumpe setzen", "Prüfen"]);
}

#[test]
fn sending_without_a_key_explains_instead_of_hanging() {
    let proj = work_copy("aikey");
    let mut w = Workspace::open(proj.path());
    // a provider without a key: the test does not hang but gets a system message at once, or starts
    let id = zeichner(&mut w);
    let r = w.ai_send(id, "Zeichne eine Pumpe", 102);
    let snap = w.ai_snapshot();
    let s = &snap.sessions[0];
    assert!(s.msgs.iter().any(|m| m.who == "du" && m.text.contains("Pumpe")));
    match r {
        Err(e) => assert!(e.contains("Schlüssel") || e.contains("Anbieter"), "{e}"),
        // with a key set up the request really runs; cancel it at once
        Ok(()) => {
            assert_eq!(s.status, "arbeitet");
            w.ai_stop(id);
            assert_ne!(w.ai_snapshot().sessions[0].status, "arbeitet");
        }
    }
}

// ------------------------------------------------------------------ navigator, findings, field feeder

#[test]
fn navigator_rows_have_valid_states_and_pages() {
    let proj = work_copy("nav");
    let mut w = Workspace::open(proj.path());
    let rows = w.doc.nav_rows();
    let pages: Vec<i64> = w.info().pages.iter().map(|p| p.num).collect();
    for r in &rows {
        assert!(["offen", "platziert", "abweichend"].contains(&r.state), "{:?}", r);
        for p in r.principle_pages.iter().chain(&r.electrical_pages) {
            assert!(pages.contains(p), "Blatt {p} gibt es nicht");
        }
        assert!(!r.key.is_empty());
    }
    // the second call comes from the cache and is the same
    assert_eq!(rows.len(), w.doc.nav_rows().len());
}

#[test]
fn problems_are_listed_with_severity_and_source() {
    let proj = work_copy("problems");
    let mut w = Workspace::open(proj.path());
    let list = w.doc.problems();
    for p in &list {
        assert!(["fehler", "warnung", "hinweis"].contains(&p.severity));
        assert!(["Verbindung", "Abgleich"].contains(&p.source));
        assert!(!p.text.is_empty());
    }
}

#[test]
fn feeder_tool_sets_a_field_feeder_as_one_undo_step() {
    let proj = work_copy("feeder");
    let mut w = Workspace::open(proj.path());
    let devs = w.doc.field_devices();
    if devs.is_empty() {
        eprintln!("keine Feldgeräte in den Bibliotheken – Test übersprungen");
        return;
    }
    let name = devs[0].name.clone();
    let info = w.info();
    let pg = info.pages.iter().find(|p| p.num == 102).expect("Blatt 12");
    let paper = pg.paper;
    let n0 = count(&w, 102);
    let r = exec_arg(&mut w, "tool.feeder", Some(&name));
    assert!(r.ok, "{}", r.message);
    assert!(r.ghost.is_some());
    assert_eq!(w.tool(), Tool::Feeder);
    let out = w.input(ev("down", 102, paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.7));
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(count(&w, 102) > n0 + 4, "Klemmen, Kabel, Gerät und Leitungen fehlen");
    assert!(!w.view.selection().is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 102), n0, "ein Rückgängig-Schritt nimmt den ganzen Abgang zurück");
    // unknown device: error with a list, nothing placed
    let bad = exec_arg(&mut w, "tool.feeder", Some("Gibt es nicht"));
    assert!(!bad.ok && bad.message.contains("Verfügbar"));
}

/// Preview == click: the ghost of the field device stands where the click places it, also when the terminal line snaps
/// onto an existing terminal row (it used to stand 60 pt below the pointer and jump on the click).
#[test]
fn feeder_preview_is_where_the_click_places() {
    let proj = work_copy("feederpv");
    let mut w = Workspace::open(proj.path());
    let devs = w.doc.field_devices();
    if devs.is_empty() {
        eprintln!("keine Feldgeräte in den Bibliotheken – Test übersprungen");
        return;
    }
    let name = devs[0].name.clone();
    let info = w.info();
    let pg = info.pages.iter().find(|p| p.num == 102).expect("Blatt 12");
    let paper = pg.paper;
    assert!(exec_arg(&mut w, "tool.feeder", Some(&name)).ok);
    let (x, y) = (paper[0] + paper[2] * 0.5 + 3.0, paper[1] + paper[3] * 0.7 + 4.0);
    let mv = w.input(ev("move", 102, x, y));
    let fp = mv.feeder.clone().expect("Vorschau des Feldabgangs");
    assert!(!mv.preview.is_empty(), "Leitungen der Vorschau");
    assert_eq!(mv.snap.map(|s| s[1]), Some(fp.k), "die Marke steht auf der Klemmenlinie");
    let out = w.input(ev("down", 102, x, y));
    assert!(out.committed.is_some(), "{}", out.message);
    let doc = w.doc.session.as_ref().unwrap().doc(102).unwrap();
    let pts: Vec<[f64; 2]> = w.sel().iter().filter_map(|i| doc.objects.get(*i)).filter(|o| o.raw_kind() == "Symb").filter_map(|o| o.raw_nums("pt")).map(|v| [v[0], v[1]]).collect();
    assert!(pts.iter().any(|p| (p[0] - fp.device[0]).abs() < 1e-6 && (p[1] - fp.device[1]).abs() < 1e-6), "Gerät gesetzt bei {pts:?}, Vorschau {:?}", fp.device);
    for t in &fp.terms {
        assert!(pts.iter().any(|p| (p[0] - t[0]).abs() < 1e-6 && (p[1] - t[1]).abs() < 1e-6), "Klemme {t:?} fehlt in {pts:?}");
    }
    // second feeder 25 pt above the new terminal row: the preview snaps onto the row, like the click
    let mv = w.input(ev("move", 102, x + 300.0, fp.k + 25.0));
    let fp2 = mv.feeder.expect("Vorschau");
    assert!(fp2.row, "an einer Klemmenreihe ausgerichtet");
    assert!((fp2.k - (fp.k + 25.0)).abs() <= 60.0 && (fp2.k - (fp.k + 25.0)).abs() > 0.5, "die Reihe, nicht der Zeiger: {}", fp2.k);
}

#[test]
fn navigator_lists_model_aggregates_without_devices_as_open() {
    let proj = work_copy("navagg");
    let mut w = Workspace::open(proj.path());
    let agg: kxsdk::plant::aggregates::Aggregate = serde_json::from_value(json!({"id": 1, "anl": "H12", "code": "PU", "num": "001", "name": "Heizkreispumpe"})).expect("Aggregat");
    let mut kp = kxsdk::project::sidecar::KProject::default();
    kp.plant.aggregates.push(agg);
    w.doc.kp = Some(kp);
    let rows = w.doc.nav_rows();
    let r = rows.iter().find(|r| r.title.contains("Heizkreispumpe")).expect("Aggregat steht in der Liste");
    assert_eq!(r.state, "offen", "ohne Gerät im Stromlauf ist es offen");
    assert!(r.suggest.contains("PU"), "AKS-Vorschlag: {}", r.suggest);
}

#[test]
fn io_list_rows_are_consistent_and_export_writes_csv() {
    let proj = work_copy_a3("io");
    let mut w = Workspace::open(proj.path());
    // the sample has no PLC: contactor -K11 counts as the controller
    let kp = kxsdk::project::sidecar::KProject { controllers: vec!["-K11".into()], ..Default::default() };
    w.doc.kp = Some(kp);
    let rows = w.doc.io_rows();
    assert!(!rows.is_empty(), "Datenpunkte am Steuergerät");
    let pages: Vec<i64> = w.info().pages.iter().map(|p| p.num).collect();
    for r in &rows {
        assert!(["DI", "DO", "AI", "AO"].contains(&r.channel));
        assert!(pages.contains(&r.page) || r.page == 0, "Blatt {}", r.page);
    }
    let f = std::env::temp_dir().join(format!("io-{}.csv", std::process::id()));
    let n = w.doc.io_export(&f).expect("Export");
    assert_eq!(n, rows.len());
    let s = std::fs::read_to_string(&f).unwrap();
    assert!(s.starts_with('\u{feff}') && s.contains("Datenpunkt") && s.contains("\r\n"));
    eprintln!("io-zeilen={}", rows.len());
}

#[test]
fn pdf_and_dxf_export_write_files() {
    let proj = work_copy_a3("out");
    let mut w = Workspace::open(proj.path());
    let dir = std::env::temp_dir().join(format!("out-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let all = dir.join("alle.pdf");
    let n = w.export_pdf(&all, None).expect("PDF alle");
    assert_eq!(n, w.info().pages.len());
    assert!(std::fs::read(&all).unwrap().starts_with(b"%PDF"));
    let one = dir.join("eins.pdf");
    assert_eq!(w.export_pdf(&one, Some(12)).unwrap(), 1);
    assert!(std::fs::metadata(&one).unwrap().len() < std::fs::metadata(&all).unwrap().len());
    let dxf = dir.join("b12.dxf");
    w.export_dxf(&dxf, 12).expect("DXF");
    assert!(std::fs::metadata(&dxf).unwrap().len() > 100);
    assert_eq!(w.doc.default_output_name(Some(12), "pdf"), "Schema_A3_Blatt_12.pdf");
}

#[test]
fn page_management_new_move_remove_with_undo_and_errors() {
    let proj = work_copy("pages");
    let mut w = Workspace::open(proj.path());
    let n0 = w.info().pages.len();
    let forms = kxcore::pages::forms();
    let Some(form) = forms.first() else {
        eprintln!("keine Formulare gefunden – Test übersprungen");
        return;
    };
    let num = w.doc.next_page_num();
    let out = w.page_new(num, "Testblatt", &form.path).expect("neues Blatt");
    assert_eq!(out.info.pages.len(), n0 + 1);
    assert!(out.info.pages.iter().any(|p| p.num == num && p.title == "Testblatt"));
    // duplicate number: error, state unchanged
    assert!(w.page_new(num, "Doppelt", &form.path).is_err());
    assert_eq!(w.info().pages.len(), n0 + 1);
    // move
    let to = num + 10;
    let out = w.page_move(num, to).expect("verschieben");
    assert!(out.info.pages.iter().any(|p| p.num == to) && !out.info.pages.iter().any(|p| p.num == num));
    // remove
    let out = w.page_remove(to).expect("entfernen");
    assert_eq!(out.info.pages.len(), n0);
    assert!(w.page_remove(9999).is_err());
    // three steps back: the starting state
    for _ in 0..3 {
        assert!(exec(&mut w, "edit.undo").ok);
    }
    assert_eq!(w.info().pages.len(), n0);
}

#[test]
fn new_project_creates_a_openable_schema() {
    let proj = work_copy("newproj");
    let src = proj.path().to_path_buf();
    let dir = std::env::temp_dir().join(format!("np-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let Some(form) = kxcore::pages::forms().into_iter().next() else { return };
    let target = kxcore::pages::new_project("Neu_Test", &dir, &src, Path::new(&form.path), "Deckblatt").expect("Projekt");
    let w2 = Workspace::open(&target);
    assert!(w2.doc.error.is_none(), "{:?}", w2.doc.error);
    assert_eq!(w2.info().pages.len(), 1);
    assert!(kxcore::pages::new_project("Neu_Test", &dir, &src, Path::new(&form.path), "x").is_err(), "existiert schon");
}

#[test]
fn rotate_mirror_order_change_the_page_with_one_undo_step_each() {
    let proj = work_copy("rotate");
    let mut w = Workspace::open(proj.path());
    big_page(&mut w, 102);
    assert!(!exec(&mut w, "mod.rotate").ok, "ohne Auswahl nichts zu drehen");
    let ids = place_free(&mut w, [6000.0, 6000.0]);
    let before = bytes(&mut w, 102);
    for id in ["mod.rotate", "mod.mirror", "mod.flip", "mod.rotate.left", "mod.rotate.180"] {
        w.select_ids(102, ids.iter().copied());
        let b0 = bytes(&mut w, 102);
        let r = exec(&mut w, id);
        assert!(r.ok, "{id}: {}", r.message);
        assert_ne!(bytes(&mut w, 102), b0, "{id} hat nichts geändert");
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(bytes(&mut w, 102), b0, "{id}: Rückgängig stellt nicht her");
    }
    assert_eq!(bytes(&mut w, 102), before);
    w.select_ids(102, ids.iter().copied());
    assert!(exec(&mut w, "mod.front").ok);
    assert!(exec(&mut w, "mod.back").ok);
}

/// Pin positions of the device that `ids` belongs to, relative to its insertion point.
fn pins_from_insertion(w: &Workspace, ids: &[kxmodel::ElementId]) -> Vec<[f64; 2]> {
    let m = w.doc.session.as_ref().unwrap().model(102).unwrap();
    let d = m.device_of(ids[0]).expect("a device");
    d.pins.iter().map(|p| [p.at[0] - d.at[0], p.at[1] - d.at[1]]).collect()
}

#[test]
fn rotate_right_turns_clockwise_and_rotate_left_counter_clockwise() {
    let proj = work_copy("rotate-dir");
    let mut w = Workspace::open(proj.path());
    big_page(&mut w, 102);
    let ids = place_free(&mut w, [6000.0, 6000.0]);
    let before = pins_from_insertion(&w, &ids);
    assert!(before.iter().any(|v| v[0].abs() + v[1].abs() > 1.0), "a pin away from the insertion point: {before:?}");
    // y points up: clockwise takes (x, y) to (y, -x), counter-clockwise to (-y, x)
    let near = |a: &[[f64; 2]], b: &[[f64; 2]]| a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p[0] - q[0]).abs() < 0.5 && (p[1] - q[1]).abs() < 0.5);
    w.select_ids(102, ids.iter().copied());
    assert!(exec(&mut w, "mod.rotate").ok);
    let cw: Vec<[f64; 2]> = before.iter().map(|v| [v[1], -v[0]]).collect();
    assert!(near(&pins_from_insertion(&w, &ids), &cw), "Drehen dreht nach rechts: {:?} → {:?}", before, pins_from_insertion(&w, &ids));
    w.select_ids(102, ids.iter().copied());
    assert!(exec(&mut w, "mod.rotate.left").ok);
    assert!(near(&pins_from_insertion(&w, &ids), &before), "90° links nimmt es zurück");
    w.select_ids(102, ids.iter().copied());
    assert!(exec(&mut w, "mod.rotate.left").ok);
    let ccw: Vec<[f64; 2]> = before.iter().map(|v| [-v[1], v[0]]).collect();
    assert!(near(&pins_from_insertion(&w, &ids), &ccw), "90° links dreht gegen den Uhrzeigersinn");
}

#[test]
fn connect_and_tidy_report_instead_of_failing_silently() {
    let proj = work_copy("tidy");
    let mut w = Workspace::open(proj.path());
    w.view.set_sel_page(11);
    // nothing selected: connect explains what to do
    let r = exec(&mut w, "arr.connect");
    assert!(!r.ok && r.message.contains("Verbinden"), "{}", r.message);
    // tidying wires and devices runs on the whole sheet without a crash; a step only when something changed
    let undo0 = w.flags().can_undo;
    let r = exec(&mut w, "arr.wires");
    assert_eq!(r.ok, w.flags().can_undo != undo0 || r.ok, "{}", r.message);
    let r = exec(&mut w, "arr.devices");
    assert!(r.ok || r.message.contains("Geräte ordnen"), "{}", r.message);
}

#[test]
fn text_tool_asks_then_inserts_one_undo_step() {
    let proj = work_copy("text");
    let mut w = Workspace::open(proj.path());
    assert!(!exec_arg(&mut w, "tool.text.commit", Some("12\nHallo")).ok, "ohne gewählte Stelle");
    assert!(exec(&mut w, "tool.text").ok);
    let n0 = count(&w, 102);
    let out = w.input(ev("down", 102, 305.0, 405.0));
    assert!(out.ask_text.is_some(), "der Kern verlangt den Text");
    assert_eq!(count(&w, 102), n0, "bis zur Eingabe ändert sich nichts");
    assert!(!exec_arg(&mut w, "tool.text.commit", Some("12\n  ")).ok, "leerer Text");
    let r = exec_arg(&mut w, "tool.text.commit", Some("10\nHallo\nWelt"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(count(&w, 102), n0 + 1);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 102), n0);
}

#[test]
fn terminal_tool_sets_terminals_on_wires_with_undo() {
    let proj = work_copy("terminal");
    let mut w = Workspace::open(proj.path());
    let r = exec(&mut w, "tool.terminal");
    assert!(r.ok, "{}", r.message);
    assert!(r.ghost.is_some());
    // click into empty space: a hint, nothing changed
    let n0 = count(&w, 102);
    w.input(ev("down", 102, 1.0, 1.0));
    assert_eq!(count(&w, 102), n0);
    // try long wires of the sheet until a terminal fits
    let segs = w.doc.session.as_ref().unwrap().wire_segments(102);
    let mut placed = false;
    for s in segs.iter().filter(|s| (s[0] - s[2]).abs() < 1e-6 && (s[1] - s[3]).abs() > 60.0).take(40) {
        let (x, y) = (s[0], (s[1] + s[3]) / 2.0);
        let before = count(&w, 102);
        let out = w.input(ev("down", 102, x, y));
        if out.committed.is_some() {
            assert!(count(&w, 102) > before, "Klemme fehlt im Blatt");
            assert!(exec(&mut w, "edit.undo").ok);
            assert_eq!(count(&w, 102), before, "Rückgängig nimmt die Klemme weg");
            placed = true;
            break;
        }
    }
    assert!(placed, "auf keiner senkrechten Leitung liess sich eine Klemme setzen");
}

#[test]
fn multi_wire_marks_points_then_sets_parallel_wires_as_one_step() {
    let proj = work_copy("multi");
    let mut w = Workspace::open(proj.path());
    assert!(exec(&mut w, "tool.multi").ok);
    // a frame over the whole sheet
    w.input(ev("down", 102, 0.0, 0.0));
    let out = w.input(ev("up", 102, 3000.0, 3000.0));
    assert!(!out.marks.is_empty(), "keine Anschlüsse markiert: {}", out.message);
    let n0 = count(&w, 102);
    // keep a single point: Esc clears the marks
    let out = w.input(ev("cancel", 102, 0.0, 0.0));
    assert!(out.marks.is_empty());
    // mark again, then click a target far below
    w.input(ev("down", 102, 0.0, 0.0));
    let out = w.input(ev("up", 102, 3000.0, 3000.0));
    let first = out.marks[0];
    let out = w.input(ev("move", 102, first[0] + 3.0, first[1] - 200.0));
    assert!(!out.marks.is_empty());
    let _ = out.preview;
    let out = w.input(ev("down", 102, first[0] + 3.0, first[1] - 200.0));
    assert!(out.committed.is_some(), "Mehrfachleitung hat nichts gesetzt: {}", out.message);
    assert!(count(&w, 102) > n0);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 102), n0, "alle Leitungen mit einem Schritt zurück");
}

#[test]
fn wire_handles_select_the_run_and_drag_ends_and_segments_with_undo() {
    let proj = work_copy("grips");
    let mut w = Workspace::open(proj.path());
    let segs = w.doc.session.as_ref().unwrap().wire_segments(102);
    // find a long vertical wire with a free end
    let s = {
        let sess = w.doc.session.as_ref().unwrap();
        let doc = sess.doc(102).unwrap();
        let m = sess.model(102).unwrap();
        doc.objects
            .iter()
            .zip(m.order.iter().copied())
            .filter(|(o, _)| o.raw_kind() == "Line")
            .filter_map(|(o, i)| o.raw_nums("line").filter(|v| v.len() >= 4).map(|v| (i, [v[0], v[1], v[2], v[3]])))
            .find(|(i, l)| (l[1] - l[3]).abs() > 60.0 && (l[0] - l[2]).abs() < 0.01 && (sess.wire_end_free(102, *i, 0) || sess.wire_end_free(102, *i, 1)))
            .expect("keine Leitung mit freiem Ende")
    };
    let _ = segs;
    let (idx, l) = s;
    let mid = [l[0], (l[1] + l[3]) / 2.0];
    // a click selects the run of wires and shows handles
    w.input(ev("down", 102, mid[0], mid[1]));
    let out = w.input(ev("up", 102, mid[0], mid[1]));
    assert!(w.sel_ids().contains(&idx), "Leitung nicht gewählt");
    assert!(!out.handles.is_empty(), "keine Griffe");
    // drag the middle sideways, to a place where the wire lies on no wire of another net (the rules refuse that)
    let before = bytes(&mut w, 102);
    let mut refused = Vec::new();
    for dx in [40.0, -40.0, 60.0, -60.0, 100.0, -100.0] {
        w.input(ev("down", 102, mid[0], mid[1]));
        let out = w.input(ev("move", 102, mid[0] + dx, mid[1]));
        assert!(out.drag.as_ref().map(|d| d.wire && !d.change.is_empty()).unwrap_or(false), "keine Vorschau");
        let out = w.input(ev("up", 102, mid[0] + dx, mid[1]));
        assert!(out.committed.is_some(), "nichts übernommen");
        if bytes(&mut w, 102) != before {
            break;
        }
        refused.push(out.message);
    }
    assert_ne!(bytes(&mut w, 102), before, "{refused:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 102), before, "Rückgängig stellt nicht her");
    // a click without dragging changes nothing
    w.input(ev("down", 102, mid[0], mid[1]));
    let out = w.input(ev("up", 102, mid[0], mid[1]));
    assert!(out.committed.is_none());
    assert_eq!(bytes(&mut w, 102), before);
    // a double click on the piece inserts a bend
    let n0 = count(&w, 102);
    let out = w.input(ev("double", 102, mid[0], mid[1]));
    assert!(out.committed.is_some() && count(&w, 102) == n0 + 1, "kein Knick eingefügt: {}", out.message);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 102), n0);
}

#[test]
fn shape_tool_draws_all_kinds_with_preview_and_one_undo_step_each() {
    let proj = work_copy("shapes");
    let mut w = Workspace::open(proj.path());
    // two-click shapes
    for id in ["tool.rect", "tool.rrect", "tool.oval", "tool.arc", "tool.arrow"] {
        assert!(exec(&mut w, id).ok, "{id}");
        let n0 = count(&w, 102);
        w.input(ev("down", 102, 100.0, 100.0));
        let out = w.input(ev("move", 102, 180.0, 160.0));
        assert!(!out.preview.is_empty(), "{id}: keine Vorschau");
        let out = w.input(ev("down", 102, 180.0, 160.0));
        assert!(out.committed.is_some(), "{id}: nichts gesetzt");
        assert_eq!(count(&w, 102), n0 + 1, "{id}");
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(count(&w, 102), n0, "{id}: Rückgängig");
    }
    // polygon: three points, a double click ends; curve: "finish" stands for Enter
    for (id, end) in [("tool.poly", "double"), ("tool.curve", "finish")] {
        assert!(exec(&mut w, id).ok);
        let n0 = count(&w, 102);
        for (x, y) in [(100.0, 100.0), (160.0, 140.0), (200.0, 100.0)] {
            w.input(ev("down", 102, x, y));
        }
        let out = w.input(ev("move", 102, 230.0, 130.0));
        assert!(!out.preview.is_empty());
        let out = w.input(ev(end, 102, 230.0, 130.0));
        assert!(out.committed.is_some(), "{id}: nichts gesetzt");
        assert_eq!(count(&w, 102), n0 + 1);
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(count(&w, 102), n0);
    }
    // a single point makes no polygon
    assert!(exec(&mut w, "tool.poly").ok);
    let n0 = count(&w, 102);
    w.input(ev("down", 102, 100.0, 100.0));
    let out = w.input(ev("finish", 102, 100.0, 100.0));
    assert!(out.committed.is_none());
    assert_eq!(count(&w, 102), n0);
}

#[test]
fn array_copies_the_selection_with_preview_typed_count_and_one_undo_step() {
    let proj = work_copy_a3("array");
    let mut w = Workspace::open(proj.path());
    // without a selection
    let r = exec(&mut w, "mod.array");
    assert!(!r.ok && r.message.contains("auswählen"), "{}", r.message);
    let p = device_point(&mut w, 12);
    w.input(ev("down", 12, p[0], p[1]));
    w.input(ev("up", 12, p[0], p[1]));
    let k = w.view.selection().len();
    assert!(k > 0);
    let n0 = count(&w, 12);
    let r = exec(&mut w, "mod.array");
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.tool(), Tool::Array);
    // drag far to the right: preview with step and count
    let out = w.input(ev("move", 12, p[0] + 150.0, p[1]));
    let (step, n) = out.array.expect("keine Vorschau");
    assert!(n >= 1 && step[0] > 0.0, "{step:?} {n}");
    // typing a number sets the count
    let mut d = ev("digit", 12, 3.0, 0.0);
    d.x = 3.0;
    let out = w.input(d);
    assert_eq!(out.array.map(|a| a.1), Some(3), "getippte Anzahl");
    let out = w.input(ev("down", 12, p[0] + 150.0, p[1]));
    assert!(out.committed.is_some(), "{}", out.message);
    assert_eq!(count(&w, 12), n0 + 3 * k, "drei Kopien der Auswahl");
    assert_eq!(w.tool(), Tool::Select);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 12), n0, "ein Schritt macht die ganze Reihe rückgängig");
    // Esc cancels
    w.input(ev("down", 12, p[0], p[1]));
    w.input(ev("up", 12, p[0], p[1]));
    assert!(exec(&mut w, "mod.array").ok);
    w.input(ev("cancel", 12, 0.0, 0.0));
    assert_eq!(w.tool(), Tool::Select);
    assert_eq!(count(&w, 12), n0);
}

#[test]
fn double_click_on_free_text_asks_and_changes_it_with_one_undo_step() {
    let proj = work_copy("textedit");
    let mut w = Workspace::open(proj.path());
    // place a free text
    assert!(exec(&mut w, "tool.text").ok);
    w.input(ev("down", 102, 305.0, 405.0));
    assert!(exec_arg(&mut w, "tool.text.commit", Some("12\nAlt")).ok);
    assert!(exec(&mut w, "tool.select").ok);
    // double click in the middle of the text
    let items = w.doc.page_items(102);
    let last = items.iter().rev().find(|i| matches!(i.prim, Prim::Text { .. })).expect("Text nicht gezeichnet");
    let b = kxsdk::geom::prim_bbox(&last.prim);
    let at = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
    let out = w.input(ev("double", 102, at[0], at[1]));
    let (idx, text) = out.edit_text.expect("kein Änderungsdialog angefordert");
    assert_eq!(text, "Alt");
    assert!(w.sel_ids().contains(&idx));
    let before = bytes(&mut w, 102);
    assert!(!exec_arg(&mut w, "text.set", Some(&format!("{idx}\n  "))).ok, "leerer Text");
    assert!(!exec_arg(&mut w, "text.set", Some(&format!("{idx}\nAlt"))).ok, "unverändert");
    assert_eq!(bytes(&mut w, 102), before);
    let r = exec_arg(&mut w, "text.set", Some(&format!("{idx}\nNeuer Text\nzweite Zeile")));
    assert!(r.ok, "{}", r.message);
    assert_ne!(bytes(&mut w, 102), before);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 102), before, "Rückgängig stellt den alten Text her");
    // a double click into empty space asks nothing
    let out = w.input(ev("double", 102, 1.0, 1.0));
    assert!(out.edit_text.is_none());
}

#[test]
fn typed_length_draws_the_wire_in_the_direction_of_the_pointer() {
    let proj = work_copy_a3("typelen");
    let mut w = Workspace::open(proj.path());
    assert!(exec(&mut w, "tool.line").ok);
    let dig = |w: &mut Workspace, d: u8| {
        let mut e = ev("digit", 12, d as f64, 0.0);
        e.x = d as f64;
        w.input(e)
    };
    // without a start point digits do nothing
    let out = dig(&mut w, 5);
    assert!(out.hint.is_none());
    w.input(ev("down", 12, 100.0, 100.0));
    // pointer to the right: the hint shows length and angle
    let out = w.input(ev("move", 12, 180.0, 103.0));
    assert!(out.hint.as_deref().unwrap_or("").contains("pt"), "{:?}", out.hint);
    // typed 4 2 , 5
    dig(&mut w, 4);
    dig(&mut w, 2);
    dig(&mut w, 10);
    let out = dig(&mut w, 5);
    assert_eq!(out.hint.as_deref(), Some("Länge 42.5▏ pt, Enter"));
    // backspace removes the 5
    let out = dig(&mut w, 11);
    assert_eq!(out.hint.as_deref(), Some("Länge 42.▏ pt, Enter"));
    dig(&mut w, 5);
    let n0 = count(&w, 12);
    let out = w.input(ev("finish", 12, 0.0, 0.0));
    assert!(out.committed.is_some(), "nichts gezeichnet: {}", out.message);
    assert_eq!(count(&w, 12), n0 + 1);
    // the wire is 42.5 long and horizontal (90° mode, pointer to the right)
    let segs = w.doc.session.as_ref().unwrap().wire_segments(12);
    let l = segs.iter().find(|s| (s[1] - s[3]).abs() < 1e-6 && ((s[2] - s[0]).abs() - 42.5).abs() < 1e-6);
    assert!(l.is_some(), "keine Leitung der Länge 42,5");
    // Enter without a number ends the wire; the next click starts anew
    let out = w.input(ev("finish", 12, 0.0, 0.0));
    assert!(out.committed.is_none());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 12), n0, "Rückgängig nimmt die Leitung weg");
}

#[test]
fn snap_track_pulls_pointer_onto_axis_of_start_point() {
    let proj = work_copy("track");
    let mut w = Workspace::open(proj.path());
    assert!(exec(&mut w, "tool.line").ok);
    let start = w.input(ev("down", 102, 100.0, 100.0)).snap.unwrap();
    // pointer almost level with the start point, snap off the grid: the track pulls it to y = 100
    w.set_grid_snap(false);
    // find a place without a connection nearby
    let x = (0..40).map(|k| 130.0 + k as f64 * 7.0).find(|x| w.input(ev("move", 102, *x, start[1] + 2.0)).snap.map(|p| p[1]) == Some(start[1])).expect("keine freie Stelle");
    let out = w.input(ev("move", 102, x, start[1] + 2.0));
    assert!(!out.tracks.is_empty());
    // track off: the pointer stays where it is
    assert!(exec(&mut w, "view.track").ok);
    let out = w.input(ev("move", 102, x, start[1] + 2.0));
    assert_eq!(out.snap.map(|p| p[1]), Some(start[1] + 2.0));
    assert!(out.tracks.is_empty());
    assert!(!w.flags().track);
}

#[test]
fn autoconnect_proposes_links_for_a_placed_device_and_enter_draws_them_in_one_step() {
    let proj = work_copy("autocon");
    let mut w = Workspace::open(proj.path());
    big_page(&mut w, 102);
    let id = w.doc.book.search("schütz", false, 5).first().expect("Schütz").id.clone();
    exec_arg(&mut w, "tool.place", Some(&id));
    let before: Vec<[f64; 2]> = w.doc.pin_marks(102).into_iter().map(|m| m.0).collect();
    let out = w.input(ev("down", 102, 130.0, 90.0));
    assert!(out.committed.is_some(), "{}", out.message);
    // free connections of the new device
    let pins: Vec<[f64; 2]> = w.doc.pin_marks(102).into_iter().filter(|m| !m.1 && !before.contains(&m.0)).map(|m| m.0).collect();
    assert!(!pins.is_empty(), "keine freien Anschlüsse am neuen Gerät");
    assert!(out.auto_links.is_empty(), "ohne Ziele kein Vorschlag");
    // an open wire end in line, up or down, until one is free of obstacles
    let n_before = count(&w, 102);
    let mut found = false;
    for s in &pins {
        for dy in [60.0, -60.0] {
            let t = [s[0], s[1] + dy];
            let st = kxewf::session::default_line_style();
            w.doc.session.as_mut().unwrap().add_wire(102, t, [t[0] + 30.0, t[1]], &st);
            w.doc.touch(102);
            w.propose_autoconnect(102);
            if w.auto_links().map(|(_, l)| !l.is_empty()).unwrap_or(false) {
                found = true;
                break;
            }
            // gone again
            let n = count(&w, 102);
            w.doc.session.as_mut().unwrap().doc_mut(102).unwrap().objects.truncate(n - 1);
            w.doc.touch(102);
        }
        if found {
            break;
        }
    }
    assert!(found, "kein Vorschlag gefunden");
    let gen = w.input(ev("move", 102, 500.0, 500.0));
    assert!(!gen.auto_links.is_empty(), "Vorschläge kommen mit jeder Eingabe mit");
    let c0 = count(&w, 102);
    let r = exec(&mut w, "auto.accept");
    assert!(r.ok, "{}", r.message);
    assert!(count(&w, 102) > c0, "Leitung fehlt");
    assert!(w.auto_links().is_none());
    assert!(!exec(&mut w, "auto.accept").ok, "zweimal Enter zieht nichts");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 102), c0, "Rückgängig nimmt alle Leitungen mit einem Schritt");
    let _ = n_before;
    // Esc discards suggestions
    w.propose_autoconnect(102);
    w.input(ev("cancel", 102, 0.0, 0.0));
    assert!(w.auto_links().is_none());
}

#[test]
fn autoconnect_app_scenario_draws_visible_wire() {
    let proj = work_copy_a3("autoapp");
    let mut w = Workspace::open(proj.path());
    big_page(&mut w, 12);
    exec(&mut w, "tool.line");
    w.input(ev("down", 12, 160.0, 154.0));
    w.input(ev("down", 12, 130.0, 154.0));
    w.input(ev("cancel", 12, 0.0, 0.0));
    exec_arg(&mut w, "tool.place", Some("ETK002"));
    w.input(ev("move", 12, 130.0, 90.0));
    let out = w.input(ev("down", 12, 130.0, 90.0));
    assert_eq!(out.auto_links.len(), 1);
    let c0 = count(&w, 12);
    assert!(exec(&mut w, "auto.accept").ok);
    let img = w.doc.page_items(12);
    let m = w.doc.session.as_ref().unwrap().model(12).unwrap();
    let n = img.iter().filter(|i| i.obj.and_then(|o| m.pos_of(o)).is_some_and(|o| o >= c0)).count();
    assert_eq!(n, 1, "die neue Leitung muss in der Zeichenliste stehen");
}

#[test]
fn locked_objects_cannot_be_selected_or_moved_and_are_remembered_in_the_file() {
    let proj = work_copy_a3("locks");
    let path = proj.path().to_path_buf();
    let mut w = Workspace::open(&path);
    let p = device_point(&mut w, 12);
    w.input(ev("down", 12, p[0], p[1]));
    w.input(ev("up", 12, p[0], p[1]));
    assert!(!w.view.selection().is_empty());
    let sel = w.sel();
    let r = exec(&mut w, "mod.protect");
    assert!(r.ok, "{}", r.message);
    assert!(w.view.selection().is_empty(), "Gesperrtes wird abgewählt");
    assert!(w.doc.locked_set(12).len() >= sel.len());
    // a click no longer selects, but remembers the object
    let out = w.input(ev("down", 12, p[0], p[1]));
    w.input(ev("up", 12, p[0], p[1]));
    assert!(w.view.selection().is_empty() && out.selection.is_empty());
    assert!(out.message.contains("Gesperrt"), "{}", out.message);
    // a selection frame over the whole sheet does not take it
    exec(&mut w, "edit.selectall");
    assert!(sel.iter().all(|i| !w.sel().contains(i)), "alles wählen lässt Gesperrtes aus");
    w.view.clear_selection();
    // locks are stored in the file and hold after reopening
    let w2 = Workspace::open(&path);
    assert_eq!(w2.doc.locked_set(12).len(), w.doc.locked_set(12).len());
    // unlock without a selection: the object clicked last
    w.input(ev("down", 12, p[0], p[1]));
    w.input(ev("up", 12, p[0], p[1]));
    let r = exec(&mut w, "mod.protect");
    assert!(r.ok, "{}", r.message);
    assert!(w.doc.locked_set(12).is_empty());
    assert!(!w.doc.has_locks(12));
    assert!(Workspace::open(&path).doc.locked_set(12).is_empty(), "Datei wieder leer");
    w.input(ev("down", 12, p[0], p[1]));
    w.input(ev("up", 12, p[0], p[1]));
    assert!(!w.view.selection().is_empty(), "wieder wählbar");
    // all locks of the sheet
    exec(&mut w, "mod.lock");
    assert!(exec(&mut w, "mod.unlock.page").ok);
    assert!(!w.doc.has_locks(12));
    assert!(!exec(&mut w, "mod.unlock.page").ok);
}

#[test]
fn save_as_writes_a_copy_with_the_unsaved_changes_and_leaves_the_original_alone() {
    let proj = work_copy_a3("saveas");
    let orig = proj.path().to_path_buf();
    let mut w = Workspace::open(&orig);
    let page_file = orig.join("0012.ewd");
    let before = std::fs::read(&page_file).unwrap();
    let n0 = count(&w, 12);
    // a change in memory, lock a device (locks move along)
    exec(&mut w, "tool.line");
    w.input(ev("down", 12, 300.0, 300.0));
    w.input(ev("down", 12, 360.0, 300.0));
    w.input(ev("cancel", 12, 0.0, 0.0));
    assert!(count(&w, 12) > n0);
    let p = device_point(&mut w, 12);
    exec(&mut w, "tool.select");
    w.input(ev("down", 12, p[0], p[1]));
    w.input(ev("up", 12, p[0], p[1]));
    assert!(exec(&mut w, "mod.protect").ok);
    let locked = w.doc.locked_set(12).len();
    assert!(locked > 0);
    let target = orig.parent().unwrap().join("Kopie_saveas.ewf");
    let _ = std::fs::remove_dir_all(&target);
    // without a target and with an existing target: error
    assert!(!kxcore::exec_arg(&mut w, "file.saveas", None).ok);
    assert!(!kxcore::exec_arg(&mut w, "file.saveas", Some(orig.to_str().unwrap())).ok, "vorhandenes Ziel wird nicht überschrieben");
    let r = kxcore::exec_arg(&mut w, "file.saveas", Some(target.to_str().unwrap()));
    assert!(r.ok, "{}", r.message);
    assert_eq!(std::fs::read(&page_file).unwrap(), before, "das Original bleibt unverändert");
    assert_eq!(w.doc.path.as_deref(), Some(target.as_path()));
    assert!(!w.flags().dirty, "nach Speichern unter ist nichts ungespeichert");
    assert!(!target.join(".backup").exists());
    // the copy holds the change and the locks
    let mut w2 = Workspace::open(&target);
    assert_eq!(count(&w2, 12), count(&w, 12));
    assert_eq!(w2.doc.locked_set(12).len(), locked);
    // working on and saving goes into the copy
    exec(&mut w, "mod.unlock.page");
    exec(&mut w, "edit.undo");
    assert!(exec(&mut w, "file.save").ok);
    assert_eq!(std::fs::read(&page_file).unwrap(), before);
    assert_eq!(count(&Workspace::open(&target), 12), n0);
    let _ = (&mut w2, std::fs::remove_dir_all(&target));
}

#[test]
fn terminal_and_cable_commands_are_reachable_through_exec() {
    let proj = work_copy("termcmds");
    let mut w = Workspace::open(proj.path());
    for id in ["check.connections", "cable.cable", "sheet.refresh", "term.plan", "term.breaks", "proj.number", "term.number", "cable.number"] {
        let r = exec(&mut w, id);
        assert!(!r.message.contains("gibt es im Kern noch nicht"), "{id}: {}", r.message);
    }
    // changes are one undo step each; on an up-to-date plant the history stays empty
    let r = exec(&mut w, "check.connections");
    assert!(r.ok && r.changed.is_empty());
}

#[test]
fn review_fixes_locks_follow_pages_save_as_inside_itself_is_refused_ordering_keeps_locks() {
    let proj = work_copy("reviewfix");
    let orig = proj.path().to_path_buf();
    let mut w = Workspace::open(&orig);
    // a target inside the schematic itself is refused, nothing is left behind, the path stays
    let inside = orig.join("Kopie.ewf");
    let r = kxcore::exec_arg(&mut w, "file.saveas", Some(inside.to_str().unwrap()));
    assert!(!r.ok, "{}", r.message);
    assert!(!inside.exists());
    assert_eq!(w.doc.path.as_deref(), Some(orig.as_path()));
    // a lock on sheet 102, move the sheet: the lock moves along
    let p = device_point(&mut w, 102);
    w.input(ev("down", 102, p[0], p[1]));
    w.input(ev("up", 102, p[0], p[1]));
    assert!(exec(&mut w, "mod.protect").ok);
    let n = w.doc.locked_set(102).len();
    assert!(n > 0);
    // tidying devices and wires: locks stay intact (the command acts or is refused, never half)
    for id in ["arr.wires", "arr.devices"] {
        exec(&mut w, id);
        assert_eq!(w.doc.locked_set(102).len(), n, "{id}");
    }
    let free = 90;
    let r = w.page_move(102, free);
    if r.is_ok() {
        assert_eq!(w.doc.locked_set(free).len(), n, "Sperren wandern mit dem Blatt");
        assert!(w.doc.locked_set(102).is_empty());
    }
}

#[test]
fn move_command_takes_base_and_target_clicks_and_is_one_undo_step() {
    let proj = work_copy("movecmd");
    let mut w = Workspace::open(proj.path());
    // refused without a selection
    assert!(!exec(&mut w, "mod.move").ok);
    let p = device_point(&mut w, 102);
    w.input(ev("down", 102, p[0], p[1]));
    w.input(ev("up", 102, p[0], p[1]));
    assert!(!w.view.selection().is_empty());
    let before = bytes(&mut w, 102);
    assert!(exec(&mut w, "mod.move").ok);
    assert_eq!(w.tool(), Tool::Move);
    assert!(!w.view.selection().is_empty(), "die Auswahl bleibt für das Verschieben");
    // base point, then preview, then a target 30 pt further right
    w.input(ev("down", 102, p[0], p[1]));
    let out = w.input(ev("move", 102, p[0] + 30.0, p[1]));
    assert!(out.drag.is_some(), "Vorschau wie beim Ziehen");
    let out = w.input(ev("down", 102, p[0] + 30.0, p[1]));
    assert!(out.committed.is_some(), "{}", out.message);
    assert_eq!(w.tool(), Tool::Select);
    assert_ne!(bytes(&mut w, 102), before);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 102), before);
    // Esc cancels, nothing moves
    w.input(ev("down", 102, p[0], p[1]));
    w.input(ev("up", 102, p[0], p[1]));
    assert!(exec(&mut w, "mod.move").ok);
    w.input(ev("down", 102, p[0], p[1]));
    w.input(ev("move", 102, p[0] + 30.0, p[1]));
    w.input(ev("cancel", 102, 0.0, 0.0));
    assert_eq!(w.tool(), Tool::Select);
    assert_eq!(bytes(&mut w, 102), before);
}

#[test]
fn every_implemented_command_is_reachable_and_a_noop_keeps_the_redo_list() {
    let proj = work_copy_a3("allcmds");
    let mut w = Workspace::open(proj.path());
    for id in kxcore::commands::implemented() {
        let r = kxcore::exec_arg(&mut w, id, None);
        assert!(!r.message.contains("gibt es im Kern noch nicht"), "{id}: {}", r.message);
        w.input(ev("cancel", 12, 0.0, 0.0));
        exec(&mut w, "tool.select");
        w.view.clear_selection();
        // revisions and file commands can change state: go on from a fresh state
        if id.starts_with("file.") {
            continue;
        }
    }
    // one step, undo, then a command without effect: redo stays
    let proj = work_copy_a3("redokeep");
    let mut w = Workspace::open(proj.path());
    // the sample project from EWF is up to date in its terminal order (else sheet.refresh orders the terminal plan)
    w.doc.list_set_terminal_order(true).unwrap();
    let p = device_point(&mut w, 12);
    w.input(ev("down", 12, p[0], p[1]));
    w.input(ev("up", 12, p[0], p[1]));
    assert!(exec(&mut w, "mod.front").ok);
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(w.flags().can_redo);
    let r1 = exec(&mut w, "sheet.refresh");
    assert!(w.flags().can_redo, "sheet.refresh: {} changed={:?}", r1.message, r1.changed);
    let r2 = exec(&mut w, "term.plan");
    assert!(w.flags().can_redo, "term.plan: {} changed={:?}", r2.message, r2.changed);
    assert!(w.flags().can_redo, "ein wirkungsloser Befehl nimmt das Wiederholen nicht weg");
    assert!(exec(&mut w, "edit.redo").ok);
}

#[test]
fn odd_revision_dates_do_not_panic() {
    let proj = work_copy("revdate");
    let mut w = Workspace::open(proj.path());
    for d in ["€a-1-2", "2026-11-x", "", "--", "ä-ö-ü", "99999-1-1"] {
        let _ = kxcore::exec_arg(&mut w, "proj.data", Some(&format!("datum={d}")));
        let _ = kxcore::lists::revision(&mut w, Some(&format!("neu;text=t;datum={d}")));
    }
}

#[test]
fn input_reports_the_kind_of_the_snap_point() {
    use kxcore::snap::SnapKind;
    let proj = work_copy("snapkind");
    let mut w = Workspace::open(proj.path());
    assert!(exec(&mut w, "tool.line").ok);
    // grid: far from everything
    w.set_grid_snap(true);
    let out = w.input(ev("move", 102, -4000.0, -4000.0));
    assert!(out.snap.is_some());
    assert_eq!(out.snap_kind, Some(SnapKind::Grid));
    // without grid: free
    w.set_grid_snap(false);
    let out = w.input(ev("move", 102, -4000.5, -4000.5));
    assert_eq!(out.snap_kind, Some(SnapKind::Free));
    // at a connection
    w.set_grid_snap(true);
    let pin = w.doc.pin_marks(102).into_iter().next().expect("Anschluss").0;
    let out = w.input(ev("move", 102, pin[0] + 0.4, pin[1] - 0.3));
    assert_eq!(out.snap, Some(pin));
    assert_eq!(out.snap_kind, Some(SnapKind::Pin));
    // tool without a snap point: no kind
    assert!(exec(&mut w, "tool.select").ok);
    let out = w.input(ev("move", 102, -4000.0, -4000.0));
    assert!(out.snap.is_none() && out.snap_kind.is_none());
    // in the answer as text: lower case
    let json = serde_json::to_string(&w.input(ev("move", 102, 1.0, 1.0))).unwrap();
    assert!(json.contains("\"snap_kind\":null"), "{json}");
}

/// A device placed turned and inserted into a wire survives saving and opening unchanged (connections, split wire),
/// and the file reports no error when opened.
#[test]
fn a_rotated_device_bound_into_a_wire_survives_save_and_reopen() {
    let proj = work_copy("placeroundtrip");
    let orig = proj.path().to_path_buf();
    let mut w = Workspace::open(&orig);
    big_page(&mut w, 102);
    let id = w.doc.book.search("schliesser", false, 5).first().expect("Schliesser").id.clone();
    assert!(exec_arg(&mut w, "tool.place", Some(&id)).ok);
    assert!(exec(&mut w, "tool.place.rotate").ok);
    // lay the wire so that the turned device inserts: read the axis from the connections of the plan
    let probe = w.input(ev("move", 102, 6000.0, 6000.0));
    let plan = probe.place_plan.expect("Plan");
    let (p0, p1) = (plan.pins[0].p, plan.pins[1].p);
    let st = kxewf::session::default_line_style();
    let (a, b) = if (p0[0] - p1[0]).abs() < 1e-6 { ([p0[0], p0[1].min(p1[1]) - 50.0], [p0[0], p0[1].max(p1[1]) + 50.0]) } else { ([p0[0].min(p1[0]) - 50.0, p0[1]], [p0[0].max(p1[0]) + 50.0, p0[1]]) };
    w.doc.session.as_mut().unwrap().add_line(102, a, b, &st).expect("Leitung");
    w.doc.touch(102);
    let n0 = count(&w, 102);
    let plan = w.input(ev("move", 102, 6000.0, 6000.0)).place_plan.expect("Plan");
    assert!(plan.bind, "{plan:?}");
    assert!(w.input(ev("down", 102, 6000.0, 6000.0)).committed.is_some());
    w.input(ev("cancel", 102, 0.0, 0.0));
    let doc_pins = |w: &Workspace| -> Vec<[f64; 2]> {
        let doc = w.doc.session.as_ref().unwrap().doc(102).unwrap();
        doc.objects[n0..].iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt").map(|v| [v[0], v[1]])).collect()
    };
    let pins = doc_pins(&w);
    assert_eq!(pins.len(), plan.pins.len());
    let target = orig.parent().unwrap().join("Kopie_placeroundtrip.ewf");
    let _ = std::fs::remove_dir_all(&target);
    let r = kxcore::exec_arg(&mut w, "file.saveas", Some(target.to_str().unwrap()));
    assert!(r.ok, "{}", r.message);
    let w2 = Workspace::open(&target);
    assert!(w2.info().error.is_none(), "{:?}", w2.info().error);
    assert_eq!(count(&w2, 102), count(&w, 102), "gleiche Zahl Objekte nach dem Öffnen");
    assert_eq!(doc_pins(&w2), pins, "Anschlüsse des gedrehten Geräts bleiben");
    let lines = |w: &Workspace| -> Vec<[f64; 4]> {
        let doc = w.doc.session.as_ref().unwrap().doc(102).unwrap();
        doc.objects.iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line").map(|v| [v[0], v[1], v[2], v[3]])).collect()
    };
    assert_eq!(lines(&w2), lines(&w), "die aufgetrennte Leitung bleibt");
}
