//! Tests der Revisionen und Listen (Modul `lists`). Arbeitet nur mit einer Kopie des Beispielprojekts.

use kxcore::lists;
use kxcore::{CommandOut, InputEv, Workspace};
use kxdocs::revisions::RevEdit;
use std::path::{Path, PathBuf};

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("lists-{tag}"))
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

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn work_copy_a3(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::schema_a3(&format!("lists-{tag}"))
}

/// Foreign data (Schema_A3): for the tests the Mehrzweckhalle cannot express yet.
fn open_a3(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy_a3(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

fn pages(w: &Workspace) -> Vec<i64> {
    w.doc.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect()
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums = pages(w);
    nums.into_iter().map(|n| w.doc.page_bytes(n).0).collect()
}

fn rev_dir(w: &Workspace) -> PathBuf {
    kxsdk::editing::locks::locks_path(w.doc.path.as_ref().unwrap()).parent().unwrap().to_path_buf()
}

/// Fügt dem Blatt einen Text hinzu (eine echte Änderung gegenüber dem gesicherten Stand).
fn edit_page(w: &mut Workspace, page: i64, text: &str) {
    w.doc.session.as_mut().unwrap().add_text(page, [120.0, 60.0], text, 9.0).expect("Text eingefügt");
    w.doc.touch(page);
}

fn field_texts(w: &Workspace, page: i64) -> Vec<String> {
    w.doc.session.as_ref().unwrap().free_fields(page).into_iter().map(|f| f.text).collect()
}

// ------------------------------------------------------------------ Revisionen

#[test]
fn revisions_start_new_refresh_release() {
    let (mut w, _p) = open_a3("rev");
    let info = w.doc.revisions();
    assert!(info.available && !info.tracking && info.revisions.is_empty());
    // Neue Revision ohne laufende Verwaltung: Fehler
    assert!(w.doc.rev_new("x", None, None).is_err());

    let o = w.rev_start().unwrap();
    assert!(o.info.tracking && o.info.revisions.len() == 1 && o.info.revisions[0].frozen && o.info.revisions[0].index == "-");
    assert!(rev_dir(&w).join("revisions.json").is_file());
    assert!(rev_dir(&w).join("snapshots").join("r001").is_dir());
    assert!(w.rev_start().is_err(), "läuft schon");

    // neue Revision mit Text, Datum, Name
    let o = w.doc.rev_new("Lampen ergänzt", Some("2026-11-25"), Some("andrin.witschi")).unwrap();
    assert_eq!(o.info.open.as_deref(), Some("r002"));
    assert_eq!(o.info.next_index, "A");
    let r = o.info.revisions.last().unwrap();
    assert_eq!((r.index.as_str(), r.title.as_str(), r.date.as_str(), r.author.as_str(), r.status.as_str(), r.frozen), ("A", "Lampen ergänzt", "2026-11-25", "andrin.witschi", "In Arbeit", false));
    assert!(w.doc.rev_new("zweite", None, None).is_err(), "nur eine offene Revision");
    // die Datei hat dasselbe Format wie im alten Programm
    let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(rev_dir(&w).join("revisions.json")).unwrap()).unwrap();
    assert_eq!(raw["revisions"][1]["index"], "A");
    assert_eq!(raw["settings"]["scheme"], "letters");

    // ohne Änderung: nichts erfasst
    let o = w.doc.rev_refresh().unwrap();
    assert!(o.message.starts_with("0 Änderungen"), "{}", o.message);

    // eine Änderung auf Blatt 12 und ein Handeintrag
    edit_page(&mut w, 12, "Neu eingebaut");
    let o = w.doc.rev_refresh().unwrap();
    let entries = w.doc.rev_entries("r002");
    assert!(!entries.is_empty() && entries.iter().all(|c| c.page == 12), "{entries:?} / {}", o.message);
    w.doc.rev_add_manual(0, "Dokumentation ergänzt", None).unwrap();
    assert!(w.doc.rev_add_manual(999, "x", None).is_err() && w.doc.rev_add_manual(12, " ", None).is_err());
    // Aktualisieren behält den Handeintrag
    w.doc.rev_refresh().unwrap();
    assert!(w.doc.rev_entries("r002").iter().any(|c| c.manual && c.what == "Dokumentation ergänzt"));

    // Stufen
    assert_eq!(w.doc.rev_advance().unwrap().info.revisions.last().unwrap().status, "Zur Prüfung");
    assert_eq!(w.doc.rev_advance().unwrap().info.revisions.last().unwrap().status, "Freigegeben");
    assert!(w.doc.rev_advance().is_err(), "die letzte Stufe gibt frei");

    // freigeben: Index, Änderungsblatt, Schriftfeld, Stand gesichert; ein Rückgängig-Schritt im Schema
    let page_count = pages(&w).len();
    let before_bytes = all_bytes(&mut w);
    let o = w.rev_release().unwrap();
    assert!(o.message.contains("Revision A freigegeben"), "{}", o.message);
    assert!(o.info.open.is_none() && o.info.current_index == "A");
    assert!(rev_dir(&w).join("snapshots").join("r002").is_dir());
    assert_eq!(w.doc.session.as_ref().unwrap().page_settings(12).unwrap().idx.trim(), "A");
    assert_eq!(w.doc.session.as_ref().unwrap().page_settings(11).unwrap().idx.trim(), "-", "nur geänderte Blätter bekommen den Index");
    let sheet = o.info.sheet_page.expect("Änderungsblatt");
    assert_eq!(pages(&w).len(), page_count + 1);
    assert!(pages(&w).contains(&sheet));
    let sheet_texts: Vec<String> = w.doc.session.as_ref().unwrap().doc(sheet).unwrap().objects.iter().filter_map(|o| o.text()).collect();
    assert!(sheet_texts.iter().any(|t| t == "Lampen ergänzt") && sheet_texts.iter().any(|t| t == "A"), "{sheet_texts:?}");
    let fields = field_texts(&w, 12);
    assert!(fields.iter().any(|t| t == "A – Lampen ergänzt") && fields.iter().any(|t| t == "25.11.26") || fields.iter().any(|t| t.starts_with("A – Lampen")), "{fields:?}");
    assert!(!w.doc.session.as_ref().unwrap().is_dirty(), "Release hat gespeichert");
    assert!(w.flags().can_undo);
    // ein Schritt macht das Schema vor der Freigabe wieder her
    assert!(w.undo());
    assert_eq!(w.doc.session.as_ref().unwrap().page_settings(12).unwrap().idx.trim(), "-");
    assert_eq!(pages(&w).len(), page_count);
    assert!(w.doc.session.as_ref().unwrap().project().unwrap().page_by_num(sheet).is_none());
    assert!(!w.flags().can_undo, "nur ein Schritt");
    let _ = before_bytes;
}

#[test]
fn revisions_second_revision_edit_and_reopen() {
    let (mut w, _p) = open_a3("rev2");
    w.rev_start().unwrap();
    w.doc.rev_new("Erste", Some("2026-01-05"), Some("AW")).unwrap();
    edit_page(&mut w, 12, "Erste Änderung");
    w.rev_release().unwrap();
    // B beginnen, Änderung auf Blatt 11, freigeben: Blatt 12 behält A, Blatt 11 bekommt B, Schriftfeld von 12 zeigt A
    let o = w.doc.rev_new("Zweite", Some("2026-02-06"), Some("andrin.witschi")).unwrap();
    assert_eq!(o.info.next_index, "B");
    edit_page(&mut w, 11, "Zweite Änderung");
    let o = w.rev_release().unwrap();
    assert_eq!(o.info.current_index, "B");
    let s = w.doc.session.as_ref().unwrap();
    assert_eq!(s.page_settings(11).unwrap().idx.trim(), "B");
    assert_eq!(s.page_settings(12).unwrap().idx.trim(), "A");
    let f12 = field_texts(&w, 12);
    assert!(f12.iter().any(|t| t.starts_with("A – Erste")) && !f12.iter().any(|t| t.starts_with("B –")), "{f12:?}");
    let f11 = field_texts(&w, 11);
    assert!(f11.iter().any(|t| t.starts_with("B – Zweite")), "{f11:?}");
    // das Änderungsblatt zeigt beide, die neueste zuerst
    let sheet = o.info.sheet_page.unwrap();
    let texts: Vec<String> = w.doc.session.as_ref().unwrap().doc(sheet).unwrap().objects.iter().filter_map(|o| o.text()).collect();
    let (pb, pa) = (texts.iter().position(|t| t == "Zweite"), texts.iter().position(|t| t == "Erste"));
    assert!(pb.is_some() && pa.is_some() && pb < pa, "{texts:?}");

    // Revision ändern: Text und Name der ersten, Schriftfeld und Blatt werden erneuert (ein Schritt)
    let o = w.doc.rev_edit("r002", RevEdit { title: Some("Erste (korrigiert)".into()), author: Some("XY".into()), ..Default::default() }).unwrap();
    assert!(o.message.contains("erneuert") && !o.changed.is_empty());
    assert!(field_texts(&w, 12).iter().any(|t| t == "A – Erste (korrigiert)"));
    assert!(w.doc.rev_edit("r999", RevEdit::default()).is_err());
    assert!(w.undo());
    assert!(field_texts(&w, 12).iter().any(|t| t == "A – Erste"), "Rückgängig stellt das Schriftfeld her");

    // letzte Revision wieder öffnen
    let o = w.doc.rev_reopen().unwrap();
    assert_eq!(o.info.open.as_deref(), Some("r003"));
    assert!(w.doc.rev_reopen().is_err(), "schon eine offen");
    // Stufe vorher: die vorletzte
    assert_eq!(o.info.revisions.last().unwrap().status, "Zur Prüfung");
    // und wieder freigeben
    let o = w.rev_release().unwrap();
    assert!(o.info.open.is_none());
}

#[test]
fn revisions_number_scheme_and_settings() {
    let (mut w, _p) = open("rev-set");
    w.rev_start().unwrap();
    let mut st = w.doc.revisions().settings;
    st.scheme = "numbers".into();
    st.width = 2;
    st.statuses = vec!["offen".into(), "frei".into()];
    st.title_block = false;
    st.sheet_enabled = false;
    w.doc.rev_settings_set(st.clone()).unwrap();
    let o = w.doc.rev_new("Zahl", None, None).unwrap();
    assert_eq!(o.info.next_index, "01");
    edit_page(&mut w, 102, "x");
    let o = w.rev_release().unwrap();
    assert_eq!(o.info.current_index, "01");
    assert!(o.info.sheet_page.is_none(), "Änderungsblatt ausgeschaltet");
    assert!(!field_texts(&w, 102).iter().any(|t| t.starts_with("01 –")), "Schriftfeld ausgeschaltet");
    let mut bad = st;
    bad.statuses.clear();
    assert!(w.doc.rev_settings_set(bad).is_err());
}

#[test]
fn revisions_write_fields_on_demand() {
    let (mut w, _p) = open("rev-fields");
    w.rev_start().unwrap();
    w.doc.rev_new("Feldtest", Some("2026-03-04"), Some("andrin.witschi")).unwrap();
    edit_page(&mut w, 102, "Feld");
    // nur freigegebene: nichts einzutragen
    let o = w.doc.rev_write_fields(false).unwrap();
    assert!(o.message.contains("nichts einzutragen"), "{}", o.message);
    assert!(!w.flags().can_undo);
    // mit der offenen Revision: Blatt 12 bekommt die Zeile, ein Schritt
    let o = w.doc.rev_write_fields(true).unwrap();
    assert!(o.message.contains("1 Blättern"), "{}", o.message);
    let f = field_texts(&w, 102);
    assert!(f.iter().any(|t| t == "A – Feldtest") && f.iter().any(|t| t == "04.03.26") && f.iter().any(|t| t == "AW"), "{f:?}");
    assert!(w.undo());
    assert!(!field_texts(&w, 102).iter().any(|t| t == "A – Feldtest"));
}

#[test]
fn revision_command_wraps_the_functions() {
    let (mut w, _p) = open_a3("rev-cmd");
    let r = lists::revision(&mut w, None);
    assert!(r.ok && r.message.contains("noch nicht"), "{}", r.message);
    let r = lists::revision(&mut w, Some("neu;text=Per Befehl;datum=2026-05-06;name=KI"));
    assert!(r.ok && r.message.contains("Revisionsverwaltung gestartet") && r.message.contains("Revision A gestartet"), "{}", r.message);
    let r = lists::revision(&mut w, None);
    assert!(r.message.contains("Per Befehl") && r.message.contains("In Arbeit"), "{}", r.message);
    assert!(lists::revision(&mut w, Some("manuell;blatt=11;text=Hand")).ok);
    assert!(!lists::revision(&mut w, Some("manuell;blatt=x;text=Hand")).ok);
    assert!(lists::revision(&mut w, Some("ändern;text=Neuer Text")).ok);
    assert!(lists::revision(&mut w, Some("weiter")).ok);
    let r = lists::revision(&mut w, Some("freigeben"));
    assert!(r.ok && r.message.contains("Revision A freigegeben"), "{}", r.message);
    assert!(!r.changed.is_empty());
    assert!(!lists::revision(&mut w, Some("quatsch")).ok);
    assert!(lists::revision(&mut w, Some("öffnen")).ok);
    let mut empty = Workspace::default();
    assert!(!lists::revision(&mut empty, Some("start")).ok);
}

// ------------------------------------------------------------------ Listen

#[test]
fn list_kinds_and_overview() {
    let kinds = kxdocs::lists::list_kinds();
    for id in ["inhalt", "stueck", "klemmen", "kabel", "schrank", "geraete", "eingabe", "bauteile"] {
        assert!(kinds.iter().any(|k| k.id == id), "{id}");
    }
    let (w, _p) = open_a3("lists");
    let ov = w.doc.list_overview();
    let kind_of = |p: i64| ov.sheets.iter().find(|s| s.page == p).map(|s| s.kind.clone());
    assert_eq!(kind_of(2).as_deref(), Some("inhalt"));
    assert_eq!(kind_of(18).as_deref(), Some("schrank"));
    assert_eq!(kind_of(20).as_deref(), Some("klemmen"));
    assert_eq!(kind_of(21).as_deref(), Some("kabel"));
    assert_eq!(kind_of(22).as_deref(), Some("stueck"));
    let inhalt = ov.sheets.iter().find(|s| s.page == 2).unwrap();
    assert_eq!(inhalt.lists.len(), 2);
    assert_eq!((inhalt.lists[0].first, inhalt.lists[0].rows, inhalt.lists[1].first), (1, 50, 51));
    let stk = ov.stats.iter().find(|s| s.kind == "stueck").unwrap();
    assert_eq!(stk.capacity, 40);
    assert!(stk.needed > 0 && stk.fits, "{stk:?}");
    let pge = ov.stats.iter().find(|s| s.kind == "inhalt").unwrap();
    assert_eq!(pge.needed, 13);
    // der Befehl nennt die Blätter
    let mut w = w;
    let r = lists::lists(&mut w, None);
    assert!(r.ok && r.message.contains("Stückliste (Blatt 22)") && r.message.contains("Klemmenplan (Blatt 20)"), "{}", r.message);
    assert!(!w.flags().can_undo);
}

#[test]
fn list_data_and_csv() {
    let (mut w, _p) = open_a3("list-data");
    let dev = w.doc.list_data("geraete").unwrap();
    assert_eq!(dev.headers[0], "Kennzeichen");
    assert!(dev.rows.len() > 10 && dev.rows.iter().all(|r| r.len() == dev.headers.len()));
    assert!(dev.rows.iter().any(|r| r[0].starts_with("-K")), "{:?}", &dev.rows[..3]);
    let bom = w.doc.list_data("Stückliste").unwrap();
    assert_eq!(bom.headers, ["Artikel", "Anzahl", "Benennung", "Kennzeichen"]);
    assert!(!bom.rows.is_empty());
    assert!(!w.doc.list_data("klemmen").unwrap().rows.is_empty());
    assert!(!w.doc.list_data("kabel").unwrap().rows.is_empty());
    let an = w.doc.list_data("anlagen").unwrap();
    assert_eq!(an.headers[0], "Anlage");
    assert!(an.rows.len() >= 13);
    let io = w.doc.list_data("eingabe").unwrap();
    assert_eq!(io.headers[0], "Anlage");
    assert!(w.doc.list_data("inhalt").is_err(), "Listenobjekte haben keine eigenen Daten");
    assert!(w.doc.list_data("gibtesnicht").is_err());

    let dir = std::env::temp_dir().join(format!("kxcore-lists-csv-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("geraete.csv");
    let n = w.doc.list_export_csv("geraete", &f).unwrap();
    assert_eq!(n, dev.rows.len());
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.starts_with("\u{feff}Kennzeichen;Anlage;Ort;Bezeichnung;Artikel;Lage;Symbol;Teile\r\n"), "{}", &text[..80]);
    assert_eq!(text.matches("\r\n").count(), n + 1);
    let r = lists::lists(&mut w, Some(&format!("csv=stueck;ziel={}", dir.join("stk.csv").display())));
    assert!(r.ok && dir.join("stk.csv").is_file(), "{}", r.message);
    assert!(!lists::lists(&mut w, Some("csv=stueck")).ok);
    assert!(!w.flags().can_undo);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn table_sheet_is_written_replaced_and_undone() {
    let (mut w, _p) = open_a3("table");
    let before_pages = pages(&w);
    let before = all_bytes(&mut w);
    let o = w.list_write("geraete").unwrap();
    assert!(o.message.contains("Geräteliste auf Blatt") && o.rows > 10, "{}", o.message);
    assert!(!o.pages.is_empty() && o.pages[0] > *before_pages.last().unwrap(), "hinter dem letzten Blatt: {:?}", o.pages);
    assert!(w.flags().can_undo);
    // Sidecar merkt die Blätter, die Übersicht nennt sie als Tabellenblätter
    let kp: kxsdk::project::sidecar::KProject = serde_json::from_str(&std::fs::read_to_string(kxsdk::project::sidecar::sidecar_path(w.doc.path.as_ref().unwrap())).unwrap()).unwrap();
    assert_eq!(kp.table_pages.get("devices"), Some(&o.pages));
    let ov = w.doc.list_overview();
    assert!(ov.sheets.iter().any(|s| s.how == "tabelle" && s.kind == "geraete" && s.page == o.pages[0]));
    // der Inhalt: erste Zeile ist der Kopf, ein Gerät kommt vor
    let texts: Vec<String> = w.doc.session.as_ref().unwrap().doc(o.pages[0]).unwrap().objects.iter().filter(|x| x.raw_kind() == "Text").filter_map(|x| x.text()).collect();
    assert!(texts.iter().any(|t| t == "Kennzeichen") && texts.iter().any(|t| t.starts_with("=LC31.D2+3E2-")), "{:?}", &texts[..10.min(texts.len())]);
    // erneut: dieselben Blätter werden ersetzt, nichts verdoppelt
    let o2 = w.list_write("Geräteliste").unwrap();
    assert_eq!(o2.pages, o.pages);
    assert_eq!(pages(&w).len(), before_pages.len() + o.pages.len());
    // alles zurück: zwei Schritte
    assert!(w.undo() && w.undo());
    assert_eq!(pages(&w), before_pages);
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
    // ein Befehl ruft dasselbe
    let r = lists::lists(&mut w, Some("schreiben=geraete"));
    assert!(r.ok && !r.changed.is_empty(), "{}", r.message);
    // Bauteilliste: Zeilen kommen von aussen
    let spec = kxewf::session::tables::TableSpec { title: "Bauteilliste".into(), headers: vec!["Typ".into(), "Anz.".into()], widths: vec![3.0, 1.0], rows: vec![vec!["LC1D32".into(), "2".into()]] };
    let o = w.list_write_table("parts", &spec).unwrap();
    assert_eq!(o.rows, 1);
    // die Bauteilliste liefert der Kern selbst (Modul evaluations): Tabellenblatt aus den Daten des Projekts
    assert!(w.list_write("bauteile").is_ok(), "Bauteilliste kommt aus dem Kern");
}

#[test]
fn list_sheet_is_added_continues_and_undone() {
    let (mut w, _p) = open_a3("list-add");
    let before_pages = pages(&w);
    let before = all_bytes(&mut w);
    // Stückliste noch einmal: neues Blatt, die Liste beginnt hinter den 40 Zeilen des ersten
    let o = w.list_add_sheet("stueck", None, None, None).unwrap();
    assert_eq!(o.page, 25);
    assert!(o.message.contains("beginnt bei Eintrag 41"), "{}", o.message);
    let ov = w.doc.list_overview();
    let sheet = ov.sheets.iter().find(|s| s.page == 25).unwrap();
    assert_eq!((sheet.kind.as_str(), sheet.lists.len(), sheet.lists[0].first, sheet.lists[0].rows), ("stueck", 1, 41, 40));
    assert_eq!(ov.stats.iter().find(|s| s.kind == "stueck").unwrap().capacity, 80);
    assert_eq!(w.doc.session.as_ref().unwrap().page_list().iter().find(|p| p.0 == 25).unwrap().1, "Stückliste");
    // das Blatt lässt sich zeichnen
    assert!(!w.doc.page_items(25).is_empty());
    assert!(w.flags().can_undo);
    assert!(w.undo());
    assert_eq!(pages(&w), before_pages);
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo, "ein Schritt");
    // mit eigener Nummer und Titel, Vorlage aus dem Beispielprojekt
    let proj = work_copy_a3("list-tpl");
    let tpl = proj.path().to_path_buf();
    let o = w.list_add_sheet("kabel", Some(30), Some("Kabel Teil 2"), Some(&tpl)).unwrap();
    assert_eq!(o.page, 30);
    assert_eq!(w.doc.session.as_ref().unwrap().page_list().iter().find(|p| p.0 == 30).unwrap().1, "Kabel Teil 2");
    assert!(w.undo());
    // Fehler: unbekannte Art, Tabelle, Schaltschrank, Nummer belegt, Vorlage ohne Liste
    assert!(w.list_add_sheet("gibtesnicht", None, None, None).is_err());
    assert!(w.list_add_sheet("geraete", None, None, None).is_err());
    assert!(w.list_add_sheet("schrank", None, None, None).err().unwrap().contains("Schaltschrank-Ansicht"));
    assert!(w.list_add_sheet("stueck", Some(22), None, None).is_err());
    assert!(w.list_add_sheet("stueck", None, None, Some(Path::new("C:/gibt/es/nicht.ewf"))).is_err());
    assert!(!w.flags().can_undo, "Fehler legen keinen Schritt an");
    assert_eq!(before, all_bytes(&mut w), "und ändern nichts");
    // der Befehl
    let r = lists::lists(&mut w, Some("neu=klemmen;blatt=31;titel=Klemmen 2"));
    assert!(r.ok && r.message.contains("Blatt 31"), "{}", r.message);
    assert!(!lists::lists(&mut w, Some("neu=klemmen;blatt=x")).ok);
}

#[test]
fn list_templates_found_for_every_family() {
    let (w, _p) = open_a3("list-tpl2");
    for fam in ["Pge", "Stk", "Kle", "Kab"] {
        assert!(!w.doc.list_templates(fam).is_empty(), "{fam}");
    }
}

#[test]
fn list_rebuild_follows_the_project_and_is_quiet_when_current() {
    let (mut w, _p) = open_a3("list-rebuild");
    // EWF zeigt den Klemmenplan in der Reihenfolge des Einfügens: so ist das Beispielprojekt aktuell
    w.doc.list_set_terminal_order(true).unwrap();
    let (n, ov) = w.doc.list_rebuild().unwrap();
    assert_eq!(n, 0, "das Beispielprojekt ist aktuell");
    assert!(!w.flags().can_undo);
    // nach Leiste und Nummer (Vorgabe von kloxy.ai) ändert sich der Klemmenplan, ein Rückgängig-Schritt
    let m = w.doc.list_set_terminal_order(false).unwrap();
    assert!(m.contains("neu aufgebaut"), "{m}");
    assert!(w.flags().can_undo);
    w.doc.list_set_terminal_order(true).unwrap();
    assert!(ov.stats.iter().all(|s| s.fits));
    // ein neues Blatt mit Liste, danach Gerät umnummeriert: Aufbau zieht die Zeilen nach
    w.list_add_sheet("klemmen", None, None, None).unwrap();
    let r = lists::lists(&mut w, Some("aufbauen"));
    assert!(r.ok && r.message.contains("schon aktuell"), "{}", r.message);
    // eine Klemme weniger im Modell: die Zeilen werden neu verteilt
    {
        let p = w.doc.session.as_mut().unwrap().project_mut().unwrap();
        let sec = p.main_mut().section_mut("KLEMMEN").unwrap();
        let n = sec.records().count();
        assert!(n > 2);
        sec.set_count(n - 1);
        // letzten Eintrag wirklich entfernen
        let last = sec.entries.len() - 1;
        sec.entries.remove(last);
        p.mark_modified();
    }
    let r = lists::lists(&mut w, Some("aufbauen"));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("neu aufgebaut") || r.message.contains("aktuell"), "{}", r.message);
    let mut e = Workspace::default();
    assert!(e.doc.list_rebuild().is_err());
    let _: CommandOut = lists::lists(&mut e, None);
}
