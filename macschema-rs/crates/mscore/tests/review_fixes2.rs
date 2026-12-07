//! Tests der Korrekturen aus dem zweiten Review (Kern): Panik im Auftrag, Sidecar im Rückgängig, Datenschutz der
//! Artikelliste, Kurzschluss, Pfeiltasten-Zeitfenster, Verweisverlauf, Speichern unter, CSV-Formeln, Agenten.
//! Arbeitet nur mit Kopien des Beispielprojekts.

use mscore::{exec, exec_arg, InputEv, Workspace};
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
    let dir = std::env::temp_dir().join(format!("mscore-rf2-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    dst
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mscore-rf2-t-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ev(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

fn count(w: &Workspace, page: i64) -> usize {
    w.session.as_ref().unwrap().doc(page).unwrap().objects.len()
}

fn bytes(w: &mut Workspace, page: i64) -> Vec<u8> {
    w.page_bytes(page).0
}

/// Ein Punkt auf einem wählbaren Gerät (geschlossener Pfad mit Objekt) von Blatt `page`.
fn device_point(w: &mut Workspace, page: i64) -> [f64; 2] {
    use msformat::draw::Prim;
    let items = w.page_items(page);
    let ok = w.selectable(page);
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
    assert!(!w.selection.is_empty());
    p
}

// ================================================================== 1. Panik im Auftrag

#[test]
fn a_panic_in_a_job_is_caught_and_the_open_step_is_rolled_back() {
    let mut w = Workspace::open(&work_copy("panic"));
    let n0 = count(&w, 12);
    let before = bytes(&mut w, 12);
    // zuerst ein ganz normaler, abgeschlossener Schritt: er bleibt
    exec(&mut w, "tool.line");
    w.input(ev("down", 12, 300.0, 300.0));
    w.input(ev("down", 12, 360.0, 300.0));
    w.input(ev("cancel", 12, 0.0, 0.0));
    let n1 = count(&w, 12);
    assert!(n1 > n0);
    let with_line = bytes(&mut w, 12);
    assert!(w.flags().can_undo);
    // dann ein Auftrag, der nach dem Checkpoint etwas ändert und mitten drin abstürzt
    let r: Result<(), String> = w.run_guarded(|c| {
        c.checkpoint();
        c.session.as_mut().unwrap().delete_objects_slots(12, &[3]);
        panic!("Prüfstand-Absturz");
    });
    let msg = r.unwrap_err();
    assert!(msg.contains("Prüfstand-Absturz") && msg.contains("zurückgenommen"), "{msg}");
    assert_eq!(count(&w, 12), n1, "der halbfertige Schritt ist zurückgenommen");
    assert_eq!(bytes(&mut w, 12), with_line, "Blatt neu gezeichnet und wie vorher");
    // der Verlauf ist heil: ein Rückgängig nimmt die Linie weg, nicht einen halben Schritt
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w, 12), n0);
    assert_eq!(bytes(&mut w, 12), before);
    // ein Auftrag ohne Panik liefert sein Ergebnis
    assert_eq!(w.run_guarded(|c| c.info().pages.len()).unwrap(), 13);
    // Panik ohne Schritt: nichts zurückgenommen, die Meldung sagt es
    let msg = w.run_guarded(|_| -> () { panic!("nur so") }).unwrap_err();
    assert!(msg.contains("nur so") && !msg.contains("zurückgenommen"), "{msg}");
    // die Wiederholen-Liste eines abgebrochenen Schritts kommt zurück
    assert!(w.flags().can_redo);
    let r = w.run_guarded(|c| {
        c.checkpoint();
        panic!("noch einmal");
    });
    assert!(r.is_err());
    assert!(w.flags().can_redo, "die Wiederholen-Liste bleibt");
}

// ================================================================== 2. Sidecar im Rückgängig

#[test]
fn locks_sheet_kinds_and_plant_names_follow_undo_and_redo() {
    let orig = work_copy("side");
    let mut w = Workspace::open(&orig);
    select_device(&mut w, 12);
    assert!(exec(&mut w, "mod.protect").ok);
    let n = w.locked_set(12).len();
    assert!(n > 0);
    let locks_file = msproject::locks::locks_path(&orig);
    assert!(locks_file.is_file());
    // Blatt mit Sperren verschieben: die Sperren wandern mit, Rückgängig bringt sie zurück
    w.page_move(12, 90).unwrap();
    assert_eq!(w.locked_set(90).len(), n);
    assert!(w.locked_set(12).is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(w.locked_set(12).len(), n, "die Sperren stehen wieder am alten Blatt");
    assert!(w.locked_set(90).is_empty());
    let on_disk = std::fs::read_to_string(&locks_file).unwrap();
    assert!(on_disk.contains("\"12\"") && !on_disk.contains("\"90\""), "{on_disk}");
    // Wiederholen: wieder am neuen Blatt
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(w.locked_set(90).len(), n);
    assert!(w.locked_set(12).is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    // Blatt entfernen: die Sperren fallen weg, Rückgängig bringt sie zurück
    w.page_remove(12).unwrap();
    assert!(w.locked_set(12).is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(w.locked_set(12).len(), n);
    assert!(locks_file.is_file(), "die Datei der Sperren ist wieder da");
    // gewählte Blattart wandert mit dem Blatt und kommt mit Rückgängig zurück
    w.sheet_kind_set(12, "prinzip").unwrap();
    assert_eq!(w.kp.as_ref().unwrap().sheet_kinds.get(&12).map(|k| format!("{k:?}")), Some("Principle".into()));
    w.page_move(12, 91).unwrap();
    assert!(!w.kp.as_ref().unwrap().sheet_kinds.contains_key(&12));
    assert!(w.kp.as_ref().unwrap().sheet_kinds.contains_key(&91));
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(w.kp.as_ref().unwrap().sheet_kinds.contains_key(&12), "Blattart wieder am alten Blatt");
    assert!(!w.kp.as_ref().unwrap().sheet_kinds.contains_key(&91));
    // Anlagenbezeichnung einer neuen Anlage: Rückgängig nimmt sie mit weg
    let form = w.forms().first().expect("ein Formular").path.clone();
    let r = w.plant_new(mscore::structure::PlantNew { anl: "ZZ9".into(), ort: String::new(), name: "Testanlage".into(), first: 700, titles: vec!["Blatt A".into()], form }).unwrap();
    assert!(!r.pages.is_empty());
    assert_eq!(w.kp.as_ref().unwrap().anlagen.get("ZZ9").map(String::as_str), Some("Testanlage"));
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(!w.kp.as_ref().unwrap().anlagen.contains_key("ZZ9"), "die Bezeichnung ist mit der Anlage weg");
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(w.kp.as_ref().unwrap().anlagen.get("ZZ9").map(String::as_str), Some("Testanlage"));
}

// ================================================================== 3. Daten nicht ohne Prüfung überschreiben

fn art(typ: &str, price: &str) -> mscore::articles::ArtRow {
    mscore::articles::ArtRow { typ: typ.into(), price: price.into(), ..Default::default() }
}

#[test]
fn an_unreadable_company_list_is_never_replaced_and_the_backup_is_kept_per_day() {
    use mscore::articles::{article_import, article_list, article_save};
    let dir = temp("art-guard");
    let file = dir.join("schemagpt-preise.csv");
    article_save(Some(&dir), &[art("A1", "1"), art("A2", "2")]).unwrap();
    article_save(Some(&dir), &[art("A1", "1"), art("A2", "2"), art("A3", "3")]).unwrap();
    let bak = dir.join("schemagpt-preise.csv.bak");
    let first_bak = std::fs::read(&bak).unwrap();
    assert!(String::from_utf8_lossy(&first_bak).contains("A2") && !String::from_utf8_lossy(&first_bak).contains("A3"));
    // noch ein Speichern am selben Tag: die Sicherung vom Tagesbeginn bleibt
    article_save(Some(&dir), &[art("A1", "1"), art("A2", "2"), art("A3", "3"), art("A4", "4")]).unwrap();
    assert_eq!(std::fs::read(&bak).unwrap(), first_bak, "die Sicherung wird am selben Tag nicht überschrieben");
    assert!(!dir.join("schemagpt-preise.csv.tmp~").exists(), "keine Zwischendatei bleibt liegen");
    // die Liste ist kaputt (keine Typ-Spalte): nichts wird überschrieben, alles meldet es
    let broken = "Name;Wert\r\nx;1\r\n";
    std::fs::write(&file, broken).unwrap();
    let l = article_list(Some(&dir));
    assert!(l.rows.is_empty() && l.error.as_deref().unwrap_or("").contains("nicht lesbar"), "{:?}", l.error);
    let err = article_save(Some(&dir), &[art("B1", "1")]).unwrap_err();
    assert!(err.contains("nicht lesbar"), "{err}");
    let good = dir.join("preise.csv");
    std::fs::write(&good, "Typ;Preis\r\nZ1;5\r\n").unwrap();
    assert!(article_import(Some(&dir), &good).unwrap_err().contains("nicht lesbar"));
    assert!(mscore::articles::article_export(Some(&dir), &dir.join("aus.csv")).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), broken, "die Datei ist unverändert");
}

#[test]
fn template_target_is_checked_with_its_extension_and_macro_names_are_safe() {
    let mut w = Workspace::open(&work_copy("names"));
    // Blattvorlage: ohne Endung angegeben, die Datei mit `.ewd` gibt es schon: nicht überschreiben
    let dir = temp("tmpl");
    let target = dir.join("Vorlage");
    let r = exec_arg(&mut w, "sheet.template", Some(target.to_str().unwrap()));
    assert!(r.ok, "{}", r.message);
    let file = dir.join("Vorlage.ewd");
    assert!(file.is_file());
    std::fs::write(&file, "Platzhalter").unwrap();
    let r = exec_arg(&mut w, "sheet.template", Some(target.to_str().unwrap()));
    assert!(!r.ok && r.message.contains("schon"), "{}", r.message);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "Platzhalter");
    // Makros: Windows-Gerätenamen werden abgewiesen
    let macros = dir.join("Makros");
    w.sel_page = 12;
    w.set_sel(vec![154]);
    for bad in ["CON", "con", "PRN", "AUX", "NUL", "COM1", "lpt9", "Nul.txt", "Name."] {
        let r = mscore::macros::macro_save(&mut w, "makro", bad, Some(&macros), None);
        assert!(!r.ok, "{bad:?} muss abgelehnt werden");
    }
    assert!(!macros.join("CON.ewd").exists());
    for good in ["COM", "COM0", "Console", "LPT10", "Mein Makro"] {
        w.set_sel(vec![154]);
        let r = mscore::macros::macro_save(&mut w, "makro", good, Some(&macros), None);
        assert!(r.ok, "{good:?}: {}", r.message);
    }
    // ein gleichnamiges Makro wird nur mit ueberschreiben=ja ersetzt
    let f = macros.join("Mein Makro.ewd");
    std::fs::write(&f, "alt").unwrap();
    w.set_sel(vec![154]);
    let r = mscore::macros::macro_save(&mut w, "makro", "Mein Makro", Some(&macros), None);
    assert!(!r.ok && r.message.contains("ueberschreiben=ja"), "{}", r.message);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "alt");
    let r = exec_arg(&mut w, "insert.macro.save", Some(&format!("name=Mein Makro;art=makro;ordner={}", macros.display())));
    assert!(!r.ok);
    let r = exec_arg(&mut w, "insert.macro.save", Some(&format!("name=Mein Makro;art=makro;ueberschreiben=ja;ordner={}", macros.display())));
    assert!(r.ok, "{}", r.message);
    assert_ne!(std::fs::read(&f).unwrap(), b"alt");
}

// ================================================================== 9. CSV: Zellen, die Excel als Formel liest

fn assert_no_formula_cells(text: &str, what: &str) -> usize {
    let mut guarded = 0;
    for line in text.lines() {
        for c in line.split(';') {
            let c = c.trim_matches('"').trim_start_matches('\u{feff}');
            guarded += c.starts_with("'-") as usize;
            assert!(!c.starts_with(['=', '+', '@']) && (!c.starts_with('-') || c.replace(',', ".").parse::<f64>().is_ok()), "{what}: Zelle {c:?} wäre eine Formel");
        }
    }
    guarded
}

#[test]
fn csv_cells_that_excel_would_read_as_formulas_are_protected_and_come_back_unchanged() {
    use msformat::pricelist::{guard_cell, parse, to_csv, unguard_cell, Row};
    assert_eq!(guard_cell("-K1"), "'-K1");
    assert_eq!(guard_cell("=H12"), "'=H12");
    assert_eq!(guard_cell("+41 79"), "'+41 79");
    assert_eq!(guard_cell("@SUM(A1)"), "'@SUM(A1)");
    assert_eq!(guard_cell("-5.00"), "-5.00", "reine Zahlen bleiben");
    assert_eq!(guard_cell("K1"), "K1");
    assert_eq!(unguard_cell("'-K1"), "-K1");
    assert_eq!(unguard_cell("'Hallo"), "'Hallo", "ein gewöhnlicher Apostroph bleibt");
    let rows = vec![
        Row { typ: "-K1".into(), price: "12.50".into(), supplier: "=cmd|calc!A0".into(), etim: "EC000042".into(), name: "@Name".into(), maker: "+Maker".into(), note: "-".into() },
        Row { typ: "GV2".into(), price: "-3".into(), ..Default::default() },
    ];
    let csv = to_csv(&rows);
    assert_no_formula_cells(&csv, "Artikelliste");
    assert!(csv.contains("'-K1") && csv.contains("'=cmd"), "{csv}");
    // zurück: dieselben Zeilen
    let back = parse(csv.trim_start_matches('\u{feff}')).unwrap();
    assert_eq!(back.len(), 2);
    assert_eq!(back[0].typ, "-K1");
    assert_eq!(back[0].supplier, rows[0].supplier);
    assert_eq!((back[0].name.as_str(), back[0].maker.as_str(), back[0].note.as_str()), ("@Name", "+Maker", "-"));
    assert_eq!(back[1].price, "-3.00");
    // Auswertungen und E/A-Liste: keine Zelle beginnt mit = + - @ (ausser Zahlen)
    let mut w = Workspace::open(&work_copy("csv-formula"));
    let src = mscore::articles::ArtSources { company_dir: Some(temp("csv-formula-firma")), ..Default::default() };
    let out = temp("csv-formula-aus");
    let mut guarded = 0;
    for k in mscore::evaluations::eval_kinds() {
        let f = out.join(format!("{}.csv", k.id));
        w.eval_export_csv(k.id, &f, &src).unwrap();
        guarded += assert_no_formula_cells(&std::fs::read_to_string(&f).unwrap(), k.id);
    }
    assert!(guarded > 0, "die Kennzeichen mit „-“ sind geschützt");
    let io = out.join("io.csv");
    w.io_export(&io).unwrap();
    assert_no_formula_cells(&std::fs::read_to_string(&io).unwrap(), "E/A-Liste");
}

// ================================================================== 4. Kurzschluss in der Simulation

#[test]
fn a_closed_contact_between_a_phase_and_a_return_is_a_short_circuit_and_no_coil_pulls_in() {
    use msformat::session::nets::Potentials;
    use msformat::session::sim::{simulate, SimState};
    use std::collections::BTreeSet;
    let id = msformat::devices::placement_id;
    let mut pot = Potentials::default();
    // zwei Potentiale auf Blatt 1: Netz 0 = L+, Netz 1 = 0V
    pot.of_net.insert((1, 0), 0);
    pot.of_net.insert((1, 1), 1);
    pot.names.insert(0, BTreeSet::from(["L+".to_string()]));
    pot.names.insert(1, BTreeSet::from(["0V".to_string()]));
    // Schliesser -S1 (Taster) zwischen den beiden Netzen
    pot.kinds.insert(id(10), "SKon_T".into());
    pot.sym_names.insert(id(10), "Schliesser".into());
    pot.sym_pins.insert(id(10), vec![(1, 0, "13".into()), (1, 1, "14".into())]);
    // Spule -K1 zwischen L+ und 0V
    pot.kinds.insert(id(20), "SKon_K".into());
    pot.sym_names.insert(id(20), "Spule".into());
    pot.sym_pins.insert(id(20), vec![(1, 0, "A1".into()), (1, 1, "A2".into())]);
    // Spule -K2 mit beiden Anschlüssen am selben Netz (L+)
    pot.kinds.insert(id(30), "SKon_K".into());
    pot.sym_names.insert(id(30), "Spule".into());
    pot.sym_pins.insert(id(30), vec![(1, 0, "A1".into()), (1, 0, "A2".into())]);

    // Taster offen: kein Kurzschluss, -K1 zieht an, -K2 (beide Seiten am selben Netz) nicht
    let r = simulate(&pot, &SimState::default());
    assert!(r.shorts.is_empty());
    assert!(r.energized.contains(&id(20)) && !r.energized.contains(&id(30)), "{:?}", r.energized);
    // Taster betätigt: L+ und 0V sind verbunden
    let mut st = SimState::default();
    st.actuated.insert(id(10));
    let r = simulate(&pot, &st);
    assert_eq!(r.shorts.len(), 1, "{:?}", r.shorts);
    let s = &r.shorts[0];
    assert_eq!(s.potentials, vec!["0V".to_string(), "L+".to_string()]);
    assert_eq!(s.contacts, vec![(id(10), "13".to_string(), "14".to_string())]);
    assert!(!r.energized.contains(&id(20)) && !r.energized.contains(&id(30)), "im Kurzschluss zieht keine Spule an: {:?}", r.energized);
    assert!(r.stable);
}

#[test]
fn the_simulation_view_lists_short_circuits_of_the_schema_with_wires_and_a_message() {
    let mut w = Workspace::open(&work_copy("short"));
    w.sim_set(true).unwrap();
    assert!(w.sim_view().unwrap().shorts.is_empty(), "das Beispiel ist im Ruhezustand kurzschlussfrei");
    // jedes Schaltglied einmal von Hand umschalten: wo daraus ein Kurzschluss wird, muss die Ansicht ihn zeigen
    let mut syms: Vec<(i64, kxmodel::PlacementId)> = Vec::new();
    for p in [10i64, 11, 12, 13, 15] {
        let doc = w.session.as_ref().unwrap().doc(p).unwrap();
        for (a, b) in doc.groups() {
            if let Some(id) = doc.objects[a..=b].iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")) {
                syms.push((p, msformat::devices::placement_id(id)));
            }
        }
    }
    let mut found = None;
    for (p, id) in syms {
        w.sim_operate(id, p, true).unwrap();
        let v = w.sim_view().unwrap();
        if let Some(sh) = v.shorts.first() {
            found = Some(sh.clone());
            break;
        }
        w.sim_operate(id, p, true).unwrap();
    }
    if let Some(sh) = found {
        assert!(sh.potentials.len() >= 2 && sh.message.starts_with("Kurzschluss zwischen "), "{}", sh.message);
        assert!(!sh.pages.is_empty() && sh.pages.iter().all(|p| !p.objs.is_empty()));
    } else {
        eprintln!("im Beispielprojekt ergibt kein einzelnes erzwungenes Schaltglied einen Kurzschluss: nur die Rechnung ist geprüft");
    }
}

// ================================================================== 5. Pfeiltasten: Zeitfenster

#[test]
fn held_arrow_keys_are_one_undo_step_only_within_the_time_window() {
    let mut w = Workspace::open(&work_copy("nudge"));
    let before = bytes(&mut w, 12);
    select_device(&mut w, 12);
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0")).ok);
    let one = bytes(&mut w, 12);
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0")).ok);
    let two = bytes(&mut w, 12);
    assert_ne!(one, two);
    // rasch hintereinander: ein Schritt
    // nach einer Pause: ein neuer Schritt
    w.age_nudge(std::time::Duration::from_millis(900));
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0")).ok);
    let three = bytes(&mut w, 12);
    assert_ne!(two, three);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 12), two, "nach der Pause ist es ein eigener Schritt");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w, 12), before, "die beiden raschen Schritte sind einer");
    assert!(!w.flags().can_undo);
}

// ================================================================== 6. Verweisverlauf

#[test]
fn history_entries_are_checked_before_they_are_taken_and_stale_selections_drop() {
    let mut w = Workspace::open(&work_copy("nav"));
    let d = w.session.as_ref().unwrap().doc(10).unwrap();
    let obj = d.objects.iter().position(|o| o.raw_kind() == "sLge" && o.text().as_deref() == Some("/11.1")).expect("Verweis auf Blatt 10");
    w.sel_page = 10;
    w.set_sel(vec![obj]);
    assert!(exec(&mut w, "xlink.follow").ok);
    assert_eq!(w.sel_page, 11);
    assert_eq!(w.nav_depth(), (1, 0));
    // das Ausgangsblatt verschwindet: Zurück sagt es, der Verlauf bleibt heil und „vor“ bekommt keine Leiche
    w.page_remove(10).unwrap();
    let r = exec(&mut w, "nav.back");
    assert!(!r.ok && r.message.contains("nicht mehr"), "{}", r.message);
    assert_eq!(w.nav_depth(), (0, 0), "der tote Eintrag ist weg, nichts wurde nach vorn gelegt");
    assert!(exec(&mut w, "edit.undo").ok, "Blatt 10 ist wieder da");

    // Nummern nach Löschen: die Auswahl im Verlauf zeigt nur auf Objekte der gleichen Art
    let mut w = Workspace::open(&work_copy("nav2"));
    w.sel_page = 10;
    w.set_sel(vec![obj]);
    assert!(exec(&mut w, "xlink.follow").ok);
    // alle Objekte vor dem gemerkten löschen: seine Nummer zeigt nun auf etwas anderes oder ins Leere
    w.checkpoint();
    let n_before = w.session.as_ref().unwrap().doc(10).unwrap().objects.len();
    let victims: Vec<usize> = (0..obj).filter(|i| !w.session.as_ref().unwrap().doc(10).unwrap().objects[*i].is_locked()).take(3).collect();
    w.session.as_mut().unwrap().delete_objects_slots(10, &victims);
    assert!(w.session.as_ref().unwrap().doc(10).unwrap().objects.len() < n_before);
    assert!(exec(&mut w, "nav.back").ok);
    assert_eq!(w.sel_page, 10);
    let doc = w.session.as_ref().unwrap().doc(10).unwrap();
    assert!(w.sel().iter().all(|i| doc.objects.get(*i).map(|o| o.raw_kind() == "sLge").unwrap_or(false)), "Auswahl {:?}", w.selection);
}

// ================================================================== 7. Speichern unter

#[test]
fn save_as_keeps_going_when_the_extras_cannot_be_copied_and_spares_a_sibling_of_the_other_kind() {
    let orig = work_copy("saveas2");
    let mut w = Workspace::open(&orig);
    // Sperre, damit es Zusatzdaten gibt
    select_device(&mut w, 12);
    assert!(exec(&mut w, "mod.protect").ok);
    let locked = w.locked_set(12).len();
    let parent = orig.parent().unwrap().to_path_buf();
    // Ziel A: am Ort des Zusatzordners liegt eine Datei, das Kopieren der Zusatzdaten schlägt fehl
    let a = parent.join("KopieA.ewf");
    std::fs::write(parent.join("KopieA.schemagpt"), "im Weg").unwrap();
    let r = mscore::exec_arg(&mut w, "file.saveas", Some(a.to_str().unwrap()));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Zusatzdaten"), "die Warnung steht in der Meldung: {}", r.message);
    assert_eq!(w.path.as_deref(), Some(a.as_path()), "der Pfad zeigt auf die Kopie, nicht aufs Original");
    assert_eq!(w.session.as_ref().and_then(msproject::kproject::schema_path), Some(a.clone()));
    assert_eq!(w.locked_set(12).len(), locked, "die Sperren gelten weiter");
    assert!(!w.flags().dirty);
    // Ziel B: neben dem Ziel liegt ein gleichnamiges .ewd mit eigenen Zusatzdaten: die bleiben
    let (mut w, b) = (Workspace::open(&work_copy("saveas3")), parent.join("KopieB.ewf"));
    let sibling_dir = parent.join("KopieB.schemagpt");
    std::fs::create_dir_all(&sibling_dir).unwrap();
    std::fs::write(sibling_dir.join("sperren.json"), "{\"pages\":{}}").unwrap();
    std::fs::write(parent.join("KopieB.ewd"), "x").unwrap();
    let r = mscore::exec_arg(&mut w, "file.saveas", Some(b.to_str().unwrap()));
    assert!(r.ok, "{}", r.message);
    assert_eq!(std::fs::read_to_string(sibling_dir.join("sperren.json")).unwrap(), "{\"pages\":{}}", "der Bestand des .ewd bleibt");
}

// ================================================================== 8. Schema wechseln

#[test]
fn switching_the_schema_keeps_the_clipboard_and_is_refused_while_the_ai_is_busy() {
    let mut w = Workspace::open(&work_copy("switch"));
    select_device(&mut w, 12);
    assert!(exec(&mut w, "edit.copy").ok);
    assert!(w.clip_info().is_some());
    assert!(w.switch_blocker().is_none());
    // Vorschlag offen oder Anfrage unterwegs: kein Wechsel
    let zeichner = w.ai.agents.agents.first().unwrap().id;
    let sid = w.ai_session_for(zeichner).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().status = mscore::ai::agents::Status::Running;
    assert!(w.switch_blocker().unwrap().contains("KI-Anfrage"));
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().status = mscore::ai::agents::Status::Ready;
    assert!(w.switch_blocker().is_none());
    // Wechsel: die Zwischenablage zieht mit, die Sitzung bleibt
    let other = Workspace::open(&work_copy("switch2"));
    w.replace_with(other);
    assert!(w.clip_info().is_some(), "die Zwischenablage bleibt");
    assert!(w.ai.sessions.iter().any(|s| s.id == sid), "ruhende KI-Sitzungen bleiben");
    assert!(!w.flags().can_undo, "das neue Schema hat einen eigenen Verlauf");
}

// ================================================================== 10. Agenten

#[test]
fn a_duplicate_of_the_checker_can_be_saved_and_project_agents_follow_save_as() {
    use mscore::ai::agents::Scope;
    let orig = work_copy("agents");
    let mut w = Workspace::open(&orig);
    w.ai.store_path = Some(temp("agents-store").join("agenten.json"));
    // der Prüfer hat (aus einem älteren Speicherstand) keinen Auftrag
    let pruefer = w.ai.agents.agents.iter().position(|a| a.builtin.is_some()).unwrap();
    w.ai.agents.agents[pruefer].prompt = String::new();
    let id = w.ai.agents.agents[pruefer].id;
    let dup = w.agent_duplicate(id).unwrap();
    let a = w.ai.agents.get(dup).unwrap().clone();
    assert!(a.builtin.is_none() && !a.prompt.trim().is_empty(), "das Duplikat hat einen Auftrag: {:?}", a.prompt);
    // und lässt sich speichern
    let mut edited = a.clone();
    edited.desc = "geändert".into();
    w.agent_update(edited).unwrap();
    // ein Projekt-Agent folgt dem Schema nach „Speichern unter“
    let key = orig.to_string_lossy().to_string();
    let pid = w.agent_create(mscore::ai::agents::Agent { name: "Nur hier".into(), prompt: "Prüfe.".into(), scope: Scope::Project(key.clone()), ..Default::default() }).unwrap();
    let target = orig.parent().unwrap().join("AgentenKopie.ewf");
    let r = mscore::exec_arg(&mut w, "file.saveas", Some(target.to_str().unwrap()));
    assert!(r.ok, "{}", r.message);
    let new_key = target.to_string_lossy().to_string();
    assert_eq!(w.ai.agents.get(pid).unwrap().scope, Scope::Project(new_key.clone()));
    assert!(w.ai.agents.visible(Some(&new_key)).iter().any(|a| a.id == pid), "im neuen Schema sichtbar");
    assert!(!w.ai.agents.visible(Some(&key)).iter().any(|a| a.id == pid));
}

#[test]
fn an_abandoned_choice_between_targets_does_not_poison_a_later_goto_from_the_command_line() {
    let mut w = Workspace::open(&work_copy("xfrom"));
    let found = {
        let s = w.session.as_ref().unwrap();
        s.page_list().iter().find_map(|(n, _)| {
            let d = s.doc(*n)?;
            (0..d.objects.len()).find_map(|i| (s.link_targets_slots(*n, i).len() >= 2).then_some((*n, i)))
        })
    };
    let Some((page, obj)) = found else {
        eprintln!("kein Objekt mit mehreren Zielen im Beispielprojekt: nicht geprüft");
        return;
    };
    w.sel_page = page;
    w.set_sel(vec![obj]);
    assert!(exec(&mut w, "xlink.follow").ok);
    let g = w.take_goto().unwrap();
    assert!(g.choices.len() >= 2);
    // die Wahl wird abgebrochen, der Nutzer geht auf ein anderes Blatt und springt per Befehlszeile
    let other = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).find(|n| *n != page).unwrap();
    w.set_view_page(other);
    let r = exec_arg(&mut w, "xlink.goto", Some(&format!("sym={}", g.choices[0].sym)));
    assert!(r.ok, "{}", r.message);
    // ein zweiter Sprung braucht die Wahl nicht mehr: der Verlauf kennt das Blatt, von dem aus er ging
    assert_eq!(w.nav_depth(), (1, 0));
    let landed = w.sel_page;
    w.set_view_page(landed);
    assert!(exec(&mut w, "nav.back").ok);
    assert_eq!(w.sel_page, other, "zurück führt dorthin, wo der Nutzer wirklich war, nicht zum Blatt der verlassenen Wahl");
}
