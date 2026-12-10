//! The AI works with the company standard. The tools `check_standard` and `fix_standard`
//! know it, the check gate blocks on new standard findings, and `get_page` reads sparingly (overview, section).
//! The company folder applies to the whole process, so the standard part runs in one test.

use kxagents::agents::Store;
use kxcore::Workspace;
use serde_json::json;
use std::path::PathBuf;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kxcore-aistd-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn open_copy(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = kxtest::Projekt::mehrzweckhalle(&format!("aistd-{tag}"));
    let mut w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    (w, proj)
}

#[test]
fn the_ai_works_with_the_company_standard() {
    let _firma = kxcore::projdata::CompanyDirHere::enter(temp("firma"));
    let (mut w, _p) = open_copy("std");
    let sid = w.ai_session_for(1).unwrap();
    w.ai.sessions[0].ctx_page = 102;

    // without a standard: the tool says so, the gate checks only consistency and connections
    let e = w.ai_tool(sid, "check_standard", &json!({})).unwrap_err();
    assert!(e.contains("Kein Firmenstandard"), "{e}");

    // standard: only the line width (the sample schematic draws thinner than 2.5 pt)
    let mut edit = w.doc.std_get();
    let s = &mut edit.standard;
    (s.check_texts, s.check_grid, s.check_terminals, s.check_bands, s.check_symbols, s.check_tags) = (false, false, false, false, false, false);
    s.check_wires = true;
    s.wire_width = 2.5;
    w.doc.std_save(s.clone(), "Strichstärke 2,5").unwrap();

    // now the tool knows the standard (before, the core passed `standard: None`)
    let (v, line) = w.ai_tool(sid, "check_standard", &json!({})).unwrap();
    assert!(v["standard"].as_str().unwrap().contains("Version 1"), "{v}");
    assert!(!v["findings"].as_array().unwrap().is_empty(), "Blatt 102 hat dünnere Leitungen: {line}");

    // a new wire in the line width of the sheet is a new deviation: the gate blocks
    w.ai_tool(sid, "draw_wire", &json!({"points": [[300, 400], [300, 500], [340, 500]]})).unwrap();
    let new = w.gate_state().expect_err("das Tor muss den Standard prüfen");
    assert!(new.iter().any(|f| f.starts_with("Standard")), "{new:?}");
    let e = w.accept_proposal().unwrap_err();
    assert!(e.contains("gesperrt"), "{e}");

    // fix_standard corrects in the proposal, afterwards the gate is open and names the standard
    w.ai_tool(sid, "fix_standard", &json!({})).unwrap();
    assert!(w.gate_state().is_ok(), "{:?}", w.gate_state());
    let msg = w.accept_proposal().unwrap();
    assert!(msg.contains("übernommen"), "{msg}");
}

#[test]
fn get_page_reads_an_overview_and_an_area() {
    let (mut w, _p) = open_copy("page");
    let sid = w.ai_session_for(1).unwrap();
    let (full, _) = w.ai_tool(sid, "get_page", &json!({"page": 102})).unwrap();
    let (over, line) = w.ai_tool(sid, "get_page", &json!({"page": 102, "overview": true})).unwrap();
    assert!(line.contains("Übersicht"), "{line}");
    assert_eq!(over["devices"].as_array().unwrap().len(), full["devices"].as_array().unwrap().len(), "die Übersicht zeigt alle Geräte");
    assert!(over.get("wires").is_none() && over["wires_total"] == full["wires_total"]);
    assert!(over.to_string().len() * 2 < full.to_string().len(), "Übersicht {} gegen ganz {} Zeichen", over.to_string().len(), full.to_string().len());

    // section around the first device: it is included, far away ones are not
    let devs = full["devices"].as_array().unwrap();
    let b: Vec<f64> = devs[0]["bbox"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    let (part, line) = w.ai_tool(sid, "get_page", &json!({"page": 102, "area": [b[0], b[1], b[2], b[3]]})).unwrap();
    assert!(line.contains("Ausschnitt"), "{line}");
    let got = part["devices"].as_array().unwrap();
    assert!(got.iter().any(|d| d["handle"] == devs[0]["handle"]));
    assert!(got.len() < devs.len(), "{} von {}", got.len(), devs.len());
    assert!(part["wires"].as_array().unwrap().len() <= full["wires"].as_array().unwrap().len());

    let e = w.ai_tool(sid, "get_page", &json!({"page": 102, "area": [1, 2, 3]})).unwrap_err();
    assert_eq!(e, "Falsche Anzahl (3), erwartet 4 Werte");
}
