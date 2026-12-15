//! Lists on a project that has just been worked on: device list, parts list, cable list and terminal plan as table sheets,
//! exported as CSV and Excel; saved, the EWF project has the sheets with the rows.

use super::hilfe::*;
use kxcore::settings::SettingsHere;
use kxcore::{exec, exec_arg, Workspace};
use kxmodel::Sheet;

/// Every text on a sheet.
fn texts(sheet: &Sheet) -> Vec<String> {
    let devices = sheet.devices.iter().flat_map(|d| d.texts.iter().map(|t| t.text.clone()));
    devices.chain(sheet.texts.iter().map(|t| t.text.clone())).chain(sheet.loose_texts.iter().map(|t| t.text.clone())).chain(sheet.form_items.iter().filter_map(|f| f.text.clone())).collect()
}

/// A feeder on a new sheet, so the lists have something of the user's own.
fn work(w: &mut Workspace) -> i64 {
    let (num, paper) = new_sheet(w, "Feld", "elektro");
    let name = w.doc.field_devices().into_iter().find(|d| d.name.contains("PT100")).expect("a PT100 sensor").name;
    assert!(exec_arg(w, "tool.feeder", Some(&name)).ok);
    assert!(click(w, num, paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.5).committed.is_some());
    assert!(exec(w, "tool.select").ok);
    num
}

#[test]
fn the_lists_of_a_worked_on_project_are_sheets_and_files_and_come_back_from_the_ewf_project() {
    let _settings = SettingsHere::enter();
    let (mut w, p) = open("lists");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let feeder = work(&mut w);
    let pages_before = w.info().pages.len();
    let strip = w.doc.model(feeder).unwrap().devices.iter().find(|d| d.class == kxmodel::Class::Terminal && !d.tag().is_empty()).expect("the strip").tag();

    // the lists a user adds as sheets: the terminal plan and the cable list as list sheets, the device and parts list as tables
    let plan = w.list_add_sheet("klemmen", None, None, None).expect("terminal plan sheet");
    let cables = w.list_add_sheet("kabel", None, None, None).expect("cable list sheet");
    let devices = w.list_write("geraete").expect("device list");
    let parts = w.list_write("bauteile").expect("parts list");
    assert!(w.info().pages.len() > pages_before + 3, "four lists, each at least one sheet");
    let sheets = [("klemmen", w.doc.table_pages("klemmen")), ("kabel", w.doc.table_pages("kabel")), ("geraete", devices.pages.clone()), ("bauteile", parts.pages.clone())];
    assert!(sheets[0].1.contains(&plan.page) && sheets[1].1.contains(&cables.page), "the sheets of the list sheets: {sheets:?}");

    // each sheet shows the rows of its list, the new strip and the new cable among them
    for (kind, pages) in &sheets {
        let data = match w.doc.list_sheet_spec(kind) {
            Ok((_, spec)) => spec.rows,
            Err(_) => w.doc.table_data(kind).unwrap_or_else(|e| panic!("{kind}: {e}")).table_spec().rows,
        };
        let shown: Vec<String> = pages.iter().flat_map(|n| texts(&w.doc.model(*n).unwrap())).collect();
        assert!(!data.is_empty(), "{kind} has rows");
        for row in &data {
            // the first cell with text of a row stands on one of the sheets
            let cell = row.iter().find(|c| !c.trim().is_empty()).expect("a row with a cell");
            assert!(shown.iter().any(|t| t.trim() == cell.trim()), "{kind}: «{cell}» is on its sheets {pages:?}");
        }
    }
    assert!(w.doc.table_data("klemmen").unwrap().rows.iter().any(|r| r[0].contains(strip.trim_start_matches('-'))), "the new strip {strip} is in the terminal plan");
    assert!(w.doc.table_data("kabel").unwrap().rows.len() >= 3, "the new cable and the two of the sample");

    // CSV and Excel: what the tab shows, for Excel
    let out = kxtest::Temp::new("alltag-lists-out");
    for (kind, _) in &sheets {
        let f = out.join(format!("{kind}.csv"));
        let rows = w.doc.table_data(kind).unwrap().rows.len();
        assert_eq!(w.doc.list_export_csv(kind, &f).unwrap(), rows);
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(text.starts_with('\u{feff}') && text.matches("\r\n").count() == rows + 1, "{kind}: header and one line per row");
    }
    let xlsx = out.join("listen.xlsx");
    let kinds: Vec<String> = sheets.iter().map(|s| s.0.to_string()).collect();
    let n = w.doc.list_export_xlsx(&kinds, &xlsx).unwrap();
    let back = kxcatalog::xlsx::read(&std::fs::read(&xlsx).unwrap()).expect("the workbook reads");
    assert_eq!(back.len(), kinds.len(), "one worksheet per list");
    assert_eq!(back.iter().map(|s| s.rows.len() - 1).sum::<usize>(), n, "the rows of all worksheets");

    // undo takes the four lists back one by one; redo brings them again
    let steps = (0..4).take_while(|_| exec(&mut w, "edit.undo").ok).count();
    assert_eq!(steps, 4);
    assert_eq!(w.info().pages.len(), pages_before);
    assert_eq!((0..4).take_while(|_| exec(&mut w, "edit.redo").ok).count(), 4);

    // saved, the EWF project has all the sheets with the same rows, and a rebuild of the lists finds them current
    save(&mut w);
    let s = ewf(p.path());
    assert_eq!(s.page_nums().len(), w.info().pages.len());
    for (kind, pages) in &sheets {
        for n in pages {
            assert_eq!(texts(&s.model(*n).unwrap()), texts(&w.doc.model(*n).unwrap()), "{kind}: sheet {n} as written");
        }
    }
    let mut again = Workspace::open(p.path());
    let (changed, _) = again.doc.list_rebuild().expect("rebuild");
    assert_eq!(changed, 0, "the lists on the reopened project are current");
}
