//! Tests der Härtung zum Abschluss T8: CSV-Formelschutz (Katalog, Übersetzung), Pfad-Allowlist für Aufrufe der KI,
//! „Anschlusspunkte immer anzeigen“ (`pins_always`) und die Auswahl-Signatur von `dev.type`.
//! Arbeitet nur mit Kopien des Beispielprojekts und Temp-Ordnern.

use mscatalog::{Author, Catalog};
use mscore::catalog_edit::{self as ce, ImportRequest, ProductInput};
use mscore::projdata::{self, AiOrigin};
use mscore::{exec_arg, settings, Workspace};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("hardening-t8-{tag}"))
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mscore-t8-t-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open(proj.path());
    assert!(w.is_open(), "{:?}", w.error);
    (w, proj)
}

/// Zellen einer CSV (einfach: ohne Anführungszeichen mit Strichpunkt darin).
fn cells(csv: &str) -> Vec<String> {
    csv.trim_start_matches('\u{feff}').lines().flat_map(|l| l.split(';').map(|c| c.trim_matches('"').to_string()).collect::<Vec<_>>()).collect()
}

fn assert_no_formula(csv: &str, what: &str) {
    for c in cells(csv) {
        let numeric = c.replace(',', ".").parse::<f64>().is_ok();
        assert!(!c.starts_with(['=', '+', '@', '\t', '\r']) && (!c.starts_with('-') || numeric), "{what}: Zelle {c:?} wäre eine Formel");
    }
}

// ================================================================== 1. CSV-Formelschutz

#[test]
fn catalog_export_protects_formula_cells_and_reads_back_unchanged() {
    let dir = temp("cat-csv").join("Katalog");
    Catalog::init_with_seed(&dir, &Author("Test".into())).unwrap();
    let input = ProductInput {
        maker: "=Cmd|calc".into(),
        typ: "-K1 Pumpe".into(),
        aggregate_type: "aggr.pu".into(),
        article_no: "@SUM(A1)".into(),
        supplier: "+41 79".into(),
        price: Some(-12.5),
        data: BTreeMap::from([("power_kw".to_string(), "0,25".to_string())]),
        ..Default::default()
    };
    ce::save_product(Some(&dir), &input).unwrap();
    let file = temp("cat-csv-out").join("katalog.csv");
    assert_eq!(ce::export_csv(Some(&dir), &file, "", None, false).unwrap(), 1);
    let text = std::fs::read_to_string(&file).unwrap();
    assert_no_formula(&text, "Katalog");
    assert!(text.contains("'=Cmd|calc") && text.contains("'-K1 Pumpe") && text.contains("'@SUM(A1)") && text.contains("'+41 79"), "{text}");
    assert!(text.contains("-12.50"), "reine Zahlen bleiben ohne Apostroph: {text}");
    // Tabulator am Anfang (Excel: Formel) ist ebenfalls geschützt
    assert_eq!(msformat::pricelist::csv_field("\t=1+1"), "'\t=1+1");
    assert_eq!(msformat::pricelist::unguard_cell("'\t=1+1"), "\t=1+1");
    // zurück: nichts hat sich geändert, und es ist kein Apostroph in den Daten gelandet
    let p = ce::import_preview(Some(&dir), &ImportRequest { file: file.display().to_string(), ..Default::default() }).unwrap();
    assert_eq!((p.counts.new, p.counts.changed, p.counts.unchanged, p.counts.skipped), (0, 0, 1, 0), "{:?}", p.rows);
    ce::import_apply(Some(&dir), &ImportRequest { file: file.display().to_string(), ..Default::default() }).unwrap();
    let cat = Catalog::open(&dir);
    assert!(
        cat.products.iter().all(|p| !p.maker.starts_with('\'') && !p.typ.starts_with('\'') && !p.article_no.starts_with('\'') && !p.supplier.starts_with('\'')),
        "{:?}",
        cat.products.iter().map(|p| (&p.maker, &p.typ)).collect::<Vec<_>>()
    );
    assert_eq!(cat.products.len(), 1);
}

#[test]
fn translation_csv_protects_formula_cells() {
    let (mut w, _p) = open("tr-csv");
    // ein Text mit „=“ am Anfang, wie ein Betriebsmittel-Kennzeichen mit Anlage
    w.session.as_mut().unwrap().add_text(102, [300.0, 300.0], "=L01.KL01", 3.5).expect("Text gesetzt");
    w.touch(102);
    let dir = temp("tr-csv-dir");
    // Sprache, die Excel als Formel läse
    let table = dir.join("Texte_zz.txt");
    std::fs::write(&table, "=HYPERLINK(\"http://x\")\n\n*Datum\n>-Date\n").unwrap();
    let csv = dir.join("fehlend.csv");
    let r = projdata::proj_translate(&mut w, Some(&format!("sprache={};aktion=fehlend;ziel={}", table.display(), csv.display())));
    assert!(r.ok, "{}", r.message);
    let text = std::fs::read_to_string(&csv).unwrap();
    assert_no_formula(&text, "Übersetzung");
    assert!(text.contains("Deutsch;\"'=HYPERLINK"), "{text}");
    assert!(text.contains("\n'=L"), "Texte mit „=“ am Anfang (Betriebsmittel-Kennzeichen) sind geschützt: {text}");
}

// ================================================================== 2. Pfad-Allowlist

#[test]
fn ai_paths_are_limited_to_the_project_the_app_data_the_company_and_the_catalog_folder() {
    let (w, _p) = open("allow");
    let proj = w.path.clone().unwrap();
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
    let dir = w.path.clone().unwrap().parent().unwrap().to_path_buf();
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

// ================================================================== 3. pins_always

#[test]
fn pins_always_gives_the_connection_points_of_a_page_for_the_overlay() {
    let _einst = settings::SettingsHere::enter();
    settings::set_file(Some(temp("pins").join("einstellungen.json")));
    let (mut w, _p) = open("pins");
    // eine Leitung weg: ihre Anschlüsse sind dann frei (die Mehrzweckhalle ist sonst ganz verdrahtet)
    let wire = w.session.as_ref().unwrap().model(102).unwrap().wires[0].id;
    w.session.as_mut().unwrap().delete_objects(102, &[wire]);
    w.touch(102);
    assert!(!settings::pins_always());
    assert!(w.pin_overlay(102).is_empty(), "aus: nichts");
    let r = exec_arg(&mut open("pins-cmd").0, "app.settings", Some("anschlusspunkte=ja"));
    assert!(r.ok, "{}", r.message);
    assert!(settings::pins_always());
    let dots = w.pin_overlay(102);
    assert!(dots.len() > 10, "Blatt 102 hat viele Anschlüsse: {}", dots.len());
    assert!(dots.iter().any(|d| d.connected) && dots.iter().any(|d| !d.connected), "frei und belegt");
    // je Stelle ein Punkt
    let mut keys: Vec<(i64, i64)> = dots.iter().map(|d| ((d.pt[0] * 10.0).round() as i64, (d.pt[1] * 10.0).round() as i64)).collect();
    let n = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), n);
    assert!(w.pin_overlay(999).is_empty());
    settings::update(&serde_json::json!({"sheet": {"pins_always": false}})).unwrap();
    assert!(w.pin_overlay(102).is_empty());
    settings::reset_for_tests();
    settings::set_file(None);
}

// ================================================================== 4. dev.type mit Auswahl-Signatur

#[test]
fn dev_type_with_a_stale_selection_signature_is_refused() {
    let (mut w, _p) = open("devtype");
    let cat = temp("devtype-cat").join("Katalog");
    Catalog::init_with_seed(&cat, &Author("Test".into())).unwrap();
    // Schütz -102Q4 gewählt; die Signatur nennt Kennungen, wie die Oberfläche sie bekommt
    let id = |w: &Workspace, tag: &str| w.session.as_ref().unwrap().model(102).unwrap().devices.iter().find(|d| d.tag().trim_start_matches('-') == tag).expect(tag).symbol;
    let (a, b, c) = (id(&w, "102Q2"), id(&w, "102Q4"), id(&w, "102Q6"));
    w.select_ids(102, [b]);
    let sym = w.device_detail().expect("Gerät gewählt").sym.as_i64();
    let typ = move |w: &Workspace| w.session.as_ref().unwrap().project().and_then(|p| p.sym(sym)).and_then(|r| r.get_str("typ")).unwrap_or_default().trim().to_string();
    let before = typ(&w);
    // der Dialog sah eine andere Auswahl (Objekt) oder ein anderes Blatt
    for sig in [format!("seite=102;obj={a}"), format!("seite=101;obj={b}"), format!("seite=102;obj={b},{c}")] {
        let r = exec_arg(&mut w, "dev.type", Some(&format!("{sig};typ=STALE 1;katalog={}", cat.display())));
        assert!(!r.ok && r.message.contains("Auswahl hat sich geändert"), "{sig}: {}", r.message);
    }
    assert_eq!(typ(&w), before, "nichts geändert");
    assert!(!w.flags().can_undo);
    // dev.article und dev.aux prüfen ebenfalls
    let r = exec_arg(&mut w, "dev.article", Some(&format!("seite=102;obj=1;produkt=x;katalog={}", cat.display())));
    assert!(!r.ok && r.message.contains("Auswahl hat sich geändert"), "{}", r.message);
    // stimmt die Signatur (Reihenfolge egal), gilt der Befehl; ohne Signatur wie bisher
    assert!(w.selection_matches(102, &[b]) && !w.selection_matches(102, &[a]) && !w.selection_matches(101, &[b]));
    let r = exec_arg(&mut w, "dev.type", Some(&format!("seite=102;obj={b};typ=NEUTYP 1;katalog={}", cat.display())));
    assert!(r.ok, "{}", r.message);
    assert_eq!(typ(&w), "NEUTYP 1");
    let r = exec_arg(&mut w, "dev.type", Some(&format!("typ=NEUTYP 2;katalog={}", cat.display())));
    assert!(r.ok, "{}", r.message);
    assert_eq!(typ(&w), "NEUTYP 2");
}
