//! Härtung des Kerns: nicht-endliche Zahlen (NaN, inf) in Eingaben und Befehlen, doppeltes Setzen des Paket-Werkzeugs,
//! Zwischenspeicher der Medientabelle im Rohr-Werkzeug, Rückgängig für Listenblätter und Prinzip-Beschriftungen und die
//! atomare Freigabe einer Revision. Arbeitet nur mit einer Kopie des Beispielprojekts.

use kxcore::{exec, exec_arg, insert, io, InputEv, Tool, Workspace};
use std::path::PathBuf;

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("robust-core-{tag}"))
}

/// Firmenordner neben der Kopie, gilt für diesen Thread, solange `_p` lebt (Kopie und Marke).
fn open(tag: &str) -> (Workspace, (kxtest::Projekt, kxcore::projdata::CompanyDirHere)) {
    let proj = work_copy(tag);
    let firma = kxcore::projdata::CompanyDirHere::enter(proj.firma());
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, (proj, firma))
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("robust-core-{tag}"))
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
/// Firmenordner neben der Kopie, gilt für diesen Thread, solange `_p` lebt (Kopie und Marke).
fn open_a3(tag: &str) -> (Workspace, (kxtest::Projekt, kxcore::projdata::CompanyDirHere)) {
    let proj = work_copy_a3(tag);
    let firma = kxcore::projdata::CompanyDirHere::enter(proj.firma());
    let w = Workspace::open_ewf(proj.path()); // needs the project file (`kp`) of an EWF project
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, (proj, firma))
}

/// The sample as an EWF project: the release writes and restores its files on disk.
fn open_ewf_files(tag: &str) -> (Workspace, (kxtest::Projekt, kxcore::projdata::CompanyDirHere)) {
    let proj = work_copy(tag);
    let firma = kxcore::projdata::CompanyDirHere::enter(proj.firma());
    let w = Workspace::open_ewf(proj.path()); // needs the EWF session (revision files on disk, the kit tool on its sheets)
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, (proj, firma))
}

fn pages(w: &Workspace) -> Vec<i64> {
    w.doc.page_nums().into_iter().collect()
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    pages(w).into_iter().map(|n| w.doc.page_bytes(n).0).collect()
}

fn count(w: &Workspace, page: i64) -> usize {
    w.doc.model(page).unwrap().order.len()
}

fn ev(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

fn principle_page(w: &Workspace) -> i64 {
    w.info().pages.iter().find(|p| p.kind == "prinzip").map(|p| p.num).expect("Prinzip-Blatt")
}

fn page_without_rails(w: &mut Workspace) -> i64 {
    let cands: Vec<i64> = w.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).collect();
    for p in cands {
        if kxsdk::wiring::kits::rails_of(&w.doc.model(p).unwrap()).is_empty() {
            w.view.set_sel_page(p);
            return p;
        }
    }
    panic!("kein Blatt ohne Schienen");
}

// ------------------------------------------------------------------ 1. nicht-endliche Zahlen

const BAD: [&str; 5] = ["nan", "NaN", "inf", "-inf", "1e999"];

#[test]
fn befehlsargumente_mit_nan_und_inf_werden_abgelehnt_und_aendern_nichts() {
    let (mut w, _p) = open("nan-args");
    let page = principle_page(&w);
    w.view.set_sel_page(page);
    let (before, gen) = (all_bytes(&mut w), w.doc.gen);
    // Auswahl, damit Befehle, die eine brauchen, nicht schon daran scheitern
    let sym = w.doc.model(page).unwrap().devices.first().expect("a device").symbol;
    w.select_ids(page, [sym]);
    let typ = kxsdk::principle::typical::all().first().expect("Typical").id;
    for bad in BAD {
        for (id, arg) in [
            ("edit.nudge", format!("dx={bad};dy=0")),
            ("edit.paste", format!("seite={page};x={bad};y=10")),
            ("edit.paste.orig", format!("x=10;y={bad}")),
            ("obj.pos", format!("x={bad};y=10")),
            ("obj.size", format!("b={bad};h=10")),
            ("insert.date", format!("{bad},10")),
            ("insert.kit", format!("Abgang 1~@{bad}")),
            ("pr.pipe", format!("blatt={page};medium=Heizung Vorlauf;von={bad},10;nach=100,10")),
            ("pr.pipe", format!("blatt={page};medium=Heizung Vorlauf;von=10,10;nach={bad},10")),
            ("pr.typical", format!("typ={typ};anlage=H12;blatt={page};x={bad};y=10")),
            ("pr.typical", format!("typ={typ};anlage=H12;blatt={page};mitte={bad},10")),
            ("pr.arrow", format!("obj=0;x={bad};y=10")),
            ("pr.label", format!("obj=0;x=10;y={bad}")),
        ] {
            let r = exec_arg(&mut w, id, Some(&arg));
            assert!(!r.ok, "{id} {arg}: {}", r.message);
            assert!(!r.message.is_empty(), "{id} {arg}: Meldung fehlt");
        }
    }
    assert_eq!(w.doc.gen, gen, "nichts hat sich geändert");
    assert_eq!(all_bytes(&mut w), before);
    assert!(!w.flags().can_undo);
    // gewöhnliche Zahlen mit Komma gehen weiter, und dieselben Befehle laufen mit endlichen Werten (die Ablehnung kam von der Zahl)
    assert_eq!(kxcore::num::parse_f64("12,5"), Some(12.5));
    let r = exec_arg(&mut w, "pr.typical", Some(&format!("typ={typ};anlage=H12;blatt={page};x=100;y=100")));
    assert!(r.ok, "{}", r.message);
    let r = exec_arg(&mut w, "obj.pos", Some("x=100,5;y=120"));
    assert!(r.ok || r.message.contains("Verschieben nicht möglich") || r.message.contains("unverändert"), "{}", r.message);
}

#[test]
fn zeigereingaben_mit_nan_und_inf_kommen_nie_ins_dokument() {
    let (mut w, _p) = open("nan-input");
    let page = w.info().pages.iter().find(|p| p.kind == "elektro").map(|p| p.num).unwrap();
    w.view.set_sel_page(page);
    let before = all_bytes(&mut w);
    let n0 = count(&w, page);
    for tool in ["tool.line", "tool.point", "tool.text", "tool.rect", "tool.select"] {
        assert!(exec(&mut w, tool).ok, "{tool}");
        for (x, y, tol) in [(f64::NAN, 10.0, 3.0), (10.0, f64::INFINITY, 3.0), (f64::NEG_INFINITY, 0.0, 3.0), (10.0, 10.0, f64::NAN)] {
            for kind in ["move", "down", "up", "finish"] {
                let out = w.input(InputEv { kind: kind.into(), page, x, y, tol, shift: false, alt: false, ctrl: false });
                assert!(out.committed.is_none(), "{tool}/{kind}: nichts darf entstehen");
                assert!(out.message.contains("Ungültige Zeigerposition"), "{tool}/{kind}: {}", out.message);
            }
        }
    }
    assert_eq!(count(&w, page), n0);
    assert_eq!(all_bytes(&mut w), before);
    assert!(!w.flags().can_undo);
    // eine laufende Leitung übersteht ein ungültiges Ereignis und lässt sich danach beenden
    assert!(exec(&mut w, "tool.line").ok);
    w.input(ev("down", page, 100.0, 100.0));
    let out = w.input(InputEv { kind: "down".into(), page, x: f64::NAN, y: 100.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    assert!(out.committed.is_none());
    let out = w.input(ev("down", page, 200.0, 100.0));
    assert!(out.committed.is_some(), "{}", out.message);
}

#[test]
fn textgroesse_nan_wird_abgelehnt() {
    let (mut w, _p) = open("nan-size");
    let page = w.info().pages.iter().find(|p| p.kind == "elektro").map(|p| p.num).unwrap();
    w.view.set_sel_page(page);
    assert!(exec(&mut w, "tool.text").ok);
    w.input(ev("down", page, 100.0, 100.0));
    let n0 = count(&w, page);
    for bad in BAD {
        let r = exec_arg(&mut w, "tool.text.commit", Some(&format!("{bad}\nHallo")));
        assert!(!r.ok, "{bad}: {}", r.message);
    }
    assert_eq!(count(&w, page), n0);
    let r = exec_arg(&mut w, "tool.text.commit", Some("10,5\nHallo"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(count(&w, page), n0 + 1);
}

// ------------------------------------------------------------------ 2. Paket-Werkzeug

#[test]
fn paket_werkzeug_setzt_am_gleichen_ort_nicht_doppelt() {
    let (mut w, _p) = open_ewf_files("kit-twice");
    let page = page_without_rails(&mut w);
    let b0 = all_bytes(&mut w);
    assert!(exec_arg(&mut w, "insert.kit", Some("Abgang 1~")).ok);
    assert_eq!(w.tool(), Tool::Kit);
    let down = |w: &mut Workspace, x: f64| w.input(InputEv { kind: "down".into(), page, x, y: 300.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    let out = down(&mut w, 305.0);
    assert!(out.committed.is_some(), "{}", out.message);
    let (n1, b1) = (count(&w, page), all_bytes(&mut w));
    // zweiter Klick am selben Ort
    for x in [305.0, 305.0] {
        let out = down(&mut w, x);
        assert!(out.committed.is_none(), "doppelt gesetzt bei x={x}");
        assert!(out.message.contains("steht dort schon"), "{}", out.message);
    }
    assert_eq!(count(&w, page), n1);
    assert_eq!(all_bytes(&mut w), b1);
    // auch der Befehl mit Stelle setzt nicht doppelt
    let r = insert::insert_kit(&mut w, Some("Abgang 1~@305"));
    assert!(!r.ok && r.message.contains("steht dort schon"), "{}", r.message);
    assert_eq!(count(&w, page), n1);
    // ein Stück weiter rechts geht
    let out = down(&mut w, 405.0);
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(count(&w, page) > n1);
    // nach Rückgängig geht es an der alten Stelle wieder (der Platz ist frei)
    assert!(w.undo());
    assert_eq!(all_bytes(&mut w), b1);
    assert!(w.undo());
    assert_eq!(all_bytes(&mut w), b0);
    let out = down(&mut w, 305.0);
    assert!(out.committed.is_some(), "{}", out.message);
}

// ------------------------------------------------------------------ 3. Rohr-Werkzeug

#[test]
fn rohr_werkzeug_liest_die_medientabelle_nicht_bei_jeder_mausbewegung() {
    let (mut w, _p) = open("pipe-cache");
    let page = principle_page(&w);
    w.view.set_sel_page(page);
    // eigener Firmenordner für die Tabelle (die globale Einstellung teilen sich die Tests dieser Datei)
    let dir = std::env::temp_dir().join(format!("kxcore-robust-media-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let r = exec_arg(&mut w, "pr.pipe", Some(&format!("medium=Heizung Vorlauf;firma={}", dir.display())));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.tool(), Tool::Pipe);
    let loads0 = w.media_loads();
    assert!(loads0 >= 1);
    w.input(ev("down", page, 100.0, 100.0));
    for k in 0..50 {
        w.input(ev("move", page, 120.0 + k as f64 * 3.0, 100.0 + k as f64));
    }
    assert_eq!(w.media_loads(), loads0, "die Tabelle bleibt im Zwischenspeicher");
    // eine Änderung der Datei wird bemerkt
    let mut t2 = kxsdk::principle::media::MediaTable::load(&dir);
    let n = t2.media.len();
    t2.media.truncate(n.saturating_sub(1).max(1));
    t2.save(&dir).unwrap();
    w.input(ev("move", page, 400.0, 200.0));
    assert_eq!(w.media_loads(), loads0 + 1, "geänderte Datei: einmal neu gelesen");
    w.input(ev("move", page, 410.0, 200.0));
    assert_eq!(w.media_loads(), loads0 + 1);
    let _ = std::fs::remove_dir_all(&dir);
}

// ------------------------------------------------------------------ 4. Rückgängig: Sidecar-Zustand

#[test]
fn listenblaetter_gehoeren_zum_rueckgaengig_schritt() {
    let (mut w, _p) = open_a3("undo-tables");
    assert!(io::io_module(&mut w, Some("-K11")).ok);
    assert!(w.doc.kp.as_ref().unwrap().table_pages.is_empty());
    let r = io::io_sheets(&mut w, None);
    assert!(r.ok, "{}", r.message);
    let listed = w.doc.kp.as_ref().unwrap().table_pages.get("io").cloned().unwrap();
    assert!(!listed.is_empty());
    // Rückgängig: Blatt weg UND Eintrag in der Projektdatei weg (auch auf der Platte, sobald gespeichert)
    assert!(w.undo());
    assert!(!w.doc.kp.as_ref().unwrap().table_pages.contains_key("io"), "Blattnummern bleiben nicht als Leiche stehen");
    let sidecar = kxsdk::project::sidecar::sidecar_path(w.doc.path.as_ref().unwrap());
    w.save().unwrap();
    let text = std::fs::read_to_string(&sidecar).unwrap();
    assert!(!text.contains("\"io\""), "{text}");
    // Wiederholen bringt beides zurück
    assert!(w.redo());
    assert_eq!(w.doc.kp.as_ref().unwrap().table_pages.get("io"), Some(&listed));
    w.save().unwrap();
    assert!(std::fs::read_to_string(&sidecar).unwrap().contains("\"io\""));
    // erneut ausführen ersetzt die Blätter; ein Schritt zurück behält die erste Fassung
    assert!(io::io_sheets(&mut w, None).ok);
    assert_eq!(w.doc.kp.as_ref().unwrap().table_pages.get("io"), Some(&listed));
    assert!(w.undo());
    assert_eq!(w.doc.kp.as_ref().unwrap().table_pages.get("io"), Some(&listed));
}

#[test]
fn prinzip_beschriftungen_gehoeren_zum_rueckgaengig_schritt() {
    let (mut w, _p) = open_a3("undo-labels");
    let page = principle_page(&w);
    w.doc
        .edit(page, |s| {
            let sheet = s.open_sheet(page).ok_or_else(|| kxmodel::edit::EditError::Refused("no sheet".into()))?;
            s.apply_sheet(&kxmodel::edit::SheetEdit::SetPlace { sheets: vec![sheet], plant: Some("H12".into()), place: None })
        })
        .expect("plant set");
    w.save().unwrap();
    w.view.set_sel_page(page);
    let before = all_bytes(&mut w);
    let r = exec_arg(&mut w, "pr.aggregate", Some(&format!("typ=PU;blatt={page};spalte=1;katalog=C:/gibt/es/nicht")));
    assert!(r.ok, "{}", r.message);
    // Symbol wählen: das Gerät mit seiner Nummer
    let sym = w.doc.model(page).unwrap().devices.first().expect("a device").symbol;
    w.select_ids(page, [sym]);
    let labels = |w: &Workspace| w.doc.kp.as_ref().unwrap().plant.princ_labels.len();
    let r = exec_arg(&mut w, "pr.assign", Some("aks=H12.PU001"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(labels(&w), 1);
    let sidecar = kxsdk::project::sidecar::sidecar_path(w.doc.path.as_ref().unwrap());
    w.save().unwrap();
    assert!(std::fs::read_to_string(&sidecar).unwrap().contains("princ_labels"));
    // Rückgängig nimmt die Textgruppe im Blatt UND die Verknüpfung im Modell zurück
    assert!(w.undo());
    assert_eq!(labels(&w), 0, "keine Verknüpfung auf nicht mehr vorhandene Texte");
    w.save().unwrap();
    assert!(!std::fs::read_to_string(&sidecar).unwrap().contains("princ_labels"), "auch auf der Platte");
    assert!(w.redo());
    assert_eq!(labels(&w), 1);
    // Entfernen und zurück
    w.select_ids(page, [sym]);
    let r = exec_arg(&mut w, "pr.assign", Some("aktion=entfernen"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(labels(&w), 0);
    assert!(w.undo());
    assert_eq!(labels(&w), 1, "Entfernen rückgängig: Verknüpfung wieder da");
    assert!(w.undo());
    assert_eq!(labels(&w), 0);
    let _ = before;
}

// ------------------------------------------------------------------ 5. Revision atomar freigeben

fn rev_dir(w: &Workspace) -> PathBuf {
    kxsdk::editing::locks::locks_path(w.doc.path.as_ref().unwrap()).parent().unwrap().to_path_buf()
}

fn project_files(w: &Workspace) -> Vec<(String, Vec<u8>)> {
    let dir = w.doc.project_path().expect("the project").clone();
    let mut v: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.file_name().map(|n| n == "main.ewm" || n.to_string_lossy().ends_with(".ewd")).unwrap_or(false))
        .map(|p| (p.file_name().unwrap().to_string_lossy().to_string(), std::fs::read(&p).unwrap()))
        .collect();
    v.sort();
    v
}

#[test]
fn revision_freigabe_ist_atomar_bei_fehler_bleibt_alles_wie_es_war() {
    let (mut w, _p) = open_ewf_files("rev-atomic");
    w.rev_start().unwrap();
    w.doc.rev_new("Test", Some("2026-01-05"), Some("AW")).unwrap();
    crate::zeichnen::hilfe::add_text(&mut w, 102, [120.0, 60.0], "Änderung", 9.0);
    w.doc.rev_refresh().unwrap();
    let files0 = project_files(&w);
    let store0 = std::fs::read_to_string(rev_dir(&w).join("revisions.json")).unwrap();
    let mem0 = all_bytes(&mut w);
    let n_pages = pages(&w).len();
    let can_undo0 = w.flags().can_undo;
    // Störung ganz am Ende: die Zwischendatei von revisions.json ist ein Ordner, das Schreiben schlägt fehl
    let tmp = rev_dir(&w).join("revisions.json.tmp~");
    std::fs::create_dir_all(&tmp).unwrap();
    let e = w.rev_release().expect_err("Freigabe muss scheitern");
    assert!(e.contains("Revisionsdaten") || e.contains("gespeichert"), "{e}");
    assert!(e.contains("Nichts wurde verändert"), "{e}");
    // Platte: Schemadateien unverändert, kein Stand r002, keine Reste, Revision bleibt offen
    assert_eq!(project_files(&w), files0, "Schemadateien auf der Platte unverändert");
    let snaps = rev_dir(&w).join("snapshots");
    assert!(!snaps.join("r002").exists(), "kein halber Stand");
    for rest in ["r002.vor~", "r002.neu~", "r002.alt~"] {
        assert!(!snaps.join(rest).exists(), "Rest {rest}");
    }
    assert_eq!(std::fs::read_to_string(rev_dir(&w).join("revisions.json")).unwrap(), store0);
    assert!(w.doc.revisions().open.is_some(), "Revision bleibt offen");
    // Speicher: wie vorher, kein zusätzlicher Rückgängig-Schritt, kein neues Blatt
    assert_eq!(pages(&w).len(), n_pages);
    assert_eq!(all_bytes(&mut w), mem0);
    assert_eq!(w.flags().can_undo, can_undo0);
    // Störung weg: die Freigabe geht jetzt durch
    std::fs::remove_dir_all(&tmp).unwrap();
    let o = w.rev_release().expect("Freigabe");
    assert!(o.message.contains("freigegeben"), "{}", o.message);
    assert!(snaps.join("r002").is_dir());
    for rest in ["r002.vor~", "r002.neu~", "r002.alt~"] {
        assert!(!snaps.join(rest).exists(), "Rest {rest}");
    }
}

#[test]
fn revision_freigabe_ohne_sicherungsordner_aendert_nichts() {
    let (mut w, _p) = open("rev-nosnap");
    w.rev_start().unwrap();
    w.doc.rev_new("Test", None, None).unwrap();
    crate::zeichnen::hilfe::add_text(&mut w, 102, [120.0, 60.0], "x", 9.0);
    let files0 = project_files(&w);
    let mem0 = all_bytes(&mut w);
    // der Platz für die Sicherung des Plattenstands ist durch eine Datei belegt: nichts lässt sich sichern
    let snaps = rev_dir(&w).join("snapshots");
    let blocker = snaps.join("r002.vor~");
    std::fs::write(&blocker, b"x").unwrap();
    let e = w.rev_release().expect_err("muss scheitern");
    assert!(e.contains("nichts geändert") || e.contains("gesichert"), "{e}");
    assert_eq!(project_files(&w), files0);
    assert_eq!(all_bytes(&mut w), mem0);
    assert!(w.doc.revisions().open.is_some());
    std::fs::remove_file(&blocker).unwrap();
    assert!(w.rev_release().is_ok());
}

// ------------------------------------------------------------------ 6. Unterbrochene Freigabe: Reste, Abbruch, Wiederherstellen

#[test]
fn unterbrochene_freigabe_wird_nicht_ueberschrieben_und_laesst_sich_wiederherstellen() {
    let (mut w, _p) = open_ewf_files("rev-recover");
    w.rev_start().unwrap();
    w.doc.rev_new("Test", Some("2026-01-05"), Some("AW")).unwrap();
    let proj_dir = w.doc.project_path().expect("the project").clone();
    let snaps = rev_dir(&w).join("snapshots");
    let files0 = project_files(&w);
    let n_pages0 = pages(&w).len();
    // Absturz mitten in der Freigabe nachbauen: Plattenstand gesichert (mit Kennzeichen), danach Schemadateien geändert,
    // neuer Stand schon eingesetzt, Zwischenordner liegt noch da
    kxewf::revision::write_snapshot(&proj_dir, &snaps.join("r002.vor~")).unwrap();
    std::fs::write(snaps.join("r002.vor~").join("fertig.txt"), "alt=nein").unwrap();
    crate::zeichnen::hilfe::add_text(&mut w, 102, [120.0, 60.0], "Halbe Freigabe", 9.0);
    w.save().unwrap();
    let files1 = project_files(&w);
    assert_ne!(files0, files1, "die Platte ist nach dem Absturz verändert");
    kxewf::revision::write_snapshot(&proj_dir, &snaps.join("r002")).unwrap();
    std::fs::create_dir_all(snaps.join("r002.neu~")).unwrap();
    assert!(w.doc.revisions().interrupted, "Reste werden gemeldet");
    // die Freigabe lehnt ab, ohne die einzige Sicherung zu löschen
    let e = w.rev_release().expect_err("muss ablehnen");
    assert!(e.contains("unterbrochen") && e.contains("wiederherstellen"), "{e}");
    assert!(snaps.join("r002.vor~").join("fertig.txt").is_file(), "Sicherung bleibt");
    assert_eq!(project_files(&w), files1, "Freigabe hat nichts angefasst");
    let r = kxcore::lists::revision(&mut w, None);
    assert!(r.ok && r.message.contains("unterbrochen"), "{}", r.message);
    // Wiederherstellen: Vorzustand zurück, Reste weg, Revision bleibt offen
    let r = kxcore::lists::revision(&mut w, Some("aktion=wiederherstellen"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(project_files(&w), files0, "Schemadateien wie vor der Freigabe");
    for rest in ["r002.vor~", "r002.neu~", "r002.alt~", "r002"] {
        assert!(!snaps.join(rest).exists(), "Rest {rest}");
    }
    assert!(!w.doc.revisions().interrupted);
    assert!(w.doc.revisions().open.is_some(), "Revision bleibt offen");
    assert_eq!(pages(&w).len(), n_pages0);
    assert!(!kxcore::lists::revision(&mut w, Some("wiederherstellen")).ok, "nichts mehr wiederherzustellen");
    // jetzt geht die Freigabe durch
    crate::zeichnen::hilfe::add_text(&mut w, 102, [120.0, 60.0], "Änderung", 9.0);
    let o = w.rev_release().expect("Freigabe");
    assert!(o.message.contains("freigegeben"), "{}", o.message);
    // Rest einer abgeschlossenen Freigabe (Revision ist freigegeben) ist harmlos und wird weggeräumt
    std::fs::create_dir_all(snaps.join("r002.vor~")).unwrap();
    assert!(!w.doc.revisions().interrupted);
    w.doc.rev_new("Zwei", None, None).unwrap();
    crate::zeichnen::hilfe::add_text(&mut w, 102, [140.0, 60.0], "Zwei", 9.0);
    w.rev_release().expect("zweite Freigabe trotz altem Rest");
    assert!(!snaps.join("r002.vor~").exists());
}

#[test]
fn unvollstaendige_sicherung_einer_unterbrochenen_freigabe_spielt_nichts_zurueck() {
    let (mut w, _p) = open("rev-recover-partial");
    w.rev_start().unwrap();
    w.doc.rev_new("Test", None, None).unwrap();
    let proj_dir = w.doc.project_path().expect("the project").clone();
    let snaps = rev_dir(&w).join("snapshots");
    let files0 = project_files(&w);
    // Absturz beim Sichern: halbe Sicherung ohne Kennzeichen, Schemadateien unberührt
    kxewf::revision::write_snapshot(&proj_dir, &snaps.join("r002.vor~")).unwrap();
    let first = std::fs::read_dir(snaps.join("r002.vor~")).unwrap().flatten().next().unwrap().path();
    std::fs::remove_file(first).unwrap();
    assert!(w.rev_release().is_err());
    let r = kxcore::lists::revision(&mut w, Some("aktion=wiederherstellen"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(project_files(&w), files0, "nichts gelöscht oder überschrieben");
    assert!(!snaps.join("r002.vor~").exists());
    assert!(w.rev_release().is_ok());
}

// ------------------------------------------------------------------ 7. Listenblätter: Projektdatei schlägt beim Speichern fehl

fn block_sidecar_write(w: &Workspace) -> PathBuf {
    let tmp = kxsdk::project::sidecar::sidecar_path(w.doc.path.as_ref().unwrap()).with_extension("json.tmp~");
    std::fs::create_dir_all(&tmp).unwrap();
    tmp
}

fn bytes(w: &mut Workspace, page: i64) -> Vec<u8> {
    w.doc.page_bytes(page).0
}

/// The sheet numbers of a list are project records: writing the list changes only memory, so a blocked project file shows at
/// saving, which fails and leaves the project unsaved; once the block is gone saving writes the numbers, and a further run
/// replaces the sheets instead of adding new ones.
#[test]
fn io_sheets_with_a_blocked_project_file_fail_at_saving_and_add_no_duplicate_sheets() {
    let (mut w, _p) = open_a3("io-sidecar-fail");
    assert!(io::io_module(&mut w, Some("-K11")).ok);
    let n0 = pages(&w).len();
    let tmp = block_sidecar_write(&w);
    let r = io::io_sheets(&mut w, None);
    assert!(r.ok && !r.message.contains("Warnung"), "{}", r.message);
    let n1 = pages(&w).len();
    assert!(n1 > n0);
    assert!(w.doc.kp.as_ref().unwrap().table_pages.contains_key("io"));
    let err = w.save().expect_err("the project file cannot be written");
    assert!(err.contains("Projektdatei"), "{err}");
    assert!(w.flags().dirty, "the records are still unsaved");
    std::fs::remove_dir_all(&tmp).unwrap();
    w.save().expect("saved without the block");
    assert!(!w.flags().dirty);
    assert!(std::fs::read_to_string(kxsdk::project::sidecar::sidecar_path(w.doc.path.as_ref().unwrap())).unwrap().contains("\"io\""));
    assert!(io::io_sheets(&mut w, None).ok);
    assert_eq!(pages(&w).len(), n1, "Blätter werden ersetzt, nicht verdoppelt");
}

#[test]
fn a_list_sheet_and_its_entry_in_the_project_file_are_one_step_that_saving_writes() {
    let (mut w, _p) = open_a3("table-sidecar-warn");
    assert!(w.doc.kp.is_none(), "frisch geöffnet ohne Projektdatei");
    let n0 = pages(&w).len();
    let spec = kxewf::session::tables::TableSpec {
        title: "Bauteilliste".into(),
        headers: vec!["Typ".into(), "Anz.".into()],
        widths: vec![3.0, 1.0],
        rows: vec![vec!["LC1D32".into(), "2".into()]],
        ..Default::default()
    };
    let sidecar = kxsdk::project::sidecar::sidecar_path(w.doc.path.as_ref().unwrap());
    let o = w.list_write_table("parts", &spec).expect("schreiben");
    assert!(!o.message.contains("Warnung"), "{}", o.message);
    assert!(pages(&w).len() > n0);
    assert_eq!(w.doc.kp.as_ref().unwrap().table_pages.get("parts"), Some(&o.pages));
    assert!(!sidecar.exists(), "the project file is written with saving");
    // Rückgängig nimmt Blätter und Eintrag zusammen zurück
    assert!(w.undo());
    assert_eq!(pages(&w).len(), n0);
    assert!(w.doc.kp.as_ref().map(|k| !k.table_pages.contains_key("parts")).unwrap_or(true));
    // again, and saved: the entry is in the file
    w.list_write_table("parts", &spec).expect("schreiben");
    w.save().unwrap();
    assert!(std::fs::read_to_string(&sidecar).unwrap().contains("\"parts\""));
}

#[test]
fn listenblatt_ohne_anlagenmodell_leert_beim_rueckgaengig_die_vorgaben_nicht() {
    let (mut w, _p) = open_a3("table-kp-none");
    assert!(w.doc.kp.is_none(), "frisch geöffnet ohne Projektdatei");
    let spec = kxewf::session::tables::TableSpec {
        title: "Bauteilliste".into(),
        headers: vec!["Typ".into(), "Anz.".into()],
        widths: vec![3.0, 1.0],
        rows: vec![vec!["LC1D32".into(), "2".into()]],
        ..Default::default()
    };
    let n0 = pages(&w).len();
    w.list_write_table("parts", &spec).expect("schreiben");
    let (kinds, anl, prof) = {
        let k = w.doc.kp.as_ref().unwrap();
        (format!("{:?}", k.sheet_kinds), format!("{:?}", k.anlagen), format!("{:?}", k.tag_profile))
    };
    assert!(w.undo());
    assert_eq!(pages(&w).len(), n0);
    let k = w.doc.kp.as_ref().expect("Anlagenmodell bleibt");
    assert_eq!(format!("{:?}", k.sheet_kinds), kinds, "Blattarten nicht geleert");
    assert_eq!(format!("{:?}", k.anlagen), anl, "Anlagen nicht geleert");
    assert_eq!(format!("{:?}", k.tag_profile), prof, "Kennzeichenprofil nicht geleert");
    assert!(!k.table_pages.contains_key("parts"));
    assert!(w.redo());
    assert!(w.doc.kp.as_ref().unwrap().table_pages.contains_key("parts"));
}

#[test]
fn listenblaetter_folgen_einem_verschobenen_oder_entfernten_blatt() {
    let (mut w, _p) = open_a3("tables-follow-move");
    assert!(io::io_module(&mut w, Some("-K11")).ok);
    assert!(io::io_sheets(&mut w, None).ok);
    let listed = w.doc.kp.as_ref().unwrap().table_pages.get("io").cloned().unwrap();
    let from = listed[0];
    let to = 150;
    assert!(!pages(&w).contains(&to));
    w.page_move(from, to).expect("verschieben");
    let now = w.doc.kp.as_ref().unwrap().table_pages.get("io").cloned().unwrap();
    assert!(now.contains(&to) && !now.contains(&from), "{now:?}");
    // Rückgängig bringt die alte Nummer zurück
    assert!(w.undo());
    assert_eq!(w.doc.kp.as_ref().unwrap().table_pages.get("io"), Some(&listed));
    // Blatt entfernen: der Eintrag verschwindet
    w.page_remove(from).expect("entfernen");
    let left = w.doc.kp.as_ref().unwrap().table_pages.get("io").cloned().unwrap_or_default();
    assert!(!left.contains(&from), "{left:?}");
    assert!(w.undo());
    assert_eq!(w.doc.kp.as_ref().unwrap().table_pages.get("io"), Some(&listed));
}

#[test]
fn a_panic_in_a_job_is_caught_and_the_open_step_is_rolled_back() {
    let proj = work_copy_a3("panic");
    let mut w = Workspace::open_ewf(proj.path()); // needs the EWF session: its step is opened with `checkpoint`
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
        c.doc.checkpoint();
        let id = c.doc.model(12).unwrap().order[3];
        c.doc.edit(12, |s| kxsdk::ops::delete(s, 12, &[id])).unwrap();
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
        c.doc.checkpoint();
        panic!("noch einmal");
    });
    assert!(r.is_err());
    assert!(w.flags().can_redo, "die Wiederholen-Liste bleibt");
}
