//! The output of a list definition: page breaks, reserve rows, header, sheet columns; the table sheets, the PDF and the
//! Excel file come from the same rows.

use kxdocs::articles::ArtPaths;
use kxdocs::lists::{self as li, ListData, ListDef};
use kxewf::session::Session;
use kxmodel::edit::{Book, FormDef, Store, SymbolBody};
use kxmodel::form::layout::{Form, ListArea};
use kxmodel::table::{layout, rows_per_sheet, TableOutput, TableSpec};
use std::sync::Arc;

fn open(tag: &str) -> (kxtest::Projekt, Session) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    (p, s)
}

fn form_def(name: &str) -> (Arc<FormDef>, Vec<u8>) {
    let bytes = std::fs::read(kxtest::vendor(&format!("MacSchema_Data/Formulare/{name}"))).unwrap();
    (Arc::new(FormDef { name: name.into(), body: SymbolBody::Ewf(bytes.clone()) }), bytes)
}

/// The parts list of the sample with prices, widths and masses from the EWF article data.
fn parts(s: &mut Session, t: &kxtest::Temp) -> ListData {
    let src = ArtPaths { articles: Some(kxtest::vendor("MacSchema_Data/Artikeldaten")), catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    li::data(s, None, "bauteile", &src).unwrap()
}

#[test]
fn the_parts_list_starts_a_new_sheet_for_every_cabinet_and_shows_the_columns_of_its_sheet() {
    let (_p, mut s) = open("kxdocs-output-parts");
    let t = kxtest::Temp::new("kxdocs-output-parts");
    let d = parts(&mut s, &t);
    // a break where the cabinet (column 0) changes from one row to the next, total rows belong to their cabinet
    let expected: Vec<usize> = (1..d.rows.len()).filter(|i| d.rows[*i][0] != d.rows[*i - 1][0]).collect();
    assert_eq!(d.page_breaks, expected);
    let spec = d.table_spec();
    assert_eq!(spec.headers, ["Schrank", "Anz.", "Typ", "Bezeichnung", "Lieferant", "Preis", "Gesamt", "Kennzeichen"]);
    assert_eq!(spec.widths.len(), 8);
    assert!(spec.rows.iter().zip(&d.rows).all(|(a, b)| a[0] == b[0] && a[1] == b[1] && a[7] == b[10]));
    assert_eq!(spec.output.page_breaks, expected);
    // no sheet shows two cabinets
    let area = ListArea::of_frame([40.0, 40.0, 1640.0, 1148.0], [40.0, 119.0, 1640.0, 1148.0]);
    let pages = layout(&spec, &area);
    assert!(pages.len() > expected.len());
    for p in &pages {
        let cabinets: std::collections::BTreeSet<&String> = spec.rows[p.rows.clone()].iter().map(|r| &r[0]).collect();
        assert!(cabinets.len() <= 1, "{cabinets:?}");
    }
}

#[test]
fn every_cabinet_of_the_parts_list_begins_a_sheet_and_its_total_row_stays_with_it() {
    let def = li::shipped_def("bauteile").unwrap();
    let rec = |place: &str, item: &str, tag: &str| {
        let mut r = li::Record::new(true);
        r.text("role", "main").text("place.code", place).text("item", item).text("article", item).text("tag", tag);
        r
    };
    let records = vec![rec("A", "K1", "1"), rec("A", "K2", "2"), rec("B", "K1", "3"), rec("B", "K1", "4"), rec("C", "K9", "5")];
    let d = li::run(def, &records);
    // per cabinet its rows and a total row: A 2 + 1, B 1 + 1, C 1 + 1
    assert_eq!(d.rows.len(), 3 + 2 + 2);
    assert_eq!(d.page_breaks, vec![3, 5], "a sheet for B and one for C");
    assert_eq!(d.rows[2][2], "Summe");
    let spec = d.table_spec();
    let area = ListArea::of_frame([40.0, 40.0, 1640.0, 1148.0], [40.0, 119.0, 1640.0, 1148.0]);
    let pages = layout(&spec, &area);
    assert_eq!(pages.iter().map(|p| p.rows.clone()).collect::<Vec<_>>(), vec![0..3, 3..5, 5..7]);
    assert_eq!(pages[1].title, "Bauteilliste (2/3)");
}

#[test]
fn a_definition_sets_reserve_rows_the_header_and_where_a_sheet_starts() {
    let (_p, mut s) = open("kxdocs-output-def");
    let t = kxtest::Temp::new("kxdocs-output-def");
    let src = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let def: ListDef = serde_json::from_value(serde_json::json!({
        "id": "geraete_nach_anlage", "title": "Geräte nach Anlage", "subject": "device",
        "filter": [{ "path": "tag", "set": true }, { "path": "class", "not_in": ["terminal", "cable"] }],
        "group": [{ "field": "plant.code" }, { "field": "tag" }],
        "sort": [{ "value": { "field": "plant.code" }, "natural": true }, { "value": { "field": "tag" }, "natural": true }],
        "columns": [
            { "header": "Kennzeichen", "value": { "field": "tag" }, "format": { "prefix": "-" } },
            { "header": "Anlage", "value": { "field": "plant.code" } },
            { "header": "Bezeichnung", "value": { "field": "description" } }
        ],
        "output": { "page_break": { "field": "plant.code" }, "reserve_rows": 3, "header_once": true, "sheet_columns": [{ "column": 1, "header": "Anl.", "width": 1.0 }, { "column": 0, "width": 2.0 }] }
    }))
    .unwrap();
    assert_eq!(serde_json::from_str::<ListDef>(&serde_json::to_string(&def).unwrap()).unwrap(), def, "the output survives the file");
    let pot = s.potentials().unwrap();
    let d = li::list(&s, Some(&pot), li::Sources { plant: None, articles: &src, project: None, channels: None, schematic: None }, &def).unwrap();
    let spec = d.table_spec();
    assert_eq!(spec.headers, ["Anl.", "Kennzeichen"], "the columns of a sheet, in the order given, with the header the sheet names");
    assert_eq!(spec.rows[0], [d.rows[0][1].clone(), d.rows[0][0].clone()]);
    let area = ListArea::of_frame([40.0, 40.0, 1640.0, 1148.0], [40.0, 119.0, 1640.0, 1148.0]);
    let per = rows_per_sheet(&area, 3);
    assert_eq!(per, rows_per_sheet(&area, 0) - 3);
    let pages = layout(&spec, &area);
    for p in &pages {
        assert!(p.rows.len() <= per);
        let plants: std::collections::BTreeSet<&String> = spec.rows[p.rows.clone()].iter().map(|r| &r[0]).collect();
        assert_eq!(plants.len(), 1, "one plant per sheet");
    }
    let headers = |k: usize| pages[k].texts.iter().filter(|t| t.bold).count();
    assert_eq!(headers(0), 2, "the header on the first sheet");
    assert!(pages.iter().skip(1).all(|p| p.texts.iter().all(|t| !t.bold)), "and on no other");
    // without an output the definition behaves as before
    let plain = ListDef { output: None, ..def };
    let plain_data = li::list(&s, Some(&pot), li::Sources { plant: None, articles: &src, project: None, channels: None, schematic: None }, &plain).unwrap();
    assert!(plain_data.page_breaks.is_empty() && plain_data.table_output() == TableOutput::default());
    assert_eq!(plain_data.rows, d.rows);
}

#[test]
fn rows_go_onto_sheets_of_the_session_and_a_second_run_replaces_them() {
    let (p, mut s) = open("kxdocs-output-sheets");
    let (form, _) = form_def("A3-Formular_1.ewp");
    let rows: Vec<Vec<String>> = (0..200).map(|i| vec![format!("-K{i}"), format!("Schütz Nummer {i}"), format!("12.{}", i % 8 + 1)]).collect();
    let spec = TableSpec { title: "Geräteliste".into(), headers: vec!["Kennzeichen".into(), "Benennung".into(), "Lage".into()], widths: vec![2.0, 5.0, 1.0], rows, ..Default::default() };
    let before = Book::sheets(&s).len();
    let sheets = li::write_table_sheets(&mut s, 200, &[], &spec, &form, None).unwrap();
    assert!(sheets.len() >= 3, "200 rows need several sheets");
    let numbers = li::numbers_of(&s, &sheets);
    assert_eq!(numbers, (200..200 + sheets.len() as i64).collect::<Vec<_>>());
    // each sheet draws what the layout of the form's list area says
    let area = *Book::form(&s, sheets[0]).unwrap().list_areas.first().unwrap();
    for (id, page) in sheets.iter().zip(layout(&spec, &area)) {
        let m = Store::sheet(&s, *id).unwrap();
        let drawn: Vec<(String, [f64; 2], f64, bool)> = m.texts.iter().map(|t| (t.text.clone(), t.at, t.size, t.bold)).collect();
        let wanted: Vec<(String, [f64; 2], f64, bool)> = page.texts.iter().map(|t| (t.text.clone(), t.at, t.size, t.bold)).collect();
        assert_eq!(drawn.len(), wanted.len());
        assert!(wanted.iter().all(|w| drawn.iter().any(|d| d.0 == w.0 && d.2 == w.2 && d.3 == w.3)), "sheet {}", page.title);
        assert_eq!(Book::head(&s, *id).unwrap().title, page.title);
    }
    // run again with fewer rows: sheets reused, surplus removed, no text twice
    let short = TableSpec { rows: spec.rows[..20].to_vec(), ..spec.clone() };
    let again = li::write_table_sheets(&mut s, 200, &sheets, &short, &form, None).unwrap();
    assert_eq!(again, vec![sheets[0]], "one sheet left");
    assert_eq!(Book::sheets(&s).len(), before + 1);
    let m = Store::sheet(&s, again[0]).unwrap();
    assert_eq!(m.texts.iter().filter(|t| t.text == "-K5").count(), 1);
    // a sheet somebody else took over (another title) is not written over
    let mut head = Book::head(&s, again[0]).unwrap();
    head.title = "Mein Blatt".into();
    s.apply_sheet(&kxmodel::edit::SheetEdit::SetHead { sheet: again[0], head }).unwrap();
    let third = li::write_table_sheets(&mut s, 200, &again, &short, &form, None).unwrap();
    assert_ne!(third, again);
    s.save().unwrap();
    drop(p);
}

#[test]
fn the_pdf_and_the_excel_file_have_the_rows_of_the_sheets() {
    let (_p, mut s) = open("kxdocs-output-files");
    let t = kxtest::Temp::new("kxdocs-output-files");
    let d = parts(&mut s, &t);
    let (_, form) = form_def("A3-Formular_2 (1-8).ewp");
    let spec = d.table_spec();
    let area = *Form::of("", &kxewf::model::sheet(&kxewf::doc::Doc::parse(&form).unwrap())).list_areas.first().unwrap();
    let pages = layout(&spec, &area);
    let pdf = li::table_pdf(&spec, &form, &li::PdfSheets { first: 200, ..Default::default() }).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains(&format!("/Count {}", pages.len())), "one PDF page per sheet");
    // Excel: the same rows, and every row of every page is among them
    let file = t.join("teile.xlsx");
    assert_eq!(li::write_xlsx(vec![d.clone()], &file).unwrap(), d.rows.len());
    let sheets = kxcatalog::xlsx::read(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(sheets[0].rows.len(), d.rows.len() + 1);
    let trimmed: Vec<Vec<String>> = d.rows.iter().map(|r| r.iter().take(r.iter().rposition(|c| !c.is_empty()).map_or(0, |i| i + 1)).cloned().collect()).collect();
    assert_eq!(sheets[0].rows.len() - 1, trimmed.len());
    for (k, (a, b)) in sheets[0].rows[1..].iter().zip(&trimmed).enumerate() {
        // Excel keeps a number as a number: `0.00` comes back as `0`
        let same = |x: &String, y: &String| x == y || x.parse::<f64>().ok().is_some_and(|n| y.parse::<f64>().ok() == Some(n));
        assert!(a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same(x, y)), "row {k}: {a:?} / {b:?}");
    }
    assert_eq!(pages.iter().map(|p| p.rows.len()).sum::<usize>(), spec.rows.len());
    assert_eq!(spec.rows.len(), d.rows.len());
    // and the CSV
    let csv = li::csv_text(&d);
    assert_eq!(csv.lines().count(), d.rows.len() + 1);
}
