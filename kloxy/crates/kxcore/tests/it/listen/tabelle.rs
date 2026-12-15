//! Reiter „Listen“: Tabellen mit Verweisen, Bearbeiten in der Tabelle mit
//! denselben Kernfunktionen wie im Blatt, Klemmenplan nach Leiste und Nummer, eigene Listenblätter ohne fremde Vorlage,
//! Blätter ergänzen, Excel. Am Beispielprojekt Mehrzweckhalle Nord (eigenes Projekt), mit eigenem Firmenordner.

use kxcore::Workspace;
use kxdocs::lists::ListField;
use std::path::{Path, PathBuf};

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn demo(tag: &str) -> (Workspace, PathBuf) {
    demo_with(tag, false)
}

/// The same as an EWF project: list sheets are recorded in its project file and the terminal order "as inserted" exists only there.
fn demo_ewf(tag: &str) -> (Workspace, PathBuf) {
    demo_with(tag, true)
}

fn demo_with(tag: &str, ewf: bool) -> (Workspace, PathBuf) {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = std::env::temp_dir().join(format!("kxcore-listen-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.kx.json"), dir.join("Mehrzweckhalle_Nord.kx.json")).unwrap();
    let path = dir.join("Mehrzweckhalle_Nord.ewf");
    let w = if ewf { Workspace::open_ewf(&path) } else { Workspace::open(&path) }; // needs the project file (`kp`) of an EWF project, see `demo_ewf`
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, dir)
}

fn natural(s: &str) -> Vec<(u8, String, u64)> {
    kxewf::session::listrows::natural_key(s)
}

#[test]
fn the_terminal_table_is_sorted_by_strip_and_number_and_every_row_points_to_its_terminal() {
    let (mut w, _d) = demo_ewf("klemmen");
    assert!(w.doc.list_terminals_sorted(), "Vorgabe: nach Leiste und Nummer");
    let d = w.doc.list_data("klemmen").unwrap();
    assert!(d.rows.len() > 10, "{} Klemmen", d.rows.len());
    assert_eq!(d.refs.len(), d.rows.len());
    assert_eq!(d.edit[1], Some(ListField::Klemme));
    for r in d.rows.windows(2) {
        assert!((natural(&r[0][0]), natural(&r[0][1])) <= (natural(&r[1][0]), natural(&r[1][1])), "{:?} vor {:?}", &r[0][..2], &r[1][..2]);
    }
    assert!(d.refs.iter().all(|r| r.page > 0 && r.syms.len() == 1), "jede Zeile hat ihr Blatt");
    // wie eingefügt (EWF): andere Reihenfolge, gleiche Zeilen; die Wahl steht in der Projektdatei
    w.doc.list_set_terminal_order(true).unwrap();
    let e = w.doc.list_data("klemmen").unwrap();
    let (mut a, mut b) = (d.rows.clone(), e.rows.clone());
    a.sort();
    b.sort();
    assert_eq!(a, b);
    assert!(!w.doc.list_terminals_sorted());
    w.doc.list_set_terminal_order(false).unwrap();
    assert_eq!(w.doc.list_data("klemmen").unwrap().rows, d.rows);
}

#[test]
fn changing_a_terminal_number_in_the_table_changes_the_sheet_and_is_one_undo_step() {
    let (mut w, _d) = demo("nummer");
    let d = w.doc.list_data("klemmen").unwrap();
    let i = d.rows.iter().position(|r| r[1] != "99").unwrap();
    let r = d.refs[i].clone();
    let msg = w.doc.list_set(ListField::Klemme, &r.syms, "99").unwrap();
    assert!(msg.contains("1 Objekt"), "{msg}");
    let after = w.doc.list_data("klemmen").unwrap();
    let j = after.refs.iter().position(|x| x == &r).unwrap();
    assert_eq!(after.rows[j][1], "99", "Tabelle zeigt die neue Nummer");
    // im Blatt: der Anschlusstext der Klemme
    let m = w.doc.model(r.page).unwrap();
    let dev = m.devices.iter().find(|x| x.placement == Some(r.syms[0])).unwrap();
    assert_eq!(dev.pins[0].name, "99");
    w.undo();
    assert_eq!(w.doc.list_data("klemmen").unwrap().rows, d.rows, "ein Rückgängig-Schritt");
    assert!(w.doc.list_set(ListField::Klemme, &r.syms, " ").is_err(), "leere Nummer abgewiesen");
}

#[test]
fn setting_the_article_of_several_devices_at_once_updates_device_list_and_parts_list() {
    let (mut w, _d) = demo("typ");
    let d = w.doc.list_data("geraete").unwrap();
    assert_eq!(d.edit[4], Some(ListField::Typ));
    let syms: Vec<kxmodel::PlacementId> = d.refs.iter().take(3).map(|r| r.syms[0]).collect();
    assert_eq!(syms.len(), 3);
    w.doc.list_set(ListField::Typ, &syms, "KX-TEST-1").unwrap();
    let st = w.doc.list_data("stueck").unwrap();
    let row = st.rows.iter().position(|r| r[0] == "KX-TEST-1").expect("Stückliste kennt den Typ");
    assert_eq!(st.rows[row][1], "3");
    // in der Stückliste umbenennen: alle drei Geräte bekommen den neuen Typ
    let all = st.refs[row].syms.clone();
    w.doc.list_set(ListField::Typ, &all, "KX-TEST-2").unwrap();
    let st = w.doc.list_data("stueck").unwrap();
    assert!(!st.rows.iter().any(|r| r[0] == "KX-TEST-1"));
    assert_eq!(st.rows.iter().find(|r| r[0] == "KX-TEST-2").unwrap()[1], "3");
    let g = w.doc.list_data("geraete").unwrap();
    assert_eq!(g.rows.iter().filter(|r| r[4] == "KX-TEST-2").count(), 3);
}

#[test]
fn own_list_sheets_without_a_foreign_template_and_fill_adds_sheets_until_all_fits() {
    // ohne Grundsymbole und ohne Listenblatt im Projekt: Formular und Liste kommen vom Programm selbst
    let (mut w, dir) = demo_ewf("blatt");
    let r = w.list_add_sheet("klemmen", Some(950), None, None).unwrap();
    assert_eq!(r.page, 950);
    let ov = w.doc.list_overview();
    let s = ov.sheets.iter().find(|s| s.page == 950).expect("Listenblatt erkannt");
    assert_eq!(s.kind, "klemmen");
    let st = ov.stats.iter().find(|s| s.kind == "klemmen").unwrap();
    assert!(st.fits, "ein Blatt reicht: {} Einträge, {} Zeilen", st.needed, st.capacity);
    // das Blatt zeigt die Zellen der Tabelle
    let lists = w.doc.list_data("klemmen").unwrap();
    let svg = dir.join("950.svg");
    w.doc.export_svg(&svg, 950).unwrap();
    let text = std::fs::read_to_string(&svg).unwrap();
    assert!(text.contains("Leiste") && text.contains(&lists.rows[0][1]), "Kopf und Zellen gezeichnet");
    // eine zweite Kabelliste ist nicht nötig: ergänzen tut nichts
    let f = w.list_fill(Some("klemmen")).unwrap();
    assert_eq!(f.page, 0, "{}", f.message);
    // Excel mit zwei Arbeitsblättern
    let x = dir.join("listen.xlsx");
    let n = w.doc.list_export_xlsx(&["klemmen".into(), "geraete".into()], &x).unwrap();
    let back = kxcatalog::xlsx::read(&std::fs::read(&x).unwrap()).unwrap();
    assert_eq!(back.len(), 2);
    assert_eq!(back[0].name, "Klemmenplan");
    assert_eq!(back.iter().map(|s| s.rows.len() - 1).sum::<usize>(), n);
}

#[test]
fn missing_list_sheets_are_filled_up_and_named_in_the_overview() {
    let (mut w, _d) = demo_ewf("ki");
    w.list_add_sheet("klemmen", Some(950), None, None).unwrap();
    assert!(w.list_fill(None).is_ok());
    let named: Vec<(i64, String)> = w.doc.list_overview().sheets.iter().map(|s| (s.page, s.kind_title.clone())).collect();
    assert!(named.contains(&(950, "Klemmenplan".into())), "{named:?}");
}
