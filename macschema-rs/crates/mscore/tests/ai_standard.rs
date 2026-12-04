//! Z0 (docs/ki-agenten-konzept.md): Die KI arbeitet mit dem Firmenstandard. Die Werkzeuge `check_standard` und `fix_standard`
//! kennen ihn, das Prüf-Tor sperrt bei neuen Standard-Befunden, und `get_page` liest sparsam (Übersicht, Ausschnitt).
//! Der Firmenordner gilt für den ganzen Prozess, darum läuft der Standard-Teil in einem Test.

use mscore::ai::agents::Store;
use mscore::Workspace;
use serde_json::json;
use std::path::{Path, PathBuf};

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mscore-aistd-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn open_copy(tag: &str) -> Workspace {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    assert!(src.is_dir(), "Beispielprojekt fehlt: {}", src.display());
    let dst = temp(tag).join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    let mut w = Workspace::open(&dst);
    assert!(w.is_open(), "{:?}", w.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w
}

#[test]
fn the_ai_works_with_the_company_standard() {
    mscore::projdata::set_company_dir(Some(temp("firma")));
    let mut w = open_copy("std");
    let sid = w.ai_session_for(1).unwrap();
    w.ai.sessions[0].ctx_page = 12;

    // ohne Standard: das Werkzeug sagt es, das Tor prüft nur Konsistenz und Verbindungen
    let e = w.ai_tool(sid, "check_standard", &json!({})).unwrap_err();
    assert!(e.contains("Kein Firmenstandard"), "{e}");

    // Standard: nur die Strichstärke (das Beispielschema zeichnet dünner als 2,5 pt)
    let mut edit = w.std_get();
    let s = &mut edit.standard;
    (s.check_texts, s.check_grid, s.check_terminals, s.check_bands, s.check_symbols, s.check_tags) = (false, false, false, false, false, false);
    s.check_wires = true;
    s.wire_width = 2.5;
    w.std_save(s.clone(), "Strichstärke 2,5").unwrap();

    // jetzt kennt das Werkzeug den Standard (vorher übergab der Kern `standard: None`)
    let (v, line) = w.ai_tool(sid, "check_standard", &json!({})).unwrap();
    assert!(v["standard"].as_str().unwrap().contains("Version 1"), "{v}");
    assert!(!v["findings"].as_array().unwrap().is_empty(), "Blatt 12 hat dünnere Leitungen: {line}");

    // eine neue Leitung in der Strichstärke des Blatts ist eine neue Abweichung: das Tor sperrt
    w.ai_tool(sid, "draw_wire", &json!({"points": [[300, 400], [300, 500], [340, 500]]})).unwrap();
    let new = w.gate_state().expect_err("das Tor muss den Standard prüfen");
    assert!(new.iter().any(|f| f.starts_with("Standard")), "{new:?}");
    let e = w.accept_proposal().unwrap_err();
    assert!(e.contains("gesperrt"), "{e}");

    // fix_standard korrigiert im Vorschlag, danach ist das Tor offen und nennt den Standard
    w.ai_tool(sid, "fix_standard", &json!({})).unwrap();
    assert!(w.gate_state().is_ok(), "{:?}", w.gate_state());
    let msg = w.accept_proposal().unwrap();
    assert!(msg.contains("übernommen"), "{msg}");
    mscore::projdata::set_company_dir(None);
}

#[test]
fn get_page_reads_an_overview_and_an_area() {
    let mut w = open_copy("page");
    let sid = w.ai_session_for(1).unwrap();
    let (full, _) = w.ai_tool(sid, "get_page", &json!({"page": 12})).unwrap();
    let (over, line) = w.ai_tool(sid, "get_page", &json!({"page": 12, "overview": true})).unwrap();
    assert!(line.contains("Übersicht"), "{line}");
    assert_eq!(over["devices"].as_array().unwrap().len(), full["devices"].as_array().unwrap().len(), "die Übersicht zeigt alle Geräte");
    assert!(over.get("wires").is_none() && over["wires_total"] == full["wires_total"]);
    assert!(over.to_string().len() * 2 < full.to_string().len(), "Übersicht {} gegen ganz {} Zeichen", over.to_string().len(), full.to_string().len());

    // Ausschnitt um das erste Gerät: es ist dabei, weit entfernte nicht
    let devs = full["devices"].as_array().unwrap();
    let b: Vec<f64> = devs[0]["bbox"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    let (part, line) = w.ai_tool(sid, "get_page", &json!({"page": 12, "area": [b[0], b[1], b[2], b[3]]})).unwrap();
    assert!(line.contains("Ausschnitt"), "{line}");
    let got = part["devices"].as_array().unwrap();
    assert!(got.iter().any(|d| d["handle"] == devs[0]["handle"]));
    assert!(got.len() < devs.len(), "{} von {}", got.len(), devs.len());
    assert!(part["wires"].as_array().unwrap().len() <= full["wires"].as_array().unwrap().len());

    let e = w.ai_tool(sid, "get_page", &json!({"page": 12, "area": [1, 2, 3]})).unwrap_err();
    assert!(e.contains("vier Zahlen"), "{e}");
}
