//! Tests des Firmenstandards (Prüfen, Korrigieren, Regeln bearbeiten). Der Firmenordner ist ein Temp-Ordner; er gilt
//! für den ganzen Prozess, darum läuft alles in einem Test nacheinander.

use kxcore::{exec, exec_arg, Workspace};

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("standard-{tag}"))
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.doc.page_nums().into_iter().collect();
    nums.into_iter().map(|n| w.doc.page_bytes(n).0).collect()
}

#[test]
fn company_standard_check_fix_and_edit() {
    let company = std::env::temp_dir().join(format!("kxcore-std-firma-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&company);
    std::fs::create_dir_all(&company).unwrap();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&company);
    let proj = work_copy("std");
    let mut w = Workspace::open_ewf(proj.path()); // needs the EWF session: the designation fix converts the tags of the sheet files
    assert!(w.doc.is_open(), "{:?}", w.doc.error);

    // ohne Standard: nichts zu prüfen
    let info = w.doc.std_info();
    assert!(!info.exists && info.version == 0);
    let run = w.doc.std_run().unwrap();
    assert!(!run.info.exists && run.findings.is_empty());
    let r = exec(&mut w, "check.standard");
    assert!(!r.ok && r.message.contains("Firmenstandard"), "{}", r.message);
    assert!(w.std_fix(w.doc.gen, None).message.contains("Kein Firmenstandard"));

    // Regeln bearbeiten: nur die Strichstärke prüfen (2,5 pt: das Beispielschema zeichnet dünner)
    let mut edit = w.doc.std_get();
    assert!(!edit.exists && edit.text_kinds.len() == 7 && edit.profiles.len() == 3);
    let s = &mut edit.standard;
    s.check_texts = false;
    s.check_grid = false;
    s.check_terminals = false;
    s.check_bands = false;
    s.check_symbols = false;
    s.check_tags = false;
    s.check_wires = true;
    s.wire_width = 2.5;
    // falsche Werte werden abgelehnt, nichts wird gespeichert
    let mut bad = s.clone();
    bad.wire_width = 0.5;
    assert!(w.doc.std_save(bad, "x").unwrap_err().contains("mindestens 1 pt"));
    let mut bad = s.clone();
    bad.bands.device = bad.bands.cable;
    assert!(w.doc.std_save(bad, "x").unwrap_err().contains("unter dem Kabel"));
    assert!(!w.doc.std_get().exists);
    let saved = w.doc.std_save(s.clone(), "Strichstärke 2,5").unwrap();
    assert!(saved.exists && saved.standard.version == 1 && saved.standard.log.len() == 1, "{:?}", saved.standard.log);
    // wer mit einer alten Version speichert, wird abgelehnt
    let mut stale = saved.standard.clone();
    stale.version = 0;
    assert!(w.doc.std_save(stale, "alt").unwrap_err().contains("inzwischen geändert"));

    // prüfen: Leitungen zu dünn, mit Korrektur
    let run = w.doc.std_run().unwrap();
    assert!(run.info.exists && run.info.version == 1 && run.info.rules == vec!["Leitungen".to_string()], "{:?}", run.info);
    assert!(!run.findings.is_empty(), "das Beispielschema hat dünnere Leitungen");
    assert!(run.findings.iter().all(|f| f.rule == "Leitungen" && f.fix.as_deref() == Some("Korrigieren") && f.page > 0), "{:?}", run.findings[0]);
    assert!(run.fixable == run.findings.len());
    assert_eq!(w.doc.std_info().checked_with, 1, "die geprüfte Version steht im Projekt");
    assert!(!w.info().dirty && !w.info().can_undo, "Prüfen ändert nichts");
    let r = exec(&mut w, "check.standard");
    assert!(r.ok && r.message.contains("korrigierbar"), "{}", r.message);
    let before = all_bytes(&mut w);

    // ein veralteter Stand wird abgelehnt
    let r = w.std_fix(run.gen + 1, None);
    assert!(!r.ok && r.message.contains("erneut prüfen"), "{}", r.message);
    assert_eq!(all_bytes(&mut w), before);

    // einen Befund korrigieren: ein Rückgängig-Schritt
    let first = run.findings[0].clone();
    let r = w.std_fix(run.gen, Some(first.idx));
    assert!(r.ok && r.message.contains("Befund korrigiert"), "{}", r.message);
    assert!(w.info().can_undo && w.info().dirty);
    let after_one = w.doc.std_run().unwrap();
    assert!(after_one.findings.len() < run.findings.len(), "{} → {}", run.findings.len(), after_one.findings.len());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(all_bytes(&mut w), before, "Rückgängig macht den einen Befund rückgängig");
    assert!(!w.info().can_undo);

    // alle auf einmal: ein Schritt, danach entspricht das Schema dem Standard
    let run = w.doc.std_run().unwrap();
    let r = w.std_fix(run.gen, None);
    assert!(r.ok && r.message.contains("Standard angewendet"), "{}", r.message);
    let again = w.doc.std_run().unwrap();
    assert!(again.findings.is_empty(), "{:?}", again.findings.iter().map(|f| &f.text).take(3).collect::<Vec<_>>());
    // nichts mehr zu korrigieren heisst kein weiterer Schritt
    let r = w.std_fix(again.gen, None);
    assert!(r.ok && r.message.contains("nichts zu korrigieren"), "{}", r.message);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(all_bytes(&mut w), before, "ein einziger Schritt für alle Korrekturen");
    assert!(!w.info().can_undo);

    // Kennbuchstaben: Befund mit Umstellen, „alle korrigieren“ lässt ihn aus, einzeln stellt er um
    let mut edit = w.doc.std_get();
    edit.standard.check_wires = false;
    edit.standard.check_tags = true;
    edit.standard.tag_profile = "81346-2009".into();
    w.doc.std_save(edit.standard, "Kennbuchstaben").unwrap();
    let run = w.doc.std_run().unwrap();
    let tag = run.findings.iter().find(|f| f.rule == "Kennzeichnung").expect("Befund Kennzeichnung");
    assert_eq!(tag.fix.as_deref(), Some("Umstellen …"));
    assert_eq!(run.fixable, 0, "Kennbuchstaben zählen nicht zu „alle korrigieren“");
    let r = w.std_fix(run.gen, None);
    assert!(r.ok && r.message.contains("nichts zu korrigieren"), "{}", r.message);
    assert!(!w.info().can_undo);
    let r = w.std_fix(run.gen, Some(tag.idx));
    assert!(r.ok, "{}", r.message);
    assert!(w.doc.designation_check(Some("81346-2009")).issues.is_empty());
    assert!(w.doc.std_run().unwrap().findings.is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(!w.doc.designation_check(Some("81346-2009")).issues.is_empty());

    // Werte aus dem Schema übernehmen (nur ein Vorschlag, gespeichert wird nichts)
    let before_ver = w.doc.std_get().standard.version;
    let learned = w.doc.std_learn(w.doc.std_get().standard).unwrap();
    assert!(learned.wire_width >= 1.0);
    assert_eq!(w.doc.std_get().standard.version, before_ver);

    // bei offenem KI-Vorschlag wird nicht korrigiert
    let mut edit = w.doc.std_get();
    edit.standard.check_tags = false;
    edit.standard.check_wires = true;
    w.doc.std_save(edit.standard, "wieder Leitungen").unwrap();
    let id = w.ai_session_for(1).expect("Zeichner-Sitzung");
    let sym = w.doc.book.search("schütz -11", false, 3).first().unwrap().id.clone();
    w.ai.sessions[0].ctx_page = 102;
    w.ai_tool(id, "place_symbol", &serde_json::json!({"symbol_id": sym, "x": 300, "y": 400})).unwrap();
    assert!(w.proposal_open());
    let r = exec_arg(&mut w, "check.standard", Some("korrigieren"));
    assert!(!r.ok && r.message.contains("Vorschlag"), "{}", r.message);
}

#[test]
fn the_values_taken_from_a_kloxy_schematic_are_those_of_the_ewf_project() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let mut learned = Vec::new();
    for on in [false, true] {
        crate::projekt::twin::switch(on);
        let p = kxtest::Projekt::mehrzweckhalle(&format!("standard-lernen-{on}"));
        let mut w = Workspace::open(p.path());
        assert!(w.doc.is_open() && w.doc.kloxy.is_some() == on, "{:?}", w.doc.error);
        let base = w.doc.std_get().standard;
        learned.push(format!("{:?}", w.doc.std_learn(base).unwrap()));
    }
    assert_eq!(learned[0], learned[1], "the same rules from both stores");
}
