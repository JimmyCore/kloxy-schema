//! Tests der Prüfungen (Kennbuchstaben, Kanaltexte, Rohrnetz) und der Revisionsansicht (Marken, Vergleich, PDF, SVG).
//! Arbeitet nur mit einer Kopie des Beispielprojekts.

use kxcore::{exec, exec_arg, Workspace};
use std::path::PathBuf;

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("checks-{tag}"))
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("checks-{tag}"))
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn open_a3(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy_a3(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.doc.page_nums();
    nums.into_iter().map(|n| w.doc.page_bytes(n).0).collect()
}

fn tmp_file(tag: &str, name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kxcore-checks-out-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

// ------------------------------------------------------------------ Kennbuchstaben

#[test]
fn designations_check_lists_deviations_and_apply_is_one_undo_step() {
    let (mut w, _p) = open_a3("desig");
    // DIN 40719 ist das Profil von EWF: nichts weicht ab
    let din = w.doc.designation_check(Some("din40719"));
    assert!(din.is_project);
    assert_eq!(din.profiles.len(), 3);
    assert!(din.issues.is_empty(), "{:?}", din.issues);
    // IEC 81346: Schütze heissen QA/KF, Leuchtmelder PF …
    let iec = w.doc.designation_check(Some("81346-2009"));
    assert!(!iec.issues.is_empty(), "das Beispielprojekt hat Geräte, deren Buchstaben abweichen");
    assert!(iec.issues.iter().all(|i| !i.expected.is_empty() && i.tag != i.expected && i.page > 0), "{:?}", iec.issues);
    let before = all_bytes(&mut w);
    let r = exec_arg(&mut w, "check.designations", Some("profil=81346-2009"));
    assert!(r.ok && r.message.contains("weichen"), "{}", r.message);
    assert!(!w.info().dirty, "Prüfen ändert nichts");
    // umstellen: ein Rückgängig-Schritt, danach stimmt alles
    let n = iec.issues.len();
    let r = exec_arg(&mut w, "proj.designations.apply", Some("81346-2009"));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains(&format!("{n} Kennzeichen")), "{}", r.message);
    assert!(!r.changed.is_empty());
    assert!(w.doc.designation_check(Some("81346-2009")).issues.is_empty(), "nach dem Umstellen entspricht alles dem Profil");
    assert_eq!(w.doc.project_settings().tag_profile, "81346-2009", "das Profil ist im Projekt gemerkt");
    assert!(w.info().dirty && w.info().can_undo);
    assert_ne!(all_bytes(&mut w), before);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(all_bytes(&mut w), before, "ein einziger Rückgängig-Schritt macht alles rückgängig");
    assert!(!w.info().can_undo, "es war genau ein Schritt");
}

#[test]
fn designations_apply_rejects_unknown_profile_and_open_proposal() {
    let (mut w, _p) = open_a3("desigbad");
    let r = exec_arg(&mut w, "proj.designations.apply", Some("quatsch"));
    assert!(!r.ok && r.message.contains("gibt es nicht"), "{}", r.message);
    assert!(!w.info().can_undo);
    let r = exec_arg(&mut w, "proj.designations.apply", None);
    assert!(!r.ok);
    let r = exec_arg(&mut w, "check.designations", Some("profil=quatsch"));
    assert!(!r.ok);
    // ein offener KI-Vorschlag sperrt das Umstellen
    let id = w.ai_session_for(1).expect("Zeichner-Sitzung");
    let sym = w.doc.book.search("schütz -11", false, 3).first().unwrap().id.clone();
    w.ai.sessions[0].ctx_page = 12;
    w.ai_tool(id, "place_symbol", &serde_json::json!({"symbol_id": sym, "x": 300, "y": 400})).unwrap();
    assert!(w.proposal_open());
    let r = exec_arg(&mut w, "proj.designations.apply", Some("81346-2009"));
    assert!(!r.ok && r.message.contains("Vorschlag"), "{}", r.message);
}

#[test]
fn designations_apply_with_nothing_to_change_makes_no_undo_step() {
    let (mut w, _p) = open_a3("desigsame");
    let r = exec_arg(&mut w, "proj.designations.apply", Some("din40719"));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("schon"), "{}", r.message);
    assert!(!w.info().can_undo && !w.info().dirty);
}

// ------------------------------------------------------------------ Kanaltexte und Rohrnetz

#[test]
fn channel_texts_check_runs_and_fixes_in_one_step_only_when_the_schema_is_unchanged() {
    let (mut w, _p) = open("chan");
    let f = w.doc.chan_check().expect("Prüfung");
    println!("Kanaltexte: {} Befunde, Hinweis „{}“", f.items.len(), f.note);
    assert_eq!(f.gen, w.doc.gen);
    for (i, x) in f.items.iter().enumerate() {
        assert_eq!(x.idx, i);
        assert!(x.page > 0 && !x.rule.is_empty() && !x.text.is_empty());
    }
    // ein veralteter Stand wird abgelehnt, nichts ändert sich
    let r = w.chan_fix(f.gen + 99, None);
    assert!(!r.ok && r.message.contains("erneut prüfen"), "{}", r.message);
    assert!(!w.info().can_undo);
    // alle korrigieren: ein Schritt oder keiner
    let fixable = f.items.iter().filter(|x| x.fix.is_some()).count();
    let before = all_bytes(&mut w);
    let r = w.chan_fix(f.gen, None);
    assert!(r.ok, "{}", r.message);
    if fixable == 0 {
        assert!(!w.info().can_undo, "nichts zu korrigieren heisst kein Schritt");
    } else {
        assert!(w.info().can_undo);
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(all_bytes(&mut w), before);
        assert!(!w.info().can_undo);
    }
    let r = exec(&mut w, "check.texts");
    assert!(r.ok, "{}", r.message);
}

#[test]
fn pipe_check_reads_the_principle_sheets() {
    let (mut w, _p) = open("pipes");
    let f = w.doc.pipe_check().expect("Rohrnetz");
    println!("Rohrnetz: {} Befunde", f.items.len());
    assert!(f.note.is_empty(), "Blatt 24 ist ein Prinzipblatt: {}", f.note);
    assert!(f.items.iter().all(|x| x.rule == "Rohrnetz" && x.page > 0), "{:?}", f.items);
    let r = exec(&mut w, "check.pipes");
    assert!(r.ok && r.message.starts_with("Rohrnetz"), "{}", r.message);
    assert!(!w.info().dirty);
}

#[test]
fn attribute_check_in_an_ewf_project_answers_with_the_hint_and_changes_nothing() {
    // only the EWF project opened directly has no typed attributes
    let proj = work_copy("attributes");
    let mut w = super::ewf_store(proj.path());
    let r = exec(&mut w, "check.attributes");
    assert!(!r.ok && r.message.starts_with("Nur in kloxy-Schemas") && r.message.contains("In kloxy umwandeln"), "{}", r.message);
    assert!(!w.info().dirty);
}

/// Device check on the sample project: the further terminals of strip 101X1 lack the reference to the first one, so
/// they belong to no device; each finding points at its symbol.
#[test]
fn device_check_finds_part_symbols_without_a_device() {
    let (mut w, _p) = open("devices");
    let f = w.doc.device_check().expect("Geräte");
    assert!(f.note.is_empty(), "{}", f.note);
    assert_eq!(f.items.len(), 4, "{:?}", f.items);
    assert!(f.items.iter().all(|x| x.rule == "Teilsymbol lose" && x.page == 101 && x.objs.len() == 1), "{:?}", f.items);
    let r = exec(&mut w, "check.devices");
    assert!(r.ok && r.message.starts_with("Geräte: 4 Befunde"), "{}", r.message);
    assert!(!w.info().dirty);
}

// ------------------------------------------------------------------ Revisionen auf dem Blatt

/// Revisionsverwaltung starten, eine Änderung machen, neue Revision öffnen.
fn with_open_revision(w: &mut Workspace) -> i64 {
    w.rev_start().expect("Verwaltung starten");
    w.doc.rev_new("Test", None, None).expect("neue Revision");
    // eine Änderung auf Blatt 12: ein Text wird eingefügt
    let page = 12;
    w.set_view_page(page);
    w.view.clear_selection();
    w.view.set_sel_page(page);
    let r = w.doc.rev_add_manual(page, "Handeintrag", Some([100.0, 100.0, 200.0, 160.0])).expect("Handeintrag");
    assert!(r.message.contains("eingetragen"));
    page
}

#[test]
fn revision_marks_show_the_open_revision_with_manual_entries() {
    let (mut w, _p) = open_a3("marks");
    // ohne Verwaltung: keine Marken, mit Grund
    let m = w.doc.rev_marks(None);
    assert!(m.marks.is_empty() && !m.message.is_empty(), "{m:?}");
    let page = with_open_revision(&mut w);
    let m = w.doc.rev_marks(None);
    assert!(m.open && m.id == "r002" && m.index == "A", "{m:?}");
    assert!(m.marks.iter().any(|x| x.manual && x.page == page && x.new_box == Some([100.0, 100.0, 200.0, 160.0])), "{:?}", m.marks);
    // gleicher Stand: aus dem Zwischenspeicher
    assert_eq!(w.doc.rev_marks(None), m);
    // der Schnappschuss des Ausgangsstands ist als Revision r001 wählbar, seine Einträge sind leer
    let m1 = w.doc.rev_marks(Some("r001"));
    assert_eq!(m1.id, "r001");
    assert!(m1.marks.is_empty());
    assert!(!w.info().dirty, "Marken ändern nichts");
}

#[test]
fn revision_marks_follow_edits_and_survive_compare() {
    let (mut w, _p) = open_a3("marksedit");
    let page = with_open_revision(&mut w);
    let m0 = w.doc.rev_marks(None);
    assert!(m0.marks.iter().all(|m| m.manual), "noch nichts geändert: nur der Handeintrag: {:?}", m0.marks);
    // ein Text mehr auf Blatt 12: die Marken zeigen ihn als neu, mit Rahmen
    super::apply_edit(&mut w, page, |sheet| kxmodel::edit::Edit::AddText { sheet, at: [400.0, 300.0], text: "Neu hier".into(), size: 12.0 });
    let m1 = w.doc.rev_marks(None);
    let new = m1.marks.iter().find(|m| m.kind == "neu" && m.page == page).expect("Marke für den neuen Text");
    assert!(new.new_box.is_some() && new.old_box.is_none(), "{new:?}");
    assert!(m1.marks.iter().any(|m| m.manual), "der Handeintrag bleibt");
    // der Vergleich teilt den entpackten alten Stand mit den Marken (kein Entpacken je Änderung)
    let c = w.doc.rev_compare("r001", page).unwrap();
    assert!(c.changes.iter().any(|x| x.kind == "neu"));
    w.doc.touch(page);
    let m2 = w.doc.rev_marks(None);
    assert_eq!(m2.marks, m1.marks);
    // die Datei der Revisionen bleibt unberührt: Marken ansehen schreibt nichts
    let st = w.doc.rev_entries("r002");
    assert_eq!(st.len(), 1, "nur der Handeintrag ist gespeichert: {st:?}");
}

#[test]
fn revision_compare_renders_the_old_page_and_lists_the_changes() {
    let (mut w, _p) = open_a3("cmp");
    let page = with_open_revision(&mut w);
    let before_old = w.doc.rev_old_page_bytes("r001", page).expect("alter Stand");
    assert!(before_old.starts_with(b"MSP1"));
    let cur = w.doc.page_bytes(page).0;
    // noch keine Änderung am Blatt: alter und heutiger Stand sind gleich gezeichnet
    assert_eq!(before_old, cur, "gleiche Zeichenliste");
    let c = w.doc.rev_compare("r001", page).expect("Vergleich");
    assert!(c.existed && c.index == "-", "{c:?}");
    assert!(c.changes.is_empty(), "{:?}", c.changes);
    // ein Text mehr auf dem Blatt: der Vergleich sieht ihn
    w.set_view_page(page);
    super::apply_edit(&mut w, page, |sheet| kxmodel::edit::Edit::AddText { sheet, at: [400.0, 300.0], text: "Neu hier".into(), size: 12.0 });
    let c = w.doc.rev_compare("r001", page).expect("Vergleich");
    assert!(c.changes.iter().any(|x| x.kind == "neu"), "{:?}", c.changes);
    // ein Blatt, das es damals nicht gab
    assert!(w.doc.rev_old_page_bytes("r001", 9999).is_err());
    // eine nicht freigegebene Revision hat keinen Stand
    assert!(w.doc.rev_old_page_bytes("r002", page).is_err());
    // ein falscher Name
    assert!(w.doc.rev_compare("x", page).is_err());
}

#[test]
fn revision_open_ask_only_when_the_last_revision_is_released() {
    let (mut w, _p) = open("ask");
    assert!(!w.doc.rev_open_ask().ask, "ohne Verwaltung keine Rückfrage");
    w.rev_start().unwrap();
    let a = w.doc.rev_open_ask();
    assert!(a.ask, "der Ausgangsstand ist freigegeben");
    assert_eq!((a.last_index.as_str(), a.next_index.as_str(), a.differs), ("-", "A", 0));
    w.doc.rev_new("Test", None, None).unwrap();
    assert!(!w.doc.rev_open_ask().ask, "eine offene Revision: nichts zu fragen");
}

#[test]
fn revision_pdf_and_svg_export_write_files() {
    let (mut w, _p) = open_a3("pdf");
    let page = with_open_revision(&mut w);
    // Revisions-PDF der offenen Revision: Änderungsliste und Blatt 12 mit Wolke
    let f = tmp_file("pdf", "rev.pdf");
    let (n, index) = w.doc.rev_pdf(&f, None).expect("Revisions-PDF");
    assert_eq!(index, "A");
    assert_eq!(n, 2, "Änderungsliste und ein Blatt");
    let bytes = std::fs::read(&f).unwrap();
    assert!(bytes.starts_with(b"%PDF"));
    // ohne Änderungen gibt es nichts auszugeben
    let f2 = tmp_file("pdf", "rev1.pdf");
    assert!(w.doc.rev_pdf(&f2, Some("r001")).is_err());
    assert!(!f2.exists());
    // SVG eines Blatts
    let svg = tmp_file("pdf", "blatt.svg");
    w.doc.export_svg(&svg, page).expect("SVG");
    let text = std::fs::read_to_string(&svg).unwrap();
    assert!(text.starts_with("<svg") || text.contains("<svg"), "{}", &text[..text.len().min(80)]);
    assert!(text.len() > 1000);
    // als Befehle mit Pfad
    let f3 = tmp_file("pdf", "rev3.pdf");
    let r = exec_arg(&mut w, "out.revpdf", Some(&format!("datei={}", f3.display())));
    assert!(r.ok && f3.exists(), "{}", r.message);
    let s3 = tmp_file("pdf", "blatt3.svg");
    let r = exec_arg(&mut w, "out.svg", Some(&format!("datei={};blatt=10", s3.display())));
    assert!(r.ok && s3.exists(), "{}", r.message);
    let r = exec_arg(&mut w, "out.svg", Some("blatt=10"));
    assert!(!r.ok, "ohne Datei geht es nicht");
    assert!(!exec_arg(&mut w, "out.svg", Some(&format!("datei={};blatt=x", s3.display()))).ok);
}
