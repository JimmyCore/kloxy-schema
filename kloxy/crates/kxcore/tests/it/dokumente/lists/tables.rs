//! Lists and evaluations on the session: tables with references, I/O list, CSV and Excel.

use kxdocs::articles::ArtPaths;
use kxdocs::lists::{self as li, IoEntry};
use kxewf::session::Session;

fn open(tag: &str) -> (kxtest::Projekt, Session) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    // the models are read from loaded sheets, as in the workspace
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    (p, s)
}

/// Article folders in a temp folder: no prices, an empty catalog.
fn no_articles(t: &kxtest::Temp) -> ArtPaths {
    ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() }
}

#[test]
fn the_device_list_is_a_table_and_rows_point_at_devices() {
    let (_p, mut s) = open("kxdocs-lists-data");
    let t = kxtest::Temp::new("kxdocs-lists-data");
    let src = no_articles(&t);
    let sources = li::Sources { plant: None, articles: &src, project: None, channels: None, schematic: None };
    let def = li::data_def("geraete").unwrap();
    let dev = li::run(def, &super::records(&mut s, sources, def).unwrap());
    assert!(dev.rows.iter().all(|r| r.len() == dev.headers.len()));
    assert_eq!(dev.refs.len(), dev.rows.len());
    assert!(dev.refs.iter().all(|r| !r.syms.is_empty() && r.page > 0));
    let spec = li::device_spec(&dev, None);
    assert_eq!(spec.rows.len(), dev.rows.len());
    assert!(li::data_def("gibtsnicht").unwrap_err().contains("gibt es nicht"));
}

#[test]
fn the_io_list_shows_full_designations_and_needs_data_points_for_a_sheet() {
    let points = vec![IoEntry {
        anl: "H12".into(),
        aggregate: "Pumpe".into(),
        code: "A01".into(),
        function: "Betrieb".into(),
        device: "-K1".into(),
        channel: "DI".into(),
        controller: "-A1:DI3".into(),
        page: 5,
    }];
    let d = li::io_data(None, &points);
    assert_eq!(d.headers.len(), 7);
    assert_eq!(d.rows, vec![vec!["H12", "Pumpe", "A01", "Betrieb", "=H12-K1", "DI -A1:DI3", "5"]]);
    assert!(li::io_spec(d).is_ok());
    assert!(li::io_spec(li::io_data(None, &[])).unwrap_err().contains("Keine Datenpunkte"));
}

#[test]
fn csv_and_excel_hold_header_and_rows() {
    let t = kxtest::Temp::new("kxdocs-lists-files");
    let points: Vec<IoEntry> = (0..5)
        .map(|n| IoEntry {
            anl: "H12".into(),
            aggregate: "Pumpe".into(),
            code: format!("A0{n}"),
            function: "Betrieb".into(),
            device: format!("-K{n}"),
            channel: "DI".into(),
            controller: "-A1:DI3".into(),
            page: 5,
        })
        .collect();
    let d = li::io_data(None, &points);
    let text = li::csv_text(&d);
    assert!(text.starts_with('\u{feff}'));
    assert_eq!(text.matches("\r\n").count(), d.rows.len() + 1);
    assert_eq!(li::write_csv(&d, &t.join("io.csv")).unwrap(), d.rows.len());
    let n = d.rows.len();
    assert_eq!(li::write_xlsx(vec![d], &t.join("listen.xlsx")).unwrap(), n);
    assert!(t.join("listen.xlsx").is_file());
    assert!(li::write_xlsx(vec![], &t.join("leer.xlsx")).is_err());
}
