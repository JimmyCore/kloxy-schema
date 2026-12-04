//! Tests des Firmenstandards (Prüfen, Korrigieren, Regeln bearbeiten). Der Firmenordner ist ein Temp-Ordner; er gilt
//! für den ganzen Prozess, darum läuft alles in einem Test nacheinander.

use mscore::{exec, exec_arg, Workspace};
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

/// Arbeitskopie von Schema_A3.ewf in einem frischen Ordner.
fn work_copy(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    assert!(src.is_dir(), "Beispielprojekt fehlt: {}", src.display());
    let dir = std::env::temp_dir().join(format!("mscore-std-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    dst
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
    nums.into_iter().map(|n| w.page_bytes(n).0).collect()
}

#[test]
fn company_standard_check_fix_and_edit() {
    let company = std::env::temp_dir().join(format!("mscore-std-firma-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&company);
    std::fs::create_dir_all(&company).unwrap();
    mscore::projdata::set_company_dir(Some(company.clone()));
    let mut w = Workspace::open(&work_copy("std"));
    assert!(w.is_open(), "{:?}", w.error);

    // ohne Standard: nichts zu prüfen
    let info = w.std_info();
    assert!(!info.exists && info.version == 0);
    let run = w.std_run().unwrap();
    assert!(!run.info.exists && run.findings.is_empty());
    let r = exec(&mut w, "check.standard");
    assert!(!r.ok && r.message.contains("Firmenstandard"), "{}", r.message);
    assert!(w.std_fix(w.gen, None).message.contains("Kein Firmenstandard"));

    // Regeln bearbeiten: nur die Strichstärke prüfen (2,5 pt: das Beispielschema zeichnet dünner)
    let mut edit = w.std_get();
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
    assert!(w.std_save(bad, "x").unwrap_err().contains("mindestens 1 pt"));
    let mut bad = s.clone();
    bad.bands.device = bad.bands.cable;
    assert!(w.std_save(bad, "x").unwrap_err().contains("unter dem Kabel"));
    assert!(!w.std_get().exists);
    let saved = w.std_save(s.clone(), "Strichstärke 2,5").unwrap();
    assert!(saved.exists && saved.standard.version == 1 && saved.standard.log.len() == 1, "{:?}", saved.standard.log);
    // wer mit einer alten Version speichert, wird abgelehnt
    let mut stale = saved.standard.clone();
    stale.version = 0;
    assert!(w.std_save(stale, "alt").unwrap_err().contains("inzwischen geändert"));

    // prüfen: Leitungen zu dünn, mit Korrektur
    let run = w.std_run().unwrap();
    assert!(run.info.exists && run.info.version == 1 && run.info.rules == vec!["Leitungen".to_string()], "{:?}", run.info);
    assert!(!run.findings.is_empty(), "das Beispielschema hat dünnere Leitungen");
    assert!(run.findings.iter().all(|f| f.rule == "Leitungen" && f.fix.as_deref() == Some("Korrigieren") && f.page > 0), "{:?}", run.findings[0]);
    assert!(run.fixable == run.findings.len());
    assert_eq!(w.std_info().checked_with, 1, "die geprüfte Version steht im Projekt");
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
    let after_one = w.std_run().unwrap();
    assert!(after_one.findings.len() < run.findings.len(), "{} → {}", run.findings.len(), after_one.findings.len());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(all_bytes(&mut w), before, "Rückgängig macht den einen Befund rückgängig");
    assert!(!w.info().can_undo);

    // alle auf einmal: ein Schritt, danach entspricht das Schema dem Standard
    let run = w.std_run().unwrap();
    let r = w.std_fix(run.gen, None);
    assert!(r.ok && r.message.contains("Standard angewendet"), "{}", r.message);
    let again = w.std_run().unwrap();
    assert!(again.findings.is_empty(), "{:?}", again.findings.iter().map(|f| &f.text).take(3).collect::<Vec<_>>());
    // nichts mehr zu korrigieren heisst kein weiterer Schritt
    let r = w.std_fix(again.gen, None);
    assert!(r.ok && r.message.contains("nichts zu korrigieren"), "{}", r.message);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(all_bytes(&mut w), before, "ein einziger Schritt für alle Korrekturen");
    assert!(!w.info().can_undo);

    // Kennbuchstaben: Befund mit Umstellen, „alle korrigieren“ lässt ihn aus, einzeln stellt er um
    let mut edit = w.std_get();
    edit.standard.check_wires = false;
    edit.standard.check_tags = true;
    edit.standard.tag_profile = "81346-2009".into();
    w.std_save(edit.standard, "Kennbuchstaben").unwrap();
    let run = w.std_run().unwrap();
    let tag = run.findings.iter().find(|f| f.rule == "Kennzeichnung").expect("Befund Kennzeichnung");
    assert_eq!(tag.fix.as_deref(), Some("Umstellen …"));
    assert_eq!(run.fixable, 0, "Kennbuchstaben zählen nicht zu „alle korrigieren“");
    let r = w.std_fix(run.gen, None);
    assert!(r.ok && r.message.contains("nichts zu korrigieren"), "{}", r.message);
    assert!(!w.info().can_undo);
    let r = w.std_fix(run.gen, Some(tag.idx));
    assert!(r.ok, "{}", r.message);
    assert!(w.designation_check(Some("81346-2009")).issues.is_empty());
    assert!(w.std_run().unwrap().findings.is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(!w.designation_check(Some("81346-2009")).issues.is_empty());

    // Werte aus dem Schema übernehmen (nur ein Vorschlag, gespeichert wird nichts)
    let before_ver = w.std_get().standard.version;
    let learned = w.std_learn(w.std_get().standard).unwrap();
    assert!(learned.wire_width >= 1.0);
    assert_eq!(w.std_get().standard.version, before_ver);

    // bei offenem KI-Vorschlag wird nicht korrigiert
    let mut edit = w.std_get();
    edit.standard.check_tags = false;
    edit.standard.check_wires = true;
    w.std_save(edit.standard, "wieder Leitungen").unwrap();
    let id = w.ai_session_for(1).expect("Zeichner-Sitzung");
    let sym = w.book.search("schütz -11", false, 3).first().unwrap().id.clone();
    w.ai.sessions[0].ctx_page = 12;
    w.ai_tool(id, "place_symbol", &serde_json::json!({"symbol_id": sym, "x": 300, "y": 400})).unwrap();
    assert!(w.proposal_open());
    let r = exec_arg(&mut w, "check.standard", Some("korrigieren"));
    assert!(!r.ok && r.message.contains("Vorschlag"), "{}", r.message);

    mscore::projdata::set_company_dir(None);
}
