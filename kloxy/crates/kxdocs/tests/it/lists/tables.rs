//! Lists and evaluations on the session: overview, tables with references, I/O list, CSV and Excel, setting values.

use kxdocs::articles::ArtPaths;
use kxdocs::evaluations::{eval_data, eval_kinds};
use kxdocs::lists::{self as li, IoEntry, ListField};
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
fn a_list_sheet_is_added_shows_in_the_overview_and_serves_as_template() {
    let (p, mut s) = open("kxdocs-lists-sheet");
    let t = kxtest::Temp::new("kxdocs-lists-sheet");
    assert!(li::overview(&s, None).sheets.is_empty(), "the sample has no list sheets");
    assert!(li::templates(Some(p.path()), t.path(), "Kle").is_empty());
    let form = kxsdk::standard::forms::ensure_default(&t.join("Formulare")).unwrap();
    let num = s.page_nums().into_iter().max().unwrap() + 1;
    li::add_sheet(&mut s, "Kle", num, "Klemmenplan", &li::SheetSource::Own(form), 0).unwrap();
    let ov = li::overview(&s, None);
    let sheet = ov.sheets.iter().find(|x| x.page == num).expect("the new sheet");
    assert_eq!(sheet.kind, "klemmen");
    assert!(ov.taken("klemmen") > 0);
    assert_eq!(ov.taken("gibtsnicht"), 0);
    let all_fit = ov.stats.iter().all(|x| x.fits);
    assert_eq!(ov.overflow_note().is_empty(), all_fit);
    // saved, the project is a template for this family
    s.save().unwrap();
    assert_eq!(li::templates(Some(p.path()), t.path(), "Kle"), vec![p.path().to_path_buf()]);
    assert_eq!(li::template_page(p.path(), "Kle").map(|x| x.0), Some(num));
    assert!(li::templates(None, t.path(), "Kle").is_empty());
}

#[test]
fn a_saved_list_sheet_of_every_family_serves_as_template() {
    let (p, mut s) = open("kxdocs-lists-families");
    let t = kxtest::Temp::new("kxdocs-lists-families");
    let form = kxsdk::standard::forms::ensure_default(&t.join("Formulare")).unwrap();
    let first = s.page_nums().into_iter().max().unwrap() + 1;
    let families = [("Pge", "inhalt"), ("Stk", "stueck"), ("Kle", "klemmen"), ("Kab", "kabel")];
    for (k, (family, _)) in families.iter().enumerate() {
        assert!(li::templates(Some(p.path()), t.path(), family).is_empty(), "{family}: the sample has no such sheet");
        li::add_sheet(&mut s, family, first + k as i64, family, &li::SheetSource::Own(form.clone()), 0).unwrap();
    }
    s.save().unwrap();
    for (k, (family, kind)) in families.iter().enumerate() {
        assert_eq!(li::templates(Some(p.path()), t.path(), family), vec![p.path().to_path_buf()], "{family}");
        assert_eq!(li::template_page(p.path(), family).map(|x| x.0), Some(first + k as i64), "{family}");
        assert!(li::overview(&s, None).sheets.iter().any(|x| x.page == first + k as i64 && x.kind == *kind), "{kind}");
    }
}

#[test]
fn every_kind_of_data_is_a_table_and_rows_point_at_devices() {
    let (_p, mut s) = open("kxdocs-lists-data");
    let t = kxtest::Temp::new("kxdocs-lists-data");
    let src = no_articles(&t);
    for k in eval_kinds() {
        let d = eval_data(&mut s, None, k.id, &src).unwrap_or_else(|e| panic!("{}: {e}", k.id));
        assert!(d.rows.iter().all(|r| r.len() == d.headers.len()), "{}", k.id);
    }
    let dev = li::data(&mut s, None, "geraete", &src).unwrap();
    assert_eq!(dev.refs.len(), dev.rows.len());
    assert!(dev.refs.iter().all(|r| !r.syms.is_empty() && r.page > 0));
    let spec = li::device_spec(&dev, None);
    assert_eq!(spec.rows.len(), dev.rows.len());
    let toc = li::data(&mut s, None, "inhalt", &src).unwrap();
    assert_eq!(toc.headers[0], "Blatt");
    assert!(!toc.rows.is_empty());
    assert!(li::data(&mut s, None, "gibtsnicht", &src).unwrap_err().contains("gibt es nicht"));
    assert!(eval_data(&mut s, None, "gibtsnicht", &src).is_err());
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
    let (_p, mut s) = open("kxdocs-lists-files");
    let t = kxtest::Temp::new("kxdocs-lists-files");
    let src = no_articles(&t);
    let d = li::data(&mut s, None, "stueck", &src).unwrap();
    let text = li::csv_text(&d);
    assert!(text.starts_with('\u{feff}'));
    assert_eq!(text.matches("\r\n").count(), d.rows.len() + 1);
    assert_eq!(li::write_csv(&d, &t.join("stueck.csv")).unwrap(), d.rows.len());
    let n = d.rows.len();
    assert_eq!(li::write_xlsx(vec![d], &t.join("listen.xlsx")).unwrap(), n);
    assert!(t.join("listen.xlsx").is_file());
    assert!(li::write_xlsx(vec![], &t.join("leer.xlsx")).is_err());
}

#[test]
fn a_description_is_planned_then_set_on_every_device() {
    let (_p, mut s) = open("kxdocs-lists-set");
    let t = kxtest::Temp::new("kxdocs-lists-set");
    let src = no_articles(&t);
    let dev = li::data(&mut s, None, "geraete", &src).unwrap();
    let syms: Vec<_> = dev.refs.iter().take(2).map(|r| r.syms[0]).collect();
    assert!(li::plan_set(&s, ListField::Klemme, &syms, " ").unwrap_err().contains("leer"));
    let plan = li::plan_set(&s, ListField::Bezeichnung, &syms, "Neu").unwrap();
    assert_eq!(plan.todo.len(), 2);
    let msg = li::apply_set(&mut s, &plan, "Neu", &src);
    assert!(msg.contains("bei 2 Objekten"), "{msg}");
    let after = li::data(&mut s, None, "geraete", &src).unwrap();
    let col = after.headers.iter().position(|h| h == "Bezeichnung").unwrap();
    let rows: Vec<&Vec<String>> = after.rows.iter().zip(&after.refs).filter(|(_, r)| syms.contains(&r.syms[0])).map(|(row, _)| row).collect();
    assert!(rows.iter().all(|r| r[col] == "Neu"), "{rows:?}");
}
