//! A new sheet from the company form: title, kind, properties, a device on it; saved, it is in the EWF project.

use super::hilfe::*;
use kxcore::settings::SettingsHere;
use kxcore::{exec, exec_arg, Workspace};

/// Adds a sheet on the default form as the "new sheet" dialog does and gives its number and the form path.
fn add_sheet(w: &mut Workspace, title: &str) -> i64 {
    let form = w.doc.structure_info().default_form;
    assert!(!form.is_empty(), "the company standard or the library gives a default form");
    let num = w.doc.next_page_num();
    let out = w.page_new(num, title, &form).unwrap_or_else(|e| panic!("new sheet: {e}"));
    assert!(out.info.pages.iter().any(|p| p.num == num && p.title == title), "{}", out.message);
    num
}

#[test]
fn a_new_sheet_with_title_kind_and_a_device_is_in_the_ewf_project_after_save_and_reopen() {
    let _settings = SettingsHere::enter();
    let (mut w, p) = open("sheet");
    let before = w.info().pages.len();
    let num = add_sheet(&mut w, "Heizung Nord");
    for r in [
        exec_arg(&mut w, "sheet.props", Some(&format!("blatt={num};titel=Heizung Nord;anl=L01;ort=TZ01"))),
        exec_arg(&mut w, "sheet.kind", Some(&format!("blatt={num};art=elektro"))),
    ] {
        assert!(r.ok, "{}", r.message);
    }
    // a contactor by the place tool on the new sheet, as a click on the sheet
    w.set_view_page(num);
    w.view.set_sel_page(num);
    let paper = w.info().pages.iter().find(|p| p.num == num).unwrap().paper;
    let contactor = w.doc.book.search("Schütz", false, 5).first().expect("a contactor symbol").id.clone();
    assert!(exec_arg(&mut w, "tool.place", Some(&contactor)).ok);
    let out = click(&mut w, num, paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.5);
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(exec(&mut w, "tool.select").ok);
    let tags = tags(&w.doc.model(num).unwrap());
    assert_eq!(tags.len(), 1, "{tags:?}");
    save(&mut w);

    // the EWF project has the sheet, its title and the device with its tag, plant and location
    let s = ewf(p.path());
    assert_eq!(s.page_nums().len(), before + 1);
    assert_eq!(s.page_list().iter().find(|(n, _)| *n == num).map(|(_, t)| t.as_str()), Some("Heizung Nord"));
    assert_eq!(super::hilfe::tags(&s.model(num).unwrap()), tags, "the tag written back");
    assert_same_drawing(&w.doc.model(num).unwrap(), &s.model(num).unwrap());
    let placed = s.devices().devices().iter().find(|d| d.tag.trim_start_matches('-') == tags[0].trim_start_matches('-')).cloned().unwrap_or_else(|| panic!("{tags:?} in the EWF register: {:?}", s.devices().devices().iter().map(|d| d.tag.clone()).collect::<Vec<_>>()));
    assert_eq!((placed.plant.as_str(), placed.place.as_str()), ("L01", "TZ01"));

    // the project opens again with the same sheet and the kind the user chose
    let again = Workspace::open(p.path());
    assert_eq!(again.info().pages.len(), before + 1);
    let props = again.doc.page_props(num).expect("the sheet");
    assert_eq!((props.title.as_str(), props.anl.as_str(), props.ort.as_str(), props.kind), ("Heizung Nord", "L01", "TZ01", "elektro"));
}

#[test]
fn a_new_sheet_is_one_undo_step_and_taken_back_it_is_gone_from_the_saved_project() {
    let _settings = SettingsHere::enter();
    let (mut w, p) = open("sheet-undo");
    let before = w.info().pages.len();
    let num = add_sheet(&mut w, "Wieder weg");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(w.info().pages.len(), before);
    save(&mut w);
    assert!(!ewf(p.path()).page_nums().contains(&num), "the sheet taken back is not in the EWF project");
    assert!(exec(&mut w, "edit.redo").ok);
    assert!(w.info().pages.iter().any(|p| p.num == num));
    save(&mut w);
    assert!(ewf(p.path()).page_nums().contains(&num), "the sheet brought back is in the EWF project");
}
