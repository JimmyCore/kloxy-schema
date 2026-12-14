//! Tests der Einstellungen: Datei (nur Temp-Ordner), Übernahme der alten `app.ron`, Prüfung der Werte, Befehl `app.settings`
//! und die Wirkung im Kern (Rasterweite, Verbindungspunkte). Die Einstellungen sind ein Prozess-Zustand: jeder Test
//! nimmt eigene über `SettingsHere` (gilt nur für seinen Thread), so laufen sie gleichzeitig mit allen anderen.

use kxcore::settings::{self, Settings, SettingsHere};
use kxcore::{exec, exec_arg, InputEv, Workspace};
use std::path::PathBuf;

/// Eigene Einstellungen des Tests und ihre Ablage im Temp-Ordner; beim Ende gilt wieder der vorige Stand.
struct Guard(#[allow(dead_code)] SettingsHere);

fn guard(tag: &str) -> (Guard, PathBuf) {
    let g = Guard(SettingsHere::enter());
    let dir = std::env::temp_dir().join(format!("kxcore-settings-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    settings::reset_for_tests();
    settings::set_file(Some(dir.join("einstellungen.json")));
    // die echte app.ron des Rechners darf nie hineinspielen
    settings::set_legacy_file(Some(dir.join("gibt-es-nicht.ron")));
    (g, dir)
}

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("settings-{tag}"))
}

fn ev(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

fn count_kind(w: &Workspace, page: i64, kind: &str) -> usize {
    w.doc.session.as_ref().unwrap().doc(page).unwrap().objects.iter().filter(|o| o.raw_kind() == kind).count()
}

#[test]
fn defaults_are_dark_with_every_drawing_help_on() {
    let (_g, _dir) = guard("defaults");
    let s = settings::current();
    assert_eq!(s, Settings::default());
    assert_eq!((s.ui.theme_mode, s.ui.paper, s.ui.scroll.as_str()), (2, 2, "fliessend"));
    assert!(s.sheet.pin_snap && s.sheet.auto_dots && s.sheet.retag && s.sheet.grid == 0.0 && s.sheet.grid_style == "punkte");
    assert!(settings::grid_override().is_none() && settings::pin_snap() && settings::auto_dots());
}

#[test]
fn update_writes_the_file_through_a_temp_file_and_reads_it_back() {
    let (_g, dir) = guard("file");
    let file = dir.join("einstellungen.json");
    assert!(!file.exists());
    let s = settings::update(&serde_json::json!({ "sheet": { "grid": 5.0, "grid_style": "kreuze", "auto_dots": false }, "ui": { "theme_mode": 1 } })).expect("ändern");
    assert_eq!((s.sheet.grid, s.sheet.grid_style.as_str(), s.sheet.auto_dots, s.ui.theme_mode), (5.0, "kreuze", false, 1));
    assert!(file.exists());
    assert!(!dir.join("einstellungen.json.tmp").exists(), "die Zwischendatei bleibt nicht liegen");
    let back = settings::load_from(&file).expect("lesbar");
    assert_eq!(back, s);
    // eine zweite Änderung lässt die erste stehen (Teilobjekt)
    let s2 = settings::update(&serde_json::json!({ "ui": { "scroll": "seite" } })).unwrap();
    assert_eq!((s2.ui.scroll.as_str(), s2.sheet.grid, s2.ui.theme_mode), ("seite", 5.0, 1));
    assert_eq!(settings::load_from(&file).unwrap(), s2);
    // das Programm startet danach mit diesem Stand
    settings::reset_for_tests();
    assert_eq!(settings::init(), s2);
    assert_eq!(settings::grid_override(), Some(5.0));
}

#[test]
fn values_are_checked_and_never_hold_a_key() {
    let (_g, dir) = guard("check");
    // unsinnige Werte werden auf erlaubte gebracht, falsche Typen abgelehnt
    let s = settings::update(&serde_json::json!({ "sheet": { "grid": 0.1, "grid_style": "wellen" }, "ui": { "theme_mode": 9, "paper": 7, "scroll": "irgendwie" } })).unwrap();
    assert_eq!((s.sheet.grid, s.sheet.grid_style.as_str(), s.ui.theme_mode, s.ui.paper, s.ui.scroll.as_str()), (0.0, "punkte", 2, 2, "fliessend"));
    assert!(settings::update(&serde_json::json!({ "sheet": { "grid": "viel" } })).is_err());
    assert_eq!(settings::current().sheet.grid, 0.0, "ein abgelehnter Wert ändert nichts");
    // die Datei kennt keinen Schlüssel
    let text = std::fs::read_to_string(dir.join("einstellungen.json")).unwrap().to_lowercase();
    assert!(!text.contains("api") && !text.contains("secret") && !text.contains("password"), "{text}");
    // eine kaputte Datei ergibt die Vorgaben, kein Absturz
    std::fs::write(dir.join("einstellungen.json"), "{ das ist kein json").unwrap();
    settings::reset_for_tests();
    assert_eq!(settings::init(), Settings::default());
}

#[test]
fn old_app_ron_is_imported_once_and_the_key_stays_out() {
    let (_g, dir) = guard("legacy");
    // Abschnitts-Format (settings_v2) wie das alte Programm es schreibt, mit Feldern, die hier keine Rolle spielen
    let v2 = r#"(ui:(brand:Messgeraet,theme_mode:1,chat_hidden:true,rev:5),sheet:(scroll_mode:Page,line_mode:Deg45,grid:5.0,grid_hidden:true,grid_style:2,pin_snap_off:true,auto_dot_off:true,show_paths:true,no_retag:true,pins_always:true,paper:1),paths:(libraries:["C:/Bib/Symbols.ewl","D:/Zweit/Symbols.ewl"],forms_dir:Some("C:/Bib/Formulare"),template_project:Some("C:/Vorlagen/V.ewf"),articles_dir:Some("C:/Bib/Artikel"),company_dir:Some("C:/Firma"),catalog_manager:true,standard_manager:true),ai:(api_key:"geheim-123"),symbols:(favs:["ETM019","ETM020"],recent:["ETM001"]))"#;
    let mut map = std::collections::HashMap::new();
    map.insert("settings_v2".to_string(), v2.to_string());
    map.insert("window".to_string(), "(irgendwas)".to_string());
    let ron = dir.join("app.ron");
    std::fs::write(&ron, ron::to_string(&map).unwrap()).unwrap();
    let before = std::fs::read(&ron).unwrap();
    settings::set_legacy_file(Some(ron.clone()));
    let s = settings::init();
    assert_eq!((s.ui.theme_mode, s.ui.paper, s.ui.scroll.as_str()), (1, 1, "seite"));
    assert_eq!(
        (s.sheet.grid, s.sheet.grid_style.as_str(), s.sheet.pin_snap, s.sheet.auto_dots, s.sheet.show_paths, s.sheet.pins_always, s.sheet.retag),
        (5.0, "linien", false, false, true, true, false)
    );
    assert_eq!(s.paths.libraries, vec!["C:/Bib/Symbols.ewl".to_string(), "D:/Zweit/Symbols.ewl".to_string()]);
    assert_eq!(
        (s.paths.forms_dir.as_str(), s.paths.company_dir.as_str(), s.paths.articles_dir.as_str(), s.paths.template_project.as_str()),
        ("C:/Bib/Formulare", "C:/Firma", "C:/Bib/Artikel", "C:/Vorlagen/V.ewf")
    );
    assert!(s.paths.catalog_manager && s.paths.standard_manager);
    assert_eq!(s.symbols.favs, vec!["ETM019".to_string(), "ETM020".to_string()]);
    // der Firmenordner gilt gleich im Kern
    assert_eq!(settings::company_dir(), PathBuf::from("C:/Firma"));
    // die neue Datei steht, ohne den Schlüssel; die alte bleibt unberührt
    let text = std::fs::read_to_string(dir.join("einstellungen.json")).unwrap();
    assert!(!text.contains("geheim"), "{text}");
    assert_eq!(std::fs::read(&ron).unwrap(), before, "app.ron wird nie verändert");
    // beim zweiten Start gilt die neue Datei, auch wenn die alte sich ändert
    std::fs::write(&ron, ron::to_string(&map.keys().map(|k| (k.clone(), "()".to_string())).collect::<std::collections::HashMap<_, _>>()).unwrap()).unwrap();
    settings::reset_for_tests();
    assert_eq!(settings::init().sheet.grid, 5.0);
    // flaches Format bis Stufe 7 (Schlüssel "app")
    let flat = r#"(libraries:["C:/Alt/Symbols.ewl"],company_dir:Some("//server/firma"),theme_mode:2,scroll_mode:Continuous,grid:2.5,pin_snap_off:true,sym_favs:["X1"],api_key:"alt-schluessel")"#;
    let mut m2 = std::collections::HashMap::new();
    m2.insert("app".to_string(), flat.to_string());
    let ron2 = dir.join("app2.ron");
    std::fs::write(&ron2, ron::to_string(&m2).unwrap()).unwrap();
    let f = settings::import_legacy(&ron2).expect("flaches Format");
    assert_eq!((f.sheet.grid, f.sheet.pin_snap, f.ui.theme_mode), (2.5, false, 2));
    assert_eq!((f.paths.libraries.len(), f.paths.company_dir.as_str(), f.symbols.favs.len()), (1, "//server/firma", 1));
}

#[test]
fn app_settings_command_works_without_a_schema() {
    let (_g, _dir) = guard("cmd");
    let mut w = Workspace::default();
    assert!(!w.doc.is_open());
    let r = exec_arg(&mut w, "app.settings", Some("raster=5;rasterform=kreuze;theme=hell;scrollen=seite;punkte=nein;anschluesse=nein"));
    assert!(r.ok, "{}", r.message);
    let s = settings::current();
    assert_eq!((s.sheet.grid, s.sheet.grid_style.as_str(), s.ui.theme_mode, s.ui.scroll.as_str(), s.sheet.auto_dots, s.sheet.pin_snap), (5.0, "kreuze", 1, "seite", false, false));
    // ohne Argument: der Stand
    let r = exec(&mut w, "app.settings");
    assert!(r.ok && r.message.contains("Raster 5 pt"), "{}", r.message);
    // Fehler werden gemeldet und ändern nichts
    for bad in ["raster=zehn", "raster=0.2", "rasterform=wellen", "theme=bunt", "unbekannt=1", "punkte=vielleicht"] {
        let r = exec_arg(&mut w, "app.settings", Some(bad));
        assert!(!r.ok, "{bad}: {}", r.message);
    }
    assert_eq!(settings::current().sheet.grid, 5.0);
    // Ordner
    let r = exec_arg(&mut w, "app.settings", Some("firma=C:/Meine Firma;bibliothek=C:/Bib/Symbols.ewl"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(settings::company_dir(), PathBuf::from("C:/Meine Firma"));
    assert_eq!(settings::current().paths.libraries, vec!["C:/Bib/Symbols.ewl".to_string()]);
    let r = exec_arg(&mut w, "app.settings", Some("firma="));
    assert!(r.ok);
    assert_ne!(settings::company_dir(), PathBuf::from("C:/Meine Firma"), "leer = wieder der Standardordner");
}

#[test]
fn grid_width_from_the_settings_rules_the_snapping() {
    let (_g, _dir) = guard("grid");
    let proj = work_copy("settings-grid");
    let mut w = Workspace::open_ewf(proj.path());
    assert!(exec(&mut w, "tool.line").ok);
    assert!(exec(&mut w, "view.track").ok, "Fang-Spur aus: nur das Raster zählt");
    let zero = w.doc.session.as_ref().unwrap().doc(102).unwrap().header().zero;
    let pure = |p: [f64; 2], g: f64| [zero[0] + ((p[0] - zero[0]) / g).round() * g, zero[1] + ((p[1] - zero[1]) / g).round() * g];
    // eine Stelle, an der nichts ausser dem Raster fängt (Anschlüsse und Leitungsenden liegen weit weg)
    let mut spot = None;
    'scan: for ix in 0..40 {
        for iy in 0..30 {
            let raw = [103.0 + ix as f64 * 37.0, 53.0 + iy as f64 * 41.0];
            if w.input(ev("move", 102, raw[0], raw[1])).snap == Some(pure(raw, 10.0)) {
                settings::update(&serde_json::json!({ "sheet": { "grid": 25.0 } })).unwrap();
                let s25 = w.input(ev("move", 102, raw[0], raw[1])).snap;
                settings::update(&serde_json::json!({ "sheet": { "grid": 0.0 } })).unwrap();
                if s25 == Some(pure(raw, 25.0)) && pure(raw, 25.0) != pure(raw, 10.0) {
                    spot = Some(raw);
                    break 'scan;
                }
            }
        }
    }
    let raw = spot.expect("freie Stelle auf dem Blatt");
    // Vorgabe: das Raster des Blatts (10)
    assert_eq!(w.input(ev("move", 102, raw[0], raw[1])).snap, Some(pure(raw, 10.0)));
    // gewählte Rasterweite
    settings::update(&serde_json::json!({ "sheet": { "grid": 25.0 } })).unwrap();
    assert_eq!(w.input(ev("move", 102, raw[0], raw[1])).snap, Some(pure(raw, 25.0)));
    // und die Leitung folgt ihr
    w.input(ev("down", 102, raw[0], raw[1]));
    let r = w.input(ev("down", 102, raw[0] + 200.0, raw[1]));
    assert!(r.committed.is_some());
    let line = w.doc.session.as_ref().unwrap().doc(102).unwrap().objects.iter().rev().find(|o| o.raw_kind() == "Line").and_then(|o| o.raw_nums("line")).unwrap();
    assert_eq!([line[0], line[1]], pure(raw, 25.0));
    // zurück auf das Raster des Blatts
    settings::update(&serde_json::json!({ "sheet": { "grid": 0.0 } })).unwrap();
    assert_eq!(w.input(ev("move", 102, raw[0], raw[1])).snap, Some(pure(raw, 10.0)));
}

#[test]
fn snapping_to_device_pins_can_be_switched_off() {
    let (_g, _dir) = guard("pins");
    let proj = work_copy("settings-pins");
    let mut w = Workspace::open_ewf(proj.path());
    assert!(exec(&mut w, "tool.line").ok);
    assert!(exec(&mut w, "view.track").ok);
    let pins: Vec<[f64; 2]> =
        w.doc.session.as_ref().unwrap().doc(102).unwrap().objects.iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]])).collect();
    assert!(!pins.is_empty());
    // ein Raster, das nicht auf den Anschlüssen liegt (7 pt), damit „aus“ etwas anderes ergibt als der Anschluss
    settings::update(&serde_json::json!({ "sheet": { "grid": 7.0 } })).unwrap();
    // ein Anschluss, an dem nur der Anschluss selbst fängt (kein Leitungsende, kein Punkt darauf)
    let mut found = None;
    for p in pins {
        let raw = [p[0] + 2.5, p[1] + 2.5];
        settings::update(&serde_json::json!({ "sheet": { "pin_snap": true } })).unwrap();
        let on = w.input(ev("move", 102, raw[0], raw[1])).snap;
        settings::update(&serde_json::json!({ "sheet": { "pin_snap": false } })).unwrap();
        let off = w.input(ev("move", 102, raw[0], raw[1])).snap;
        if on == Some(p) && off != on {
            found = Some((p, raw, off));
            break;
        }
    }
    let (p, raw, off) = found.expect("ein Anschluss, der nur als Anschluss fängt");
    assert_ne!(off, Some(p), "aus: der Zeiger rastet nicht mehr am Anschluss ein");
    settings::update(&serde_json::json!({ "sheet": { "pin_snap": true } })).unwrap();
    assert_eq!(w.input(ev("move", 102, raw[0], raw[1])).snap, Some(p));
}

#[test]
fn pasted_devices_keep_their_tag_when_new_tags_are_switched_off() {
    let (_g, _dir) = guard("retag");
    let proj = work_copy_a3("settings-retag");
    let mut w = Workspace::open_ewf(proj.path());
    // ein Gerät unter dem Zeiger wählen und kopieren
    let items = w.doc.page_items(12);
    let p = items.iter().find_map(|it| match (&it.prim, it.obj) {
        (kxewf::draw::Prim::Path { pts, closed: true, .. }, Some(o)) if w.doc.session.as_ref().unwrap().model(12).unwrap().device_of(o).is_some() && !pts.is_empty() => Some(pts[0]),
        _ => None,
    });
    let p = p.expect("ein Gerät");
    let tags_of = |w: &Workspace| -> Vec<String> { w.doc.session.as_ref().unwrap().doc(12).unwrap().objects.iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).collect() };
    let paste = |w: &mut Workspace, retag: bool| -> (String, Vec<String>, Vec<String>) {
        settings::update(&serde_json::json!({ "sheet": { "retag": retag } })).unwrap();
        w.input(ev("down", 12, p[0], p[1]));
        w.input(ev("up", 12, p[0], p[1]));
        assert!(exec(w, "edit.copy").ok);
        let before = tags_of(w);
        let r = exec_arg(w, "edit.paste", Some("seite=12;x=900;y=60"));
        assert!(r.ok, "{}", r.message);
        (r.message, before, tags_of(w))
    };
    let (m, before, after) = paste(&mut w, true);
    assert!(m.contains("neuem Kennzeichen"), "{m}");
    assert!(after.len() > before.len());
    let (m, before, after) = paste(&mut w, false);
    assert!(!m.contains("neuem Kennzeichen"), "{m}");
    // die Kopie trägt das Kennzeichen des Originals
    let added: Vec<&String> = after.iter().filter(|t| before.iter().filter(|b| b == t).count() < after.iter().filter(|a| a == t).count()).collect();
    assert!(!added.is_empty(), "{after:?}");
}

/// Zwei Leitungen als T: die zweite endet in der Mitte der ersten. Ergebnis: Zahl der neuen Verbindungspunkte.
fn t_junction(tag: &str) -> usize {
    let proj = work_copy(tag);
    let mut w = Workspace::open_ewf(proj.path());
    let p0 = count_kind(&w, 102, "Point");
    assert!(exec(&mut w, "tool.line").ok);
    w.input(ev("down", 102, 120.0, 80.0));
    assert!(w.input(ev("down", 102, 200.0, 80.0)).committed.is_some());
    w.input(ev("cancel", 102, 0.0, 0.0));
    w.input(ev("down", 102, 160.0, 130.0));
    assert!(w.input(ev("down", 102, 160.0, 80.0)).committed.is_some());
    w.input(ev("cancel", 102, 0.0, 0.0));
    count_kind(&w, 102, "Point") - p0
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("settings-{tag}"))
}

#[test]
fn junction_dots_are_set_automatically_unless_switched_off() {
    let (_g, _dir) = guard("dots");
    assert_eq!(t_junction("settings-dots-on"), 1, "Vorgabe: ein Verbindungspunkt am T");
    settings::update(&serde_json::json!({ "sheet": { "auto_dots": false } })).unwrap();
    assert_eq!(t_junction("settings-dots-off"), 0, "ausgeschaltet: kein Punkt");
}

#[test]
fn folders_and_catalog_follow_the_settings() {
    let (_g, dir) = guard("dirs");
    let firma = dir.join("Firma");
    settings::update(&serde_json::json!({ "paths": { "company_dir": firma.display().to_string() } })).unwrap();
    assert_eq!(settings::company_dir(), firma);
    assert_eq!(settings::catalog_dir(), firma.join("Katalog"));
    assert_eq!(settings::media_dir(), firma);
    let own = dir.join("EigenerKatalog");
    settings::update(&serde_json::json!({ "paths": { "catalog_dir": own.display().to_string(), "media_dir": own.display().to_string() } })).unwrap();
    assert_eq!(settings::catalog_dir(), own);
    assert_eq!(settings::media_dir(), own);
    assert_eq!(kxcore::principle::catalog_dir(), own, "der Katalogbefehl nimmt den gewählten Ordner");
}

#[test]
fn crosshair_defaults_to_small_and_is_checked() {
    let (_g, _dir) = guard("crosshair");
    assert_eq!(settings::current().sheet.crosshair, "klein");
    let s = settings::update(&serde_json::json!({ "sheet": { "crosshair": "ganz" } })).unwrap();
    assert_eq!(s.sheet.crosshair, "ganz");
    let s = settings::update(&serde_json::json!({ "sheet": { "crosshair": "aus" } })).unwrap();
    assert_eq!(s.sheet.crosshair, "aus");
    // Unsinn fällt auf die Vorgabe zurück
    let s = settings::update(&serde_json::json!({ "sheet": { "crosshair": "riesig" } })).unwrap();
    assert_eq!(s.sheet.crosshair, "klein");
    // Befehl: `fadenkreuz=ganz`
    let r = exec_arg(&mut Workspace::default(), "app.settings", Some("fadenkreuz=ganz"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(settings::current().sheet.crosshair, "ganz");
    assert!(!exec_arg(&mut Workspace::default(), "app.settings", Some("fadenkreuz=gross")).ok);
}

#[test]
fn snap_radius_and_local_grid_have_defaults_and_limits() {
    let (_g, _dir) = guard("snapradius");
    let s = settings::current();
    assert_eq!(s.sheet.snap_radius_px, 10.0);
    assert!(s.sheet.local_grid);
    assert_eq!(settings::snap_radius_px(), 10.0);
    let s = settings::update(&serde_json::json!({ "sheet": { "snap_radius_px": 14.0, "local_grid": false } })).unwrap();
    assert_eq!((s.sheet.snap_radius_px, s.sheet.local_grid), (14.0, false));
    // ausserhalb von 4 bis 30 wird begrenzt
    assert_eq!(settings::update(&serde_json::json!({ "sheet": { "snap_radius_px": 1.0 } })).unwrap().sheet.snap_radius_px, 4.0);
    assert_eq!(settings::update(&serde_json::json!({ "sheet": { "snap_radius_px": 99.0 } })).unwrap().sheet.snap_radius_px, 30.0);
    // Befehl: `fangradius=8;rasterfleck=ja`
    let r = exec_arg(&mut Workspace::default(), "app.settings", Some("fangradius=8;rasterfleck=ja"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(settings::snap_radius_px(), 8.0);
    assert!(settings::current().sheet.local_grid);
    assert!(!exec_arg(&mut Workspace::default(), "app.settings", Some("fangradius=3")).ok);
    assert!(!exec_arg(&mut Workspace::default(), "app.settings", Some("fangradius=viel")).ok);
}

/// Ein Verbindungspunkt mitten auf einer Leitung von Blatt `page`: (Punkt, Objekt der Leitung, Objekt des Punkts).
fn dot_on_wire(w: &Workspace, page: i64) -> Option<([f64; 2], usize, usize)> {
    let doc = w.doc.session.as_ref()?.doc(page)?;
    for (pi, o) in doc.objects.iter().enumerate().filter(|(_, o)| o.raw_kind() == "Point") {
        let Some(p) = o.raw_nums("pt").filter(|v| v.len() >= 2) else { continue };
        for (li, l) in doc.objects.iter().enumerate().filter(|(_, o)| o.raw_kind() == "Line") {
            let Some(v) = l.raw_nums("line").filter(|v| v.len() >= 4) else { continue };
            // waagrecht, Punkt im Inneren, mindestens 30 pt von beiden Enden
            if (v[1] - v[3]).abs() < 1e-6 && (p[1] - v[1]).abs() < 1e-6 && p[0] > v[0].min(v[2]) + 30.0 && p[0] < v[0].max(v[2]) - 30.0 {
                return Some(([p[0], p[1]], li, pi));
            }
        }
    }
    None
}

/// Aufziehrahmen um einen Punkt auf einer Leitung: die Leitung läuft durch den Rahmen, gewählt wird nur der Punkt, in beiden
/// Richtungen. Erst mit „kreuzend“ wählt der Rahmen von rechts nach links auch die berührte Leitung (wie AutoCAD).
#[test]
fn rubber_band_around_a_dot_leaves_the_wire_alone() {
    let (_g, _dir) = guard("rubber");
    let proj = work_copy("settings-rubber");
    let mut w = Workspace::open_ewf(proj.path());
    let (page, (p, wire, dot)) = [101, 102, 103, 104, 105].into_iter().find_map(|pg| dot_on_wire(&w, pg).map(|d| (pg, d))).expect("ein Punkt auf einer Leitung im Beispiel");
    let band = |w: &mut Workspace, from: f64, to: f64| {
        w.input(ev("down", page, p[0] + from, p[1] - 8.0));
        w.input(ev("move", page, p[0] + to, p[1] + 8.0));
        w.input(ev("up", page, p[0] + to, p[1] + 8.0));
        w.sel()
    };
    for (from, to) in [(-8.0, 8.0), (8.0, -8.0)] {
        let sel = band(&mut w, from, to);
        assert!(sel.contains(&dot), "der Punkt ist gewählt ({from} → {to}): {sel:?}");
        assert!(!sel.contains(&wire), "die Leitung durch den Rahmen nicht ({from} → {to})");
    }
    assert!(exec_arg(&mut w, "app.settings", Some("kreuzend=ja")).ok);
    let sel = band(&mut w, 8.0, -8.0);
    assert!(sel.contains(&wire) && sel.contains(&dot), "kreuzend: von rechts nach links auch die berührte Leitung");
    let sel = band(&mut w, -8.0, 8.0);
    assert!(!sel.contains(&wire), "von links nach rechts bleibt es beim Umschlossenen");
}

/// Zwei Threads mit eigenen Einstellungen sehen nur ihre; danach gilt wieder der Stand davor (auch der Firmenordner).
#[test]
fn settings_here_belong_to_one_thread_and_end_with_the_mark() {
    let t = kxtest::Temp::new("einst-hier");
    let firma = t.join("Firma");
    let before = kxcore::projdata::company_dir();
    let both = std::sync::Arc::new(std::sync::Barrier::new(2));
    let run = |grid: f64| {
        let (firma, both) = (firma.clone(), both.clone());
        std::thread::spawn(move || {
            let _e = SettingsHere::enter();
            assert_eq!(settings::current(), Settings::default(), "beginnt mit den Vorgaben");
            assert_eq!(settings::settings_file(), None, "ohne Datei, nie die des Nutzers");
            settings::update(&serde_json::json!({ "sheet": { "grid": grid }, "paths": { "company_dir": firma.display().to_string() } })).unwrap();
            both.wait(); // beide haben geändert
            assert_eq!(settings::with(|s| s.sheet.grid), grid, "der andere Thread ändert nicht mit");
            assert_eq!(kxcore::projdata::company_dir(), firma);
        })
    };
    let (a, b) = (run(5.0), run(25.0));
    a.join().unwrap();
    b.join().unwrap();
    assert_eq!(settings::with(|s| s.sheet.grid), Settings::default().sheet.grid, "ausserhalb gilt nichts davon");
    {
        let _e = SettingsHere::enter();
        settings::update(&serde_json::json!({ "paths": { "company_dir": firma.display().to_string() } })).unwrap();
        assert_eq!(kxcore::projdata::company_dir(), firma);
    }
    assert_eq!(kxcore::projdata::company_dir(), before, "nach der Marke wieder der vorige Firmenordner");
}

/// Was das Programm selbst mitschreibt (Zähler benutzter Symbole, Fang-Wahl), lässt den eigenen Firmenordner des Threads
/// stehen; ein Update der Einstellungen wendet deren Firmenordner wieder an.
#[test]
fn what_the_program_records_keeps_the_company_folder_of_the_thread() {
    let (_g, dir) = guard("firma-bleibt");
    let own = dir.join("eigene Firma");
    let _firma = kxcore::projdata::CompanyDirHere::enter(&own);
    settings::record(&serde_json::json!({ "sheet": { "track": false } })).unwrap();
    assert_eq!(settings::company_dir(), own);
    assert!(!settings::current().sheet.track, "der Wert ist gesetzt");
    settings::update(&serde_json::json!({ "sheet": { "grid": 5.0 } })).unwrap();
    assert_ne!(settings::company_dir(), own, "ein Update wendet den Firmenordner der Einstellungen an");
}
