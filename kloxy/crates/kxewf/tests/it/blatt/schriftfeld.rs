//! Change rows in the title block.

use crate::common::*;
use kxewf::doc::Doc;
use kxewf::session::titleblock::{change_row_cells, ChangeRow};
use kxewf::session::Session;

#[test]
fn rows_in_all_forms() {
    let dir = vendor().join("MacSchema_Data/Formulare");
    assert!(dir.exists(), "Testdaten fehlen: {}", dir.display());
    let mut found = Vec::new();
    for e in std::fs::read_dir(&dir).unwrap().flatten() {
        let p = e.path();
        if p.extension().map(|x| x == "ewp").unwrap_or(false) {
            let d = Doc::load(&p).unwrap();
            let n = change_row_cells(&d).len();
            println!("{} -> {} rows", p.file_name().unwrap().to_string_lossy(), n);
            found.push((p.file_name().unwrap().to_string_lossy().to_string(), n));
        }
    }
    assert_eq!(found.iter().find(|(n, _)| n == "A3-Formular_1.ewp").map(|x| x.1), Some(3));
}

#[test]
fn rows_are_written_and_kept_in_the_file() {
    let (_base, dir) = setup("titleblock").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    assert_eq!(s.change_row_capacity(12), 3);
    let rows = vec![
        ChangeRow { text: "A – Klemmen ergänzt".into(), date: "20.11.26".into(), visa: "AW".into() },
        ChangeRow { text: "B – Steuerung erweitert, dazu eine sehr lange Beschreibung die nicht in das Feld passt".into(), date: "21.11.26".into(), visa: "AW".into() },
    ];
    assert_eq!(s.write_change_rows(12, &rows).unwrap(), 2);
    // more rows than the form holds: the newest are kept, the oldest drop out
    let many: Vec<ChangeRow> = (0..5).map(|i| ChangeRow { text: format!("Änderung {i}"), date: "01.01.27".into(), visa: "AW".into() }).collect();
    assert_eq!(s.write_change_rows(11, &many).unwrap(), 3);
    s.save().unwrap();
    verify(&dir, 0);
    let s = Session::open(&dir).unwrap();
    let mut s = s;
    s.ensure_loaded(12).unwrap();
    let t12: Vec<String> = s.doc(12).unwrap().objects.iter().filter(|o| o.raw_kind().starts_with("Feld")).filter_map(|o| o.text()).collect();
    assert!(t12.iter().any(|t| t == "A – Klemmen ergänzt"), "{t12:?}");
    assert!(t12.iter().any(|t| t.starts_with("B – Steuerung")), "long text is clipped but present");
    assert!(!t12.iter().any(|t| t.contains("nicht in das Feld passt")), "clipped");
    s.ensure_loaded(11).unwrap();
    let t11: Vec<String> = s.doc(11).unwrap().objects.iter().filter(|o| o.raw_kind().starts_with("Feld")).filter_map(|o| o.text()).collect();
    assert!(t11.iter().any(|t| t == "Änderung 4") && t11.iter().any(|t| t == "Änderung 2") && !t11.iter().any(|t| t == "Änderung 1"));
    // a second run with fewer rows empties the unused ones
    assert_eq!(s.write_change_rows(11, &many[..1]).unwrap(), 1);
    let t11: Vec<String> = s.doc(11).unwrap().objects.iter().filter(|o| o.raw_kind().starts_with("Feld")).filter_map(|o| o.text()).collect();
    assert!(t11.iter().any(|t| t == "Änderung 0") && !t11.iter().any(|t| t == "Änderung 4"));
}
