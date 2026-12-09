//! Paths the AI may use: project, app data, company and catalog folder; the user is not limited.

use kxcore::exec_arg;
use kxcore::projdata;
use kxcore::projdata::AiOrigin;
use kxcore::settings;
use kxcore::Workspace;
use std::path::Path;
use std::path::PathBuf;

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("hardening-t8-{tag}"))
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kxcore-t8-t-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

#[test]
fn ai_paths_are_limited_to_the_project_the_app_data_the_company_and_the_catalog_folder() {
    let (w, _p) = open("allow");
    let proj = w.doc.path.clone().unwrap();
    let dir = proj.parent().unwrap().to_path_buf();
    // erlaubt: im Projektordner (auch eine Datei, die es noch nicht gibt)
    assert!(projdata::path_allowed(&w, &dir.join("export.csv")).is_ok());
    assert!(projdata::path_allowed(&w, &dir.join("neu").join("tief").join("x.csv")).is_ok());
    assert!(projdata::path_allowed(&w, &projdata::company_dir().join("Logo.png")).is_ok());
    assert!(projdata::path_allowed(&w, &settings::catalog_dir().join("x.csv")).is_ok());
    if let Some(a) = std::env::var_os("APPDATA") {
        assert!(projdata::path_allowed(&w, &PathBuf::from(a).join("SchemaGPT").join("x.txt")).is_ok());
    }
    // verboten
    let other = temp("allow-other").join("x.csv");
    assert!(projdata::path_allowed(&w, &other).is_err(), "ausserhalb");
    assert!(projdata::path_allowed(&w, Path::new("")).is_err());
    assert!(projdata::path_allowed(&w, Path::new("export.csv")).is_err(), "relativ");
    assert!(projdata::path_allowed(&w, Path::new("sub\\export.csv")).is_err(), "relativ");
    let up = format!("{}\\..\\..\\x.csv", dir.display());
    assert!(projdata::path_allowed(&w, Path::new(&up)).is_err(), "..");
    assert!(projdata::path_allowed(&w, Path::new("\\\\server\\share\\x.csv")).is_err(), "UNC");
    assert!(projdata::path_allowed(&w, Path::new("//server/share/x.csv")).is_err(), "UNC");
    assert!(projdata::path_allowed(&w, Path::new("\\\\?\\C:\\Windows\\x.csv")).is_err(), "Gerätepfad");
    let ads = format!("{}\\x.csv:strom", dir.display());
    assert!(projdata::path_allowed(&w, Path::new(&ads)).is_err(), "Datenstrom");
    // ein Ordner mit gleichem Anfang ist nicht der Projektordner
    let sibling = PathBuf::from(format!("{}-x", dir.display())).join("x.csv");
    assert!(projdata::path_allowed(&w, &sibling).is_err(), "Geschwisterordner");
}

#[test]
fn commands_from_the_ai_check_their_paths_and_commands_from_the_user_do_not() {
    let (mut w, _p) = open("allow-cmd");
    let dir = w.doc.path.clone().unwrap().parent().unwrap().to_path_buf();
    let outside = temp("allow-cmd-out");
    let (inside_csv, outside_csv) = (dir.join("fehlend.csv"), outside.join("fehlend.csv"));

    // Nutzer: frei
    let r = projdata::proj_translate(&mut w, Some(&format!("sprache=en;aktion=fehlend;ziel={}", outside_csv.display())));
    assert!(r.ok, "{}", r.message);
    assert!(outside_csv.is_file());
    let _ = std::fs::remove_file(&outside_csv);

    {
        let _ki = AiOrigin::enter();
        assert!(projdata::ai_origin());
        // Ziel ausserhalb: abgelehnt, nichts geschrieben
        let r = projdata::proj_translate(&mut w, Some(&format!("sprache=en;aktion=fehlend;ziel={}", outside_csv.display())));
        assert!(!r.ok && r.message.contains("nicht erlaubt"), "{}", r.message);
        assert!(!outside_csv.exists());
        // relatives Ziel
        let r = projdata::proj_translate(&mut w, Some("sprache=en;aktion=fehlend;ziel=fehlend.csv"));
        assert!(!r.ok && r.message.contains("nicht erlaubt"), "{}", r.message);
        // Tabelle als Pfad ausserhalb
        let evil = outside.join("Texte_ev.txt");
        std::fs::write(&evil, "Evil\n\n*Datum\n>Date\n").unwrap();
        let r = projdata::proj_translate(&mut w, Some(&format!("sprache={};aktion=fehlend", evil.display())));
        assert!(!r.ok && r.message.contains("nicht erlaubt"), "{}", r.message);
        // im Projektordner und ein Kürzel gehen
        let r = projdata::proj_translate(&mut w, Some(&format!("sprache=en;aktion=fehlend;ziel={}", inside_csv.display())));
        assert!(r.ok, "{}", r.message);
        assert!(inside_csv.is_file());
        // Firmenprofil: Logo und Ordner
        let r = projdata::proj_company(&mut w, Some(&format!("logobild={}", outside.join("l.png").display())));
        assert!(!r.ok && r.message.contains("nicht erlaubt"), "{}", r.message);
        let r = projdata::proj_company(&mut w, Some(&format!("firmenordner={}", outside.display())));
        assert!(!r.ok && r.message.contains("nicht erlaubt"), "{}", r.message);
        assert_ne!(projdata::company_dir(), outside, "der Firmenordner wurde nicht verstellt");
        // Katalog, Listen, E/A, Einstellungen
        let r = exec_arg(&mut w, "cat.edit", Some(&format!("aktion=export;datei={}", outside_csv.display())));
        assert!(!r.ok && r.message.contains("nicht erlaubt"), "{}", r.message);
        let r = exec_arg(&mut w, "cat.edit", Some(&format!("katalog={};aktion=liste", outside.display())));
        assert!(!r.ok && r.message.contains("nicht erlaubt"), "{}", r.message);
        let r = exec_arg(&mut w, "io.excel", Some(&format!("pfad={}", outside.join("io.csv").display())));
        assert!(!r.ok && r.message.contains("nicht erlaubt"), "{}", r.message);
        assert!(!outside.join("io.csv").exists());
        let r = exec_arg(&mut w, "app.settings", Some(&format!("katalog={}", outside.display())));
        assert!(!r.ok && r.message.contains("nicht erlaubt"), "{}", r.message);
    }
    assert!(!projdata::ai_origin(), "die Marke endet mit dem Aufruf");
    // danach wieder frei
    let r = exec_arg(&mut w, "cat.edit", Some(&format!("katalog={};aktion=liste", outside.display())));
    assert!(r.ok, "{}", r.message);
}
