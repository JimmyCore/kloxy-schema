//! Tests der Projekt-Gruppe (Modul `projdata`): Projektdaten, Firmenprofil, Übersetzen, Raster, Einstellungen.
//! Arbeitet nur mit einer Kopie des Beispielprojekts; der Firmenordner liegt immer in einem Temp-Ordner.

use kxcore::exec;
use kxcore::projdata;
use kxcore::{CommandOut, InputEv, Workspace};
use std::path::{Path, PathBuf};

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("projdata-{tag}"))
}

#[allow(dead_code)]
fn ev(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

/// The sample as the kloxy twin of its EWF project.
/// The sample as an EWF project opened directly: what only it has (sidecar file, save as of an EWF project).
fn open_ewf_direct(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = super::ewf_store(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

fn open_twin(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.kloxy.is_some(), "{:?}", w.doc.error);
    (w, proj)
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("projdata-{tag}"))
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn open_a3(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy_a3(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

/// [`open_a3`] as an EWF project opened directly.
fn open_a3_ewf_direct(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy_a3(tag);
    let w = super::ewf_store(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

fn tmp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kxcore-projdata-{tag}-dir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The texts of the form of sheet `page` (locked texts: labels of the title block).
fn form_texts(w: &Workspace, page: i64) -> Vec<String> {
    w.doc.model(page).unwrap().form_items.iter().filter_map(|f| f.text.clone()).collect()
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.doc.page_nums();
    nums.into_iter().map(|n| w.doc.page_bytes(n).0).collect()
}

fn header(w: &Workspace) -> [String; 3] {
    w.project_data().header
}

/// The texts the first sheet draws.
fn drawn_texts(w: &mut Workspace) -> Vec<String> {
    let num = w.doc.page_nums()[0];
    w.doc.page_items(num).iter().filter_map(|i| if let kxmodel::draw::Prim::Text { text, .. } = &i.prim { Some(text.clone()) } else { None }).collect()
}

/// Befehl ausführen: ein Rückgängig-Schritt, danach stellt Rückgängig alles wieder her (Wiederholen auch).
/// Am Ende ist der Zustand wieder der vom Anfang.
fn check_undo_step(w: &mut Workspace, run: impl FnOnce(&mut Workspace) -> CommandOut) -> CommandOut {
    let before = all_bytes(w);
    assert!(!w.flags().can_undo);
    let r = run(w);
    assert!(r.ok, "{}", r.message);
    assert!(!r.changed.is_empty(), "keine Änderung gemeldet: {}", r.message);
    assert!(w.flags().can_undo);
    let after = all_bytes(w);
    assert_ne!(before, after, "{}", r.message);
    assert!(w.undo());
    assert_eq!(before, all_bytes(w), "ein Rückgängig-Schritt stellt alles wieder her");
    assert!(!w.flags().can_undo, "es war genau ein Schritt");
    assert!(w.redo());
    assert_eq!(after, all_bytes(w));
    r
}

/// Ein Punkt auf einem wählbaren Gerät (geschlossener Pfad mit Objekt) von Blatt `page`.
fn device_point(w: &mut Workspace, page: i64) -> [f64; 2] {
    use kxewf::draw::Prim;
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

fn select_device(w: &mut Workspace, page: i64) -> [f64; 2] {
    let p = device_point(w, page);
    w.input(ev("down", page, p[0], p[1]));
    w.input(ev("up", page, p[0], p[1]));
    assert!(!w.view.selection().is_empty());
    p
}

// ------------------------------------------------------------------ Projektdaten

#[test]
fn project_data_reads_the_attributes_of_the_schema() {
    let (mut w, _p) = open_a3_ewf_direct("pd-read");
    let r = projdata::proj_data(&mut w, None);
    assert!(r.ok && r.changed.is_empty(), "{}", r.message);
    assert!(r.message.contains("Projektnummer = E-2014-01") && r.message.contains("Projektname = Schema-A3"), "{}", r.message);
    let d = w.project_data();
    assert!(d.is_project && !d.saved, "ohne Sidecar sind es die Vorgaben");
    assert_eq!(d.header[0], "E-2014-01");
    assert_eq!(d.attributes.len(), d.target_texts.len());
    assert!(d.attributes.iter().any(|a| a.label == "Kunde"));
    assert!(!d.fields.is_empty(), "freie Felder des Schriftfelds zur Auswahl");
    // Lesen legt weder Schritt noch Datei an
    assert!(!w.flags().can_undo);
    assert!(!Path::new(&d.sidecar.unwrap()).exists());
}

#[test]
fn project_data_sets_writes_the_header_and_is_one_undo_step() {
    let (mut w, _p) = open_a3_ewf_direct("pd-set");
    let r = check_undo_step(&mut w, |w| projdata::proj_data(w, Some("projektnummer=E-2026-07; Projektname = Neue Anlage ; kunde=Muster AG")));
    assert!(r.message.contains("Projektdaten übernommen"), "{}", r.message);
    assert_eq!(header(&w)[0], "E-2026-07");
    assert_eq!(header(&w)[1], "Neue Anlage");
    // der Sidecar hat auch das Attribut ohne Ziel; die Datei entsteht beim Speichern
    assert!(!w.project_data().saved);
    w.save().unwrap();
    let d = w.project_data();
    assert!(d.saved);
    assert_eq!(d.attributes.iter().find(|a| a.label == "Kunde").unwrap().value, "Muster AG");
    let kp: kxsdk::project::sidecar::KProject = serde_json::from_str(&std::fs::read_to_string(d.sidecar.unwrap()).unwrap()).unwrap();
    assert_eq!(kp.attributes.iter().find(|a| a.label == "Projektnummer").unwrap().value, "E-2026-07");
    // dieselben Werte noch einmal: im Schema ändert sich nichts, kein zweiter Schritt
    assert!(w.undo());
    assert_eq!(header(&w)[0], "E-2014-01", "Rückgängig stellt die Schema-Texte wieder her");
    assert!(w.redo());
    let r2 = projdata::proj_data(&mut w, Some("projektnummer=E-2026-07"));
    assert!(r2.ok && r2.changed.is_empty(), "{}", r2.message);
    assert!(w.undo());
    assert!(!w.flags().can_undo, "der leere Lauf hat keinen Schritt hinterlassen");
}

#[test]
fn project_data_rejects_unknown_labels_and_can_add_new_ones() {
    let (mut w, _p) = open_a3_ewf_direct("pd-new");
    let r = projdata::proj_data(&mut w, Some("gibtesnicht=1"));
    assert!(!r.ok && r.message.contains("Projektnummer"), "nennt die vorhandenen: {}", r.message);
    assert!(!w.flags().can_undo);
    assert!(!Path::new(&w.project_data().sidecar.unwrap()).exists(), "Fehleingabe schreibt nichts");
    let r = projdata::proj_data(&mut w, Some("+Auftrag=A-77"));
    assert!(r.ok && r.message.contains("Auftrag"), "{}", r.message);
    assert!(w.project_data().attributes.iter().any(|a| a.label == "Auftrag" && a.value == "A-77"));
    assert!(w.flags().can_undo, "a new attribute without a target changes only the sidecar, as an undo step");
    // doppelt anlegen geht nicht
    assert!(!projdata::proj_data(&mut w, Some("+auftrag=1")).ok);
}

#[test]
fn project_data_apply_no_only_saves() {
    let (mut w, _p) = open_ewf_direct("pd-noapply");
    let before = header(&w);
    let r = projdata::proj_data(&mut w, Some("projektnummer=X-1;anwenden=nein"));
    assert!(r.ok && r.changed.is_empty(), "{}", r.message);
    assert_eq!(header(&w), before, "the schematic stays");
    assert!(w.flags().can_undo, "saving in the sidecar alone is an undo step");
    assert_eq!(w.project_data().attributes[0].value, "X-1");
    // später übernehmen: der Wert aus dem Sidecar geht ins Schema
    let r = projdata::proj_data(&mut w, Some("name=Zwei"));
    assert!(r.ok && !r.changed.is_empty(), "{}", r.message);
    assert_eq!(header(&w)[0], "X-1");
    assert_eq!(header(&w)[1], "Zwei");
}

/// The project texts of a kloxy schematic are the project's own and every form shows them: there is nothing to apply later.
#[test]
fn project_data_on_the_twin_are_the_project_texts_and_one_undo_step() {
    let (mut w, _p) = open_twin("pd-twin");
    let before = header(&w);
    let r = projdata::proj_data(&mut w, Some("projektnummer=X-1;anwenden=nein"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(header(&w)[0], "X-1");
    assert_eq!(w.project_data().attributes[0].value, "X-1");
    assert!(w.flags().can_undo);
    let r = projdata::proj_data(&mut w, Some("projektnummer=X-1"));
    assert!(r.ok && r.message.contains("unverändert"), "{}", r.message);
    assert!(w.undo());
    assert_eq!(header(&w), before);
    assert!(!w.flags().can_undo, "the unchanged run left no step");
}

#[test]
fn project_data_set_full_table_with_field_target() {
    let (mut w, _p) = open_a3("pd-table");
    let d = w.project_data();
    let f = d.fields.iter().find(|f| f.label.starts_with("Bearb")).cloned().expect("Feld Bearb.");
    let mut attrs = d.attributes.clone();
    let a = attrs.iter_mut().find(|a| a.label == "Bearbeiter").unwrap();
    a.value = "T. Muster".into();
    a.target = kxsdk::project::sidecar::Target::Field { rect: f.rect, label: f.label.clone() };
    let r = w.project_data_set(attrs.clone(), true);
    assert!(r.ok && !r.changed.is_empty(), "{}", r.message);
    let first = w.doc.page_nums()[0];
    assert!(w.doc.model(first).unwrap().form_items.iter().any(|x| x.text.as_deref() == Some("T. Muster")), "das Feld trägt den Wert");
    // zwei Attribute auf demselben Feld: Hinweis
    attrs.push(kxsdk::project::sidecar::Attribute { label: "Doppelt".into(), value: String::new(), target: attrs.iter().find(|a| a.label == "Bearbeiter").unwrap().target.clone() });
    assert!(w.project_data_set(attrs.clone(), false).ok);
    assert_eq!(w.project_data().warnings.len(), 1);
    // Projektkopf-Ziel über 3 geht nicht
    attrs.last_mut().unwrap().target = kxsdk::project::sidecar::Target::Header(7);
    assert!(!w.project_data_set(attrs, true).ok);
}

// ------------------------------------------------------------------ Firmenprofil

#[test]
fn company_profile_reads_writes_and_applies() {
    let dir = tmp_dir("co");
    let dirs = dir.display().to_string();
    let (mut w, _p) = open("co");
    // ohne Angaben: Zusammenfassung, nichts geschrieben
    let r = projdata::proj_company(&mut w, Some(&format!("ordner={dirs}")));
    assert!(r.ok && r.message.contains("Firmenprofil"), "{}", r.message);
    assert!(!dir.join(kxsdk::standard::company::FILE).exists());
    assert!(!w.doc.company_info(Some(&dir)).exists);
    // Texte und Logo speichern (sofort, ohne Schritt)
    let r = projdata::proj_company(&mut w, Some(&format!("ordner={dirs};firma=Muster AG;telefon=044 111 22 33;logo=Muster AG|Haustechnik;logogroesse=30;logofett=nein;auto=ja")));
    assert!(r.ok && r.message.contains("gespeichert"), "{}", r.message);
    assert!(!w.flags().can_undo);
    let info = w.doc.company_info(Some(&dir));
    assert!(info.exists);
    assert_eq!(info.profile.attributes.iter().find(|a| a.label == "Firma").unwrap().value, "Muster AG");
    assert_eq!(info.profile.logo_lines, vec!["Muster AG", "Haustechnik"]);
    assert_eq!((info.profile.logo_size, info.profile.logo_bold, info.profile.auto_apply), (30.0, false, true));
    // dieselbe Eingabe noch einmal: nichts zu ändern
    let r = projdata::proj_company(&mut w, Some(&format!("ordner={dirs};firma=Muster AG")));
    assert!(r.ok && r.message.contains("nichts geändert"), "{}", r.message);
    // Anwenden: Text-Logo und Zusatz-Ziel ins Schema, ein Rückgängig-Schritt
    let mut cp = kxsdk::standard::company::CompanyProfile::load(&dir).unwrap();
    cp.attributes.push(kxsdk::project::sidecar::Attribute { label: "Zusatz".into(), value: "Muster GmbH".into(), target: kxsdk::project::sidecar::Target::Header(2) });
    kxcore::projdata::company_save(&cp, Some(&dir)).unwrap();
    let r = check_undo_step(&mut w, |w| projdata::proj_company(w, Some(&format!("ordner={dirs};anwenden"))));
    assert!(r.message.contains("Firmenprofil angewendet"), "{}", r.message);
    let drawn = drawn_texts(&mut w);
    assert!(drawn.iter().any(|t| t.contains("Muster AG") && t.contains("Haustechnik")), "{drawn:?}");
    assert_eq!(header(&w)[2], "Muster GmbH");
    // schon angewendet: kein neuer Schritt
    let r = w.company_apply(Some(&dir));
    assert!(r.ok && r.changed.is_empty(), "{}", r.message);
    assert!(w.undo());
    assert!(!w.flags().can_undo, "nur ein Schritt");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn company_profile_errors_and_picture_logo() {
    let dir = tmp_dir("co-err");
    let dirs = dir.display().to_string();
    let (mut w, _p) = open("co-err");
    let r = projdata::proj_company(&mut w, Some(&format!("ordner={dirs};gibtesnicht=1")));
    assert!(!r.ok && r.message.contains("Firma"), "{}", r.message);
    assert!(!projdata::proj_company(&mut w, Some(&format!("ordner={dirs};logogroesse=abc"))).ok);
    assert!(!projdata::proj_company(&mut w, Some(&format!("ordner={dirs};logobild={}", dir.join("fehlt.png").display()))).ok);
    assert!(!dir.join(kxsdk::standard::company::FILE).exists(), "Fehler schreiben nichts");
    // ein PNG ins Profil: es wird in den Firmenordner kopiert
    let png = kxewf::image::encode_png(&kxewf::image::Raster { w: 2, h: 2, rgba: vec![0, 120, 200, 255, 255, 255, 255, 255, 40, 40, 40, 255, 90, 90, 90, 255] });
    let src = dir.join("quelle.png");
    std::fs::write(&src, &png).unwrap();
    let r = projdata::proj_company(&mut w, Some(&format!("ordner={dirs};logobild={}", src.display())));
    assert!(r.ok, "{}", r.message);
    assert!(dir.join("Logo.png").is_file());
    let info = w.doc.company_info(Some(&dir));
    assert_eq!(info.profile.logo_image.as_deref(), Some("Logo.png"));
    assert!(info.logo_path.unwrap().ends_with("Logo.png"));
    // Bild entfernen
    assert!(projdata::proj_company(&mut w, Some(&format!("ordner={dirs};logobild=kein"))).ok);
    assert!(w.doc.company_info(Some(&dir)).profile.logo_image.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_company_dir_switch_applies_to_the_thread_that_made_it() {
    let dir = tmp_dir("co-global");
    let (mut w, _p) = open("co-global");
    {
        let _firma = projdata::CompanyDirHere::enter(dir.clone());
        assert_eq!(projdata::company_dir(), dir);
        let r = projdata::proj_company(&mut w, Some("firma=Global AG"));
        assert!(r.ok, "{}", r.message);
        assert_eq!(kxsdk::standard::company::CompanyProfile::load(&dir).unwrap().attributes[0].value, "Global AG");
    }
    assert!(projdata::company_dir().ends_with("Firma"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Eigener Firmenordner je Thread: gilt nur, solange die Marke lebt, geschachtelt, und andere Threads sehen ihn nicht.
/// Damit laufen Tests mit eigenem Firmenordner gleichzeitig.
#[test]
fn company_dir_here_is_per_thread_and_ends_with_the_mark() {
    let t = kxtest::Temp::new("firma-hier");
    let (a, b) = (t.join("A"), t.join("B"));
    {
        let _a = projdata::CompanyDirHere::enter(&a);
        assert_eq!(projdata::company_dir(), a);
        {
            let _b = projdata::CompanyDirHere::enter(&b);
            assert_eq!(projdata::company_dir(), b);
        }
        assert_eq!(projdata::company_dir(), a, "nach der inneren Marke wieder der äussere Ordner");
        let other = std::thread::spawn(projdata::company_dir).join().unwrap();
        assert_ne!(other, a, "ein anderer Thread sieht den Ordner dieses Threads nicht");
    }
    assert_ne!(projdata::company_dir(), a);
}

// ------------------------------------------------------------------ Übersetzen

#[test]
fn translate_lists_tables_and_replaces_texts() {
    let (mut w, _p) = open("tr");
    let r = projdata::proj_translate(&mut w, None);
    assert!(r.ok && r.message.contains("en (Englisch"), "{}", r.message);
    let tables = kxcore::projtrans::translation_tables();
    assert!(tables.iter().any(|t| t.id == "en" && t.entries > 50));

    let r = check_undo_step(&mut w, |w| projdata::proj_translate(w, Some("sprache=en")));
    assert!(r.message.contains("übersetzt") && r.message.contains("Englisch"), "{}", r.message);
    let texts = form_texts(&w, 102);
    assert!(texts.iter().any(|t| t == "Date") && texts.iter().any(|t| t == "Page"), "{texts:?}");
    // zurück mit der umgekehrten Tabelle
    let r = projdata::proj_translate(&mut w, Some("sprache=Englisch;richtung=zurück"));
    assert!(r.ok && r.message.contains("zurückübersetzt"), "{}", r.message);
    let texts = form_texts(&w, 102);
    assert!(texts.iter().any(|t| t == "Datum"), "{texts:?}");
    // unbekannte Sprache: Fehler mit den vorhandenen
    let r = projdata::proj_translate(&mut w, Some("sprache=Klingonisch"));
    assert!(!r.ok && r.message.contains("en (Englisch)"), "{}", r.message);
}

#[test]
fn translate_missing_texts_and_pdf_do_not_touch_the_schema() {
    let (mut w, _p) = open_a3("tr-more");
    let dir = tmp_dir("tr-more");
    let csv = dir.join("fehlend.csv");
    let before = all_bytes(&mut w);
    let r = projdata::proj_translate(&mut w, Some(&format!("sprache=en;aktion=fehlend;ziel={}", csv.display())));
    assert!(r.ok && r.message.contains("fehlende Texte"), "{}", r.message);
    let text = std::fs::read_to_string(&csv).unwrap();
    assert!(text.starts_with('\u{feff}') && text.contains("Deutsch;Englisch"), "{text}");
    let r = projdata::proj_translate(&mut w, Some("sprache=en;aktion=fehlend"));
    assert!(r.ok && r.message.contains("kennt die Tabelle"), "{}", r.message);
    let pdf = dir.join("en.pdf");
    let r = projdata::proj_translate(&mut w, Some(&format!("sprache=en;aktion=pdf;ziel={}", pdf.display())));
    assert!(r.ok && r.message.contains("13 Blätter"), "{}", r.message);
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    assert!(!projdata::proj_translate(&mut w, Some("sprache=en;aktion=pdf")).ok, "Ziel fehlt");
    assert_eq!(before, all_bytes(&mut w), "das Schema bleibt");
    assert!(!w.flags().can_undo);
    let _ = std::fs::remove_dir_all(&dir);
}

// ------------------------------------------------------------------ Raster

#[test]
fn grid_toggle_logic() {
    assert_eq!(projdata::grid_toggle(true, None), (false, "Raster: aus".to_string()));
    assert_eq!(projdata::grid_toggle(false, None), (true, "Raster: an".to_string()));
    assert_eq!(projdata::grid_toggle(false, Some("aus")), (false, "Raster: aus".to_string()));
    assert!(projdata::grid_toggle(true, Some("an")).0);
    assert!(projdata::grid_toggle(false, Some("Ein")).0);
}

// ------------------------------------------------------------------ Einstellungen

#[test]
fn settings_read_and_write_the_project_header() {
    let (mut w, _p) = open_a3("set");
    let s = w.doc.project_settings();
    assert!(s.is_project);
    assert_eq!(s.norm, "DIN 40719-2");
    assert_eq!(s.tag_format, "knn_pre_anl_upr_din");
    assert_eq!((s.tag_mode.as_str(), s.tag_prefix, s.tag_upper, s.tag_per_anl), ("knn", true, true, false));
    assert_eq!(s.max_pages, 999);
    assert_eq!(s.options, vec!["snap", "grid", "lines", "trace", "color", "frame", "memos"]);
    assert_eq!(s.header[0], "E-2014-01");
    assert_eq!(s.tag_profile, "din40719");
    let r = projdata::proj_settings(&mut w, None);
    assert!(r.ok && r.message.contains("DIN 40719-2") && r.message.contains("fortlaufend"), "{}", r.message);
    assert!(!w.flags().can_undo);

    // setzen: ein Schritt, im Kopf von main.ewm
    let before = w.doc.project_settings();
    let r = projdata::proj_settings(&mut w, Some("norm=IEC 61346;kennzeichen=nrm_pre_upr_din;blattzahl=500;optionen=grid snap"));
    assert!(r.ok && !r.changed.is_empty(), "{}", r.message);
    let s = w.doc.project_settings();
    assert_eq!((s.norm.as_str(), s.max_pages, s.tag_per_anl), ("IEC 61346", 500, true));
    assert_eq!(s.options, vec!["snap", "grid"], "Reihenfolge wie EWF");
    assert!(w.flags().can_undo);
    assert!(w.undo());
    let back = w.doc.project_settings();
    assert_eq!((back.norm, back.max_pages, back.options, back.tag_format), (before.norm, before.max_pages, before.options, before.tag_format));
    assert!(!w.flags().can_undo);
    assert!(w.redo());
    // noch einmal dasselbe: kein neuer Schritt
    let r = projdata::proj_settings(&mut w, Some("norm=IEC 61346"));
    assert!(r.ok && r.changed.is_empty() && r.message.contains("nichts zu ändern"), "{}", r.message);
    // die neue Zählweise gilt im Kern (Kennzeichen-Format)
}

#[test]
fn settings_survive_save_and_reopen() {
    let proj = work_copy("set-save");
    let path = proj.path().to_path_buf();
    let mut w = Workspace::open(&path);
    assert!(projdata::proj_settings(&mut w, Some("norm=IEC 61346;blattzahl=300")).ok);
    w.save().unwrap();
    let w2 = Workspace::open(&path);
    let s = w2.doc.project_settings();
    assert_eq!((s.norm.as_str(), s.max_pages), ("IEC 61346", 300));
}

#[test]
fn settings_reject_bad_input_without_a_step() {
    let (mut w, _p) = open("set-bad");
    for bad in ["blattzahl=0", "blattzahl=abc", "optionen=snap blau", "kennzeichen=xyz_pre", "kennzeichen=knn pre", "profil=iso", "gibtes=nicht", "ohne gleich"] {
        let r = projdata::proj_settings(&mut w, Some(bad));
        assert!(!r.ok, "{bad}: {}", r.message);
    }
    // gültiges neben ungültigem ändert nichts
    let r = projdata::proj_settings(&mut w, Some("norm=Neu;blattzahl=x"));
    assert!(!r.ok);
    assert_eq!(w.doc.project_settings().norm, "DIN 40719-2");
    assert!(!w.flags().can_undo);
}

#[test]
fn settings_tag_profile_goes_to_the_sidecar() {
    let (mut w, _p) = open_ewf_direct("set-prof");
    let r = projdata::proj_settings(&mut w, Some("profil=81346-2009"));
    assert!(r.ok, "{}", r.message);
    assert!(!w.flags().can_undo, "das Profil liegt im Sidecar, nicht im Schema");
    assert_eq!(w.doc.project_settings().tag_profile, "81346-2009");
    assert!(w.flags().dirty, "the profile is a project record that is not saved yet");
    w.save().unwrap();
    let kp: kxsdk::project::sidecar::KProject = serde_json::from_str(&std::fs::read_to_string(w.project_data().sidecar.unwrap()).unwrap()).unwrap();
    assert_eq!(kp.tag_profile, "81346-2009");
    let r = projdata::proj_settings(&mut w, Some("profil=81346-2009"));
    assert!(r.message.contains("nichts zu ändern"), "{}", r.message);
}

#[test]
fn commands_need_an_open_schema() {
    let mut w = Workspace::default();
    for f in [projdata::proj_data as fn(&mut Workspace, Option<&str>) -> CommandOut, projdata::proj_translate, projdata::proj_settings, projdata::proj_company] {
        // proj_company liest nur den Firmenordner, braucht aber ohne `anwenden` kein Schema
        let r = f(&mut w, Some("anwenden"));
        assert!(!r.ok, "{}", r.message);
    }
}

#[test]
fn save_as_keeps_going_when_the_extras_cannot_be_copied_and_spares_a_sibling_of_the_other_kind() {
    let proj = work_copy("saveas2");
    let orig = proj.path().to_path_buf();
    // save as of an EWF project: the copy is an EWF project
    let mut w = super::ewf_store(&orig);
    // Sperre, damit es Zusatzdaten gibt
    select_device(&mut w, 102);
    assert!(exec(&mut w, "mod.protect").ok);
    w.save().unwrap();
    let locked = w.doc.locked_set(102).len();
    let parent = orig.parent().unwrap().to_path_buf();
    // Ziel A: am Ort des Zusatzordners liegt eine Datei, das Kopieren der Zusatzdaten schlägt fehl
    let a = parent.join("KopieA.ewf");
    std::fs::write(parent.join("KopieA.kx"), "im Weg").unwrap();
    let r = kxcore::exec_arg(&mut w, "file.saveas", Some(a.to_str().unwrap()));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Zusatzdaten"), "die Warnung steht in der Meldung: {}", r.message);
    assert_eq!(w.doc.path.as_deref(), Some(a.as_path()), "der Pfad zeigt auf die Kopie, nicht aufs Original");
    assert_eq!(w.doc.project_path(), Some(&a));
    assert_eq!(w.doc.locked_set(102).len(), locked, "die Sperren gelten weiter");
    assert!(!w.flags().dirty);
    // Ziel B: neben dem Ziel liegt ein gleichnamiges .ewd mit eigenen Zusatzdaten: die bleiben
    let proj = work_copy("saveas3");
    let (mut w, b) = (super::ewf_store(proj.path()), parent.join("KopieB.ewf"));
    let sibling_dir = parent.join("KopieB.kx");
    std::fs::create_dir_all(&sibling_dir).unwrap();
    std::fs::write(sibling_dir.join("sperren.json"), "{\"pages\":{}}").unwrap();
    std::fs::write(parent.join("KopieB.ewd"), "x").unwrap();
    let r = kxcore::exec_arg(&mut w, "file.saveas", Some(b.to_str().unwrap()));
    assert!(r.ok, "{}", r.message);
    assert_eq!(std::fs::read_to_string(sibling_dir.join("sperren.json")).unwrap(), "{\"pages\":{}}", "der Bestand des .ewd bleibt");
}

#[test]
fn save_as_inside_the_schematic_itself_is_refused() {
    let proj = work_copy("saveas-inside");
    let orig = proj.path().to_path_buf();
    // save as of an EWF project: the copy is an EWF project
    let mut w = super::ewf_store(&orig);
    let inside = orig.join("Kopie.ewf");
    let r = kxcore::exec_arg(&mut w, "file.saveas", Some(inside.to_str().unwrap()));
    assert!(!r.ok, "{}", r.message);
    assert!(!inside.exists(), "nothing is left behind");
    assert_eq!(w.doc.path.as_deref(), Some(orig.as_path()), "the path stays");
}
