//! Tests of the revisions and lists (module `lists`). Work on a copy of the sample project.

use kxcore::lists;
use kxcore::{InputEv, Workspace};
use kxdocs::revisions::RevEdit;
use std::path::PathBuf;

/// Working copy of the Mehrzweckhalle Nord; hold it as `proj`, it is deleted on drop.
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

/// The sample as an EWF project: list sheets are recorded in its project file and the terminal order "as inserted" exists only there.
fn open_ewf(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open_ewf(proj.path()); // needs the project file (`kp`) of an EWF project
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

/// Foreign data (Schema_A3): only for the list sheets of another program, which the sample cannot show.
fn open_a3(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = kxtest::Projekt::schema_a3(&format!("lists-{tag}"));
    let w = Workspace::open_ewf(proj.path()); // needs the project file (`kp`) of an EWF project: list sheets of another program
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

fn pages(w: &Workspace) -> Vec<i64> {
    w.doc.page_nums().into_iter().collect()
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums = pages(w);
    nums.into_iter().map(|n| w.doc.page_bytes(n).0).collect()
}

fn rev_dir(w: &Workspace) -> PathBuf {
    kxsdk::editing::locks::locks_path(w.doc.path.as_ref().unwrap()).parent().unwrap().to_path_buf()
}

/// Adds a text to the sheet (a real change against the saved state).
fn edit_page(w: &mut Workspace, page: i64, text: &str) {
    crate::zeichnen::hilfe::add_text(w, page, [120.0, 60.0], text, 9.0);
}

/// The revision index of a sheet (`-` before the first revision).
fn index_of(w: &Workspace, page: i64) -> String {
    let index = w.doc.sheet_id(page).and_then(|id| w.doc.book()?.head(id)).expect("sheet").index;
    if index.trim().is_empty() {
        "-".into()
    } else {
        index.trim().to_string()
    }
}

fn field_texts(w: &Workspace, page: i64) -> Vec<String> {
    kxmodel::form::free_fields(&w.doc.model(page).unwrap()).into_iter().map(|f| f.text).collect()
}

/// A sheet of every list kind, from the app's own command: the sample has none.
fn add_list_sheets(w: &mut Workspace) {
    for (kind, page) in [("inhalt", 110), ("stueck", 111), ("klemmen", 112), ("kabel", 113)] {
        w.list_add_sheet(kind, Some(page), None, None).unwrap_or_else(|e| panic!("{kind}: {e}"));
    }
}

// ------------------------------------------------------------------ Revisions

#[test]
fn revisions_start_new_refresh_release() {
    let (mut w, _p) = open("rev");
    let info = w.doc.revisions();
    assert!(info.available && !info.tracking && info.revisions.is_empty());
    // a new revision without management: error
    assert!(w.doc.rev_new("x", None, None).is_err());

    let o = w.rev_start().unwrap();
    assert!(o.info.tracking && o.info.revisions.len() == 1 && o.info.revisions[0].frozen && o.info.revisions[0].index == "-");
    assert!(rev_dir(&w).join("revisions.json").is_file());
    assert!(rev_dir(&w).join("snapshots").join("r001").is_dir());
    assert!(w.rev_start().is_err(), "läuft schon");

    // a new revision with text, date, name
    let o = w.doc.rev_new("Lampen ergänzt", Some("2026-11-25"), Some("andrin.witschi")).unwrap();
    assert_eq!(o.info.open.as_deref(), Some("r002"));
    assert_eq!(o.info.next_index, "A");
    let r = o.info.revisions.last().unwrap();
    assert_eq!((r.index.as_str(), r.title.as_str(), r.date.as_str(), r.author.as_str(), r.status.as_str(), r.frozen), ("A", "Lampen ergänzt", "2026-11-25", "andrin.witschi", "In Arbeit", false));
    assert!(w.doc.rev_new("zweite", None, None).is_err(), "nur eine offene Revision");
    // the file has the same format as in the old program
    let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(rev_dir(&w).join("revisions.json")).unwrap()).unwrap();
    assert_eq!(raw["revisions"][1]["index"], "A");
    assert_eq!(raw["settings"]["scheme"], "letters");

    // no change: nothing recorded
    let o = w.doc.rev_refresh().unwrap();
    assert!(o.message.starts_with("0 Änderungen"), "{}", o.message);

    // a change on sheet 102 and a hand-written entry
    edit_page(&mut w, 102, "Neu eingebaut");
    let o = w.doc.rev_refresh().unwrap();
    let entries = w.doc.rev_entries("r002");
    assert!(!entries.is_empty() && entries.iter().all(|c| c.page == 102), "{entries:?} / {}", o.message);
    w.doc.rev_add_manual(0, "Dokumentation ergänzt", None).unwrap();
    assert!(w.doc.rev_add_manual(999, "x", None).is_err() && w.doc.rev_add_manual(102, " ", None).is_err());
    // refreshing keeps the hand-written entry
    w.doc.rev_refresh().unwrap();
    assert!(w.doc.rev_entries("r002").iter().any(|c| c.manual && c.what == "Dokumentation ergänzt"));

    // stages
    assert_eq!(w.doc.rev_advance().unwrap().info.revisions.last().unwrap().status, "Zur Prüfung");
    assert_eq!(w.doc.rev_advance().unwrap().info.revisions.last().unwrap().status, "Freigegeben");
    assert!(w.doc.rev_advance().is_err(), "die letzte Stufe gibt frei");

    // release: index, change sheet, title block, state saved; one undo step in the schematic
    let page_count = pages(&w).len();
    let o = w.rev_release().unwrap();
    assert!(o.message.contains("Revision A freigegeben"), "{}", o.message);
    assert!(o.info.open.is_none() && o.info.current_index == "A");
    assert!(rev_dir(&w).join("snapshots").join("r002").is_dir());
    assert_eq!(index_of(&w, 102), "A");
    assert_eq!(index_of(&w, 101), "-", "nur geänderte Blätter bekommen den Index");
    let sheet = o.info.sheet_page.expect("Änderungsblatt");
    assert_eq!(pages(&w).len(), page_count + 1);
    assert!(pages(&w).contains(&sheet));
    let sheet_texts: Vec<String> = crate::zeichnen::hilfe::sheet_texts(&w, sheet);
    assert!(sheet_texts.iter().any(|t| t == "Lampen ergänzt") && sheet_texts.iter().any(|t| t == "A"), "{sheet_texts:?}");
    let fields = field_texts(&w, 102);
    assert!(fields.iter().any(|t| t == "A – Lampen ergänzt") && fields.iter().any(|t| t == "25.11.26") || fields.iter().any(|t| t.starts_with("A – Lampen")), "{fields:?}");
    assert!(!w.doc.is_dirty(), "Release hat gespeichert");
    assert!(w.flags().can_undo);
    // one step restores the schematic as before the release
    assert!(w.undo());
    assert_eq!(index_of(&w, 102), "-");
    assert_eq!(pages(&w).len(), page_count);
    assert!(!w.doc.page_nums().contains(&sheet));
    assert!(crate::zeichnen::hilfe::sheet_texts(&w, 102).iter().any(|t| t == "Neu eingebaut"), "nur ein Schritt: die Änderung davor bleibt");
}

#[test]
fn revisions_second_revision_edit_and_reopen() {
    let (mut w, _p) = open("rev2");
    w.rev_start().unwrap();
    w.doc.rev_new("Erste", Some("2026-01-05"), Some("AW")).unwrap();
    edit_page(&mut w, 102, "Erste Änderung");
    w.rev_release().unwrap();
    // begin B, change on sheet 101, release: sheet 102 keeps A, sheet 101 gets B, the title block of 102 shows A
    let o = w.doc.rev_new("Zweite", Some("2026-02-06"), Some("andrin.witschi")).unwrap();
    assert_eq!(o.info.next_index, "B");
    edit_page(&mut w, 101, "Zweite Änderung");
    let o = w.rev_release().unwrap();
    assert_eq!(o.info.current_index, "B");
    assert_eq!(index_of(&w, 101), "B");
    assert_eq!(index_of(&w, 102), "A");
    let f102 = field_texts(&w, 102);
    assert!(f102.iter().any(|t| t.starts_with("A – Erste")) && !f102.iter().any(|t| t.starts_with("B –")), "{f102:?}");
    let f101 = field_texts(&w, 101);
    assert!(f101.iter().any(|t| t.starts_with("B – Zweite")), "{f101:?}");
    // the change sheet shows both, the newest first
    let sheet = o.info.sheet_page.unwrap();
    let texts: Vec<String> = crate::zeichnen::hilfe::sheet_texts(&w, sheet);
    let (pb, pa) = (texts.iter().position(|t| t == "Zweite"), texts.iter().position(|t| t == "Erste"));
    assert!(pb.is_some() && pa.is_some() && pb < pa, "{texts:?}");

    // edit a revision: text and name of the first, title block and sheet are renewed (one step)
    let o = w.doc.rev_edit("r002", RevEdit { title: Some("Erste (korrigiert)".into()), author: Some("XY".into()), ..Default::default() }).unwrap();
    assert!(o.message.contains("erneuert") && !o.changed.is_empty());
    assert!(field_texts(&w, 102).iter().any(|t| t == "A – Erste (korrigiert)"));
    assert!(w.doc.rev_edit("r999", RevEdit::default()).is_err());
    assert!(w.undo());
    assert!(field_texts(&w, 102).iter().any(|t| t == "A – Erste"), "Rückgängig stellt das Schriftfeld her");

    // reopen the last revision
    let o = w.doc.rev_reopen().unwrap();
    assert_eq!(o.info.open.as_deref(), Some("r003"));
    assert!(w.doc.rev_reopen().is_err(), "schon eine offen");
    // the stage before: the one but last
    assert_eq!(o.info.revisions.last().unwrap().status, "Zur Prüfung");
    // and release again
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
    // released ones only: nothing to write
    let before = w.doc.model(102).unwrap();
    let o = w.doc.rev_write_fields(false).unwrap();
    assert!(o.message.contains("nichts einzutragen"), "{}", o.message);
    assert_eq!(w.doc.model(102).unwrap(), before);
    // with the open revision: sheet 102 gets the line, one step
    let o = w.doc.rev_write_fields(true).unwrap();
    assert!(o.message.contains("1 Blättern"), "{}", o.message);
    let f = field_texts(&w, 102);
    assert!(f.iter().any(|t| t == "A – Feldtest") && f.iter().any(|t| t == "04.03.26") && f.iter().any(|t| t == "AW"), "{f:?}");
    assert!(w.undo());
    assert!(!field_texts(&w, 102).iter().any(|t| t == "A – Feldtest"));
}

#[test]
fn revision_command_wraps_the_functions() {
    let (mut w, _p) = open("rev-cmd");
    let r = lists::revision(&mut w, None);
    assert!(r.ok && r.message.contains("noch nicht"), "{}", r.message);
    let r = lists::revision(&mut w, Some("neu;text=Per Befehl;datum=2026-05-06;name=KI"));
    assert!(r.ok && r.message.contains("Revisionsverwaltung gestartet") && r.message.contains("Revision A gestartet"), "{}", r.message);
    let r = lists::revision(&mut w, None);
    assert!(r.message.contains("Per Befehl") && r.message.contains("In Arbeit"), "{}", r.message);
    assert!(lists::revision(&mut w, Some("manuell;blatt=101;text=Hand")).ok);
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

// ------------------------------------------------------------------ Lists

#[test]
fn list_kinds_and_overview() {
    let kinds = kxdocs::lists::list_kinds();
    for id in ["inhalt", "stueck", "klemmen", "kabel", "schrank", "geraete", "eingabe", "bauteile"] {
        assert!(kinds.iter().any(|k| k.id == id), "{id}");
    }
    let (mut w, _p) = open_ewf("lists");
    assert!(w.doc.list_overview().sheets.is_empty(), "das Beispielprojekt hat keine Listenblätter");
    add_list_sheets(&mut w);
    let housing = w.doc.cabinet_housings().first().expect("ein Gehäuse in der Bibliothek").id.clone();
    w.cabinet_add("9Z9", &housing, Some(114), None).expect("Schaltschrank-Ansicht");
    let ov = w.doc.list_overview();
    let sheet = |p: i64| ov.sheets.iter().find(|s| s.page == p).unwrap_or_else(|| panic!("Blatt {p} ist kein Listenblatt"));
    for (page, kind) in [(110, "inhalt"), (111, "stueck"), (112, "klemmen"), (113, "kabel"), (114, "schrank")] {
        assert_eq!(sheet(page).kind, kind, "Blatt {page}");
    }
    let stat = |kind: &str| ov.stats.iter().find(|s| s.kind == kind).unwrap_or_else(|| panic!("keine Zahlen für {kind}"));
    let inhalt = sheet(110);
    assert_eq!(inhalt.lists.len(), 1);
    assert_eq!((inhalt.lists[0].first, inhalt.lists[0].rows), (1, stat("inhalt").capacity));
    let stk = stat("stueck");
    assert_eq!(stk.capacity, sheet(111).lists[0].rows);
    assert!(stk.needed > 0 && stk.fits, "{stk:?}");
    assert_eq!(stat("inhalt").needed, pages(&w).len(), "das Inhaltsverzeichnis führt jedes Blatt");
    // the overview names the sheets and changes nothing
    let before = all_bytes(&mut w);
    let named: Vec<(i64, String)> = w.doc.list_overview().sheets.iter().map(|s| (s.page, s.kind_title.clone())).collect();
    assert!(named.contains(&(111, "Stückliste".into())) && named.contains(&(112, "Klemmenplan".into())), "{named:?}");
    assert_eq!(before, all_bytes(&mut w), "die Übersicht ändert nichts");
}

#[test]
fn list_sheets_of_a_foreign_schematic_are_recognized_by_kind() {
    // fremd: the list sheets of another program (two lists on the contents sheet, a cabinet view drawn there) cannot be drawn by the app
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
    assert_eq!(pge.needed, pages(&w).len());
}

#[test]
fn list_data_and_csv() {
    let (mut w, _p) = open("list-data");
    let dev = w.doc.list_data("geraete").unwrap();
    assert_eq!(dev.headers[0], "Kennzeichen");
    assert!(dev.rows.len() > 10 && dev.rows.iter().all(|r| r.len() == dev.headers.len()));
    assert!(dev.rows.iter().any(|r| r[0] == "-102Q2"), "{:?}", &dev.rows[..3]);
    let bom = w.doc.list_data("Stückliste").unwrap();
    assert_eq!(bom.headers, ["Artikel", "Anzahl", "Benennung", "Kennzeichen"]);
    assert!(!bom.rows.is_empty());
    assert!(!w.doc.list_data("klemmen").unwrap().rows.is_empty());
    assert!(!w.doc.list_data("kabel").unwrap().rows.is_empty());
    let an = w.doc.list_data("anlagen").unwrap();
    assert_eq!(an.headers[0], "Anlage");
    assert!(an.rows.len() >= pages(&w).len(), "mindestens eine Zeile je Blatt");
    let io = w.doc.list_data("eingabe").unwrap();
    assert_eq!(io.headers[0], "Anlage");
    let toc = w.doc.list_data("inhalt").unwrap();
    assert_eq!(toc.headers[0], "Blatt");
    assert_eq!(toc.rows.len(), pages(&w).len(), "the contents list every sheet");
    assert!(w.doc.list_data("gibtesnicht").is_err());

    let dir = kxtest::Temp::new("lists-csv");
    let f = dir.join("geraete.csv");
    let n = w.doc.list_export_csv("geraete", &f).unwrap();
    assert_eq!(n, dev.rows.len());
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.starts_with("\u{feff}Kennzeichen;Anlage;Ort;Bezeichnung;Artikel;Lage;Symbol;Teile\r\n"), "{}", &text[..80]);
    assert_eq!(text.matches("\r\n").count(), n + 1);
    let target = dir.join("stk.csv");
    let n = w.doc.list_export_csv("stueck", &target).unwrap();
    assert!(target.is_file() && n > 0);
    assert!(!w.flags().can_undo);
}

#[test]
fn table_sheet_is_written_replaced_and_undone() {
    let (mut w, _p) = open_ewf("table");
    let before_pages = pages(&w);
    let before = all_bytes(&mut w);
    let o = w.list_write("geraete").unwrap();
    assert!(o.message.contains("Geräteliste auf Blatt") && o.rows > 10, "{}", o.message);
    assert!(!o.pages.is_empty() && o.pages[0] > *before_pages.last().unwrap(), "hinter dem letzten Blatt: {:?}", o.pages);
    assert!(w.flags().can_undo);
    // the project records remember the sheets, the overview names them as table sheets
    assert_eq!(w.doc.kp.as_ref().unwrap().table_pages.get("devices"), Some(&o.pages));
    let ov = w.doc.list_overview();
    assert!(ov.sheets.iter().any(|s| s.how == "tabelle" && s.kind == "geraete" && s.page == o.pages[0]));
    // the content: the first row is the head, a device occurs
    let texts: Vec<String> = crate::zeichnen::hilfe::sheet_texts(&w, o.pages[0]);
    assert!(texts.iter().any(|t| t == "Kennzeichen") && texts.iter().any(|t| t == "=L01+TZ01-102Q2"), "{:?}", &texts[..10.min(texts.len())]);
    // again: the same sheets are replaced, nothing doubled
    let o2 = w.list_write("Geräteliste").unwrap();
    assert_eq!(o2.pages, o.pages);
    assert_eq!(pages(&w).len(), before_pages.len() + o.pages.len());
    // all back: two steps
    assert!(w.undo() && w.undo());
    assert_eq!(pages(&w), before_pages);
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo);
    let r = w.list_write("geraete").unwrap();
    assert!(!r.changed.is_empty());
    // a parts list: the rows come from outside
    let spec = kxewf::session::tables::TableSpec {
        title: "Bauteilliste".into(),
        headers: vec!["Typ".into(), "Anz.".into()],
        widths: vec![3.0, 1.0],
        rows: vec![vec!["LC1D32".into(), "2".into()]],
        ..Default::default()
    };
    let o = w.list_write_table("parts", &spec).unwrap();
    assert_eq!(o.rows, 1);
}

#[test]
fn list_sheet_is_added_continues_and_undone() {
    let (mut w, _p) = open_ewf("list-add");
    let before_pages = pages(&w);
    let before = all_bytes(&mut w);
    // the first parts list sheet takes the number after the last sheet
    let first = w.list_add_sheet("stueck", None, None, None).unwrap();
    assert_eq!(first.page, before_pages.last().unwrap() + 1);
    // the same again: a new sheet, the list begins behind the rows of the first
    let rows = w.doc.list_overview().stats.iter().find(|s| s.kind == "stueck").unwrap().capacity;
    let o = w.list_add_sheet("stueck", None, None, None).unwrap();
    assert_eq!(o.page, first.page + 1);
    assert!(o.message.contains(&format!("beginnt bei Eintrag {}", rows + 1)), "{}", o.message);
    let ov = w.doc.list_overview();
    let sheet = ov.sheets.iter().find(|s| s.page == o.page).unwrap();
    assert_eq!((sheet.kind.as_str(), sheet.lists.len(), sheet.lists[0].first, sheet.lists[0].rows), ("stueck", 1, rows + 1, rows));
    assert_eq!(ov.stats.iter().find(|s| s.kind == "stueck").unwrap().capacity, 2 * rows);
    assert_eq!(w.doc.book_pages().iter().find(|p| p.0 == o.page).unwrap().1, "Stückliste");
    // the sheet can be drawn
    assert!(!w.doc.page_items(o.page).is_empty());
    assert!(w.undo());
    assert_eq!(pages(&w), [before_pages.clone(), vec![first.page]].concat());
    assert!(w.undo());
    assert_eq!(pages(&w), before_pages);
    assert_eq!(before, all_bytes(&mut w));
    assert!(!w.flags().can_undo, "ein Schritt je Blatt");
    // with an own number and title, template from another project with such a list sheet
    let (mut other, tpl_proj) = open_ewf("list-tpl");
    other.list_add_sheet("kabel", None, None, None).unwrap();
    other.save().unwrap();
    let tpl = tpl_proj.path().to_path_buf();
    let o = w.list_add_sheet("kabel", Some(30), Some("Kabel Teil 2"), Some(&tpl)).unwrap();
    assert_eq!(o.page, 30);
    assert_eq!(w.doc.book_pages().iter().find(|p| p.0 == 30).unwrap().1, "Kabel Teil 2");
    assert!(w.undo());
    // errors: unknown kind, table, cabinet, number taken, template without a list
    assert!(w.list_add_sheet("gibtesnicht", None, None, None).is_err());
    assert!(w.list_add_sheet("geraete", None, None, None).is_err());
    assert!(w.list_add_sheet("schrank", None, None, None).err().unwrap().contains("Schaltschrank-Ansicht"));
    assert!(w.list_add_sheet("stueck", Some(102), None, None).is_err());
    assert!(w.list_add_sheet("stueck", None, None, Some(std::path::Path::new("C:/gibt/es/nicht.ewf"))).is_err());
    assert!(!w.flags().can_undo, "Fehler legen keinen Schritt an");
    assert_eq!(before, all_bytes(&mut w), "und ändern nichts");
    let o = w.list_add_sheet("klemmen", Some(31), Some("Klemmen 2"), None).unwrap();
    assert_eq!(o.page, 31);
}

#[test]
fn list_templates_found_for_every_family() {
    let (mut w, _p) = open_ewf("list-tpl2");
    // the sample has no list sheet to serve as a template yet: with one of every kind in the saved project there is
    add_list_sheets(&mut w);
    w.save().unwrap();
    for fam in ["Pge", "Stk", "Kle", "Kab"] {
        assert!(!w.doc.list_templates(fam).is_empty(), "{fam}");
    }
}

#[test]
fn list_rebuild_follows_the_project_and_is_quiet_when_current() {
    let (mut w, _p) = open_ewf("list-rebuild");
    w.list_add_sheet("klemmen", Some(112), None, None).unwrap();
    // as inserted (EWF) first, so the terminal plan is current
    w.doc.list_set_terminal_order(true).unwrap();
    let before = all_bytes(&mut w);
    let (n, ov) = w.doc.list_rebuild().unwrap();
    assert_eq!(n, 0, "die Listen sind aktuell");
    assert_eq!(before, all_bytes(&mut w), "und bleiben unverändert");
    // a renumbered terminal keeps its row as inserted, by strip and number (default of kloxy.ai) it moves: one undo step
    let first = w.doc.list_data("klemmen").unwrap().refs[0].syms.clone();
    w.doc.list_set(kxdocs::lists::ListField::Klemme, &first, "99").unwrap();
    assert_eq!(w.doc.list_rebuild().unwrap().0, 0, "die Listen folgen der Änderung schon");
    let m = w.doc.list_set_terminal_order(false).unwrap();
    assert!(m.contains("neu aufgebaut"), "{m}");
    assert!(w.flags().can_undo);
    w.doc.list_set_terminal_order(true).unwrap();
    assert!(ov.stats.iter().filter(|s| s.kind == "klemmen").all(|s| s.fits));
    // a new sheet with a list: the rebuild brings its rows up to date
    w.list_add_sheet("klemmen", Some(113), None, None).unwrap();
    assert_eq!(w.doc.list_rebuild().unwrap().0, 0, "schon aktuell");
    // one terminal less in the model: the rows are spread anew
    let x2 = w.doc.model(102).unwrap().devices.iter().find(|d| d.tag() == "-102X2").expect("terminal -102X2").symbol;
    w.select_ids(102, [x2]);
    assert!(kxcore::exec(&mut w, "mod.delete").ok);
    assert!(w.doc.list_rebuild().is_ok());
    let mut e = Workspace::default();
    assert!(e.doc.list_rebuild().is_err());
}

#[test]
fn a_table_sheet_saved_and_undone_can_be_written_again() {
    let (mut w, _p) = open("table-saved");
    let before_pages = pages(&w);
    let o = w.list_write("geraete").unwrap();
    w.save().unwrap();
    assert!(w.undo());
    assert_eq!(pages(&w), before_pages);
    w.save().unwrap();
    let again = w.list_write("geraete").unwrap();
    assert_eq!(again.pages, o.pages);
}

#[test]
fn the_table_of_contents_is_a_table_sheet_on_a_kloxy_project() {
    let _settings = kxcore::settings::SettingsHere::enter();
    crate::projekt::twin::switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("lists-contents");
    let _firma = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = Workspace::open(p.path());
    assert!(w.doc.kloxy.is_some(), "{:?}", w.doc.error);
    let before = w.doc.page_nums().len();
    let out = w.list_add_sheet("inhalt", None, None, None).unwrap_or_else(|e| panic!("inhalt: {e}"));
    assert_eq!(w.doc.page_nums().len(), before + 1);
    let on_sheet: Vec<String> = w.doc.model(out.page).expect("the new sheet").texts.iter().map(|t| t.text.clone()).collect();
    let title = w.info().pages.iter().find(|pg| pg.num == 102).map(|pg| pg.title.clone()).unwrap_or_default();
    assert!(!title.is_empty() && on_sheet.iter().any(|t| t.contains(&title)), "the contents name the title of sheet 102: {title} in {on_sheet:?}");
}
