//! The book: sheets added and deleted and their heads change on one store and read the same on the other.

use super::rig::{Rig, PAGE};
use kxmodel::edit::{Edit, HeadData, SheetEdit, Splice, Store};
use kxmodel::{Class, SheetId};
use kxsdk::api::sync::{DifferenceKind, SyncStore};

/// A new sheet with a wire, a text and a device on it.
fn new_sheet<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) -> (Rig<S, T>, SheetId) {
    let form = r.form();
    let sheet = r.step_book(SheetEdit::Add { number: 200, title: "Neues Blatt".into(), form }).expect("the new sheet");
    let f = Store::sheet(&r.a, sheet).unwrap().header.frame;
    let at = [(f[0] + f[2] * 0.3 / 10.0).round() * 10.0, (f[1] + f[3] * 0.5 / 10.0).round() * 10.0];
    r.step(Edit::AddText { sheet, at: [at[0], at[1] + 30.0], text: "Auf dem neuen Blatt".into(), size: 3.5 });
    r.step(Edit::AddWire { sheet, from: at, to: [at[0] + 60.0, at[1]], stroke: None });
    let sheet102 = r.sheet(PAGE);
    let q = Store::sheet(&r.a, sheet102).unwrap().devices.iter().find(|d| d.class == Class::Protection).unwrap().clone();
    let symbol = r.symbol(&q.symbol_name);
    r.step(Edit::Place { sheet, symbol, at: [at[0] + 100.0, at[1]], tag: None, turn: vec![], splice: Splice::Lay });
    let report = r.sync();
    assert_eq!(report.counts.sheets_added, 1, "{:?}", report.counts);
    assert!(report.counts.created >= 3, "{:?}", report.counts);
    assert!(r.map.target_of(sheet).is_some(), "the new sheet is paired");
    assert_eq!(r.t.sheets().len(), r.a.sheets().len());
    (r, sheet)
}

#[test]
fn a_new_sheet_with_its_content_is_made_in_the_ewf_original() {
    new_sheet(Rig::up("sheet-up"));
}

#[test]
fn a_new_sheet_with_its_content_is_made_in_the_kloxy_copy() {
    new_sheet(Rig::down("sheet-down"));
}

fn heads<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let s103 = r.sheet(103);
    let s104 = r.sheet(104);
    let head = r.a.head(s103).unwrap();
    r.step_book(SheetEdit::SetHead { sheet: s103, head: HeadData { title: "SPS neu".into(), index: "a".into(), ..head } });
    r.step_book(SheetEdit::SetPlace { sheets: vec![s104], plant: Some("L02".into()), place: Some("TZ09".into()) });
    let report = r.sync();
    assert!(report.counts.heads >= 2, "{:?}", report.counts);
    let t103 = r.map.target_of(s103).unwrap();
    assert_eq!(r.t.head(t103).map(|h| (h.title, h.index)), Some(("SPS neu".to_string(), "a".to_string())));
}

#[test]
fn heads_and_places_of_sheets_change_in_the_ewf_original() {
    heads(Rig::up("head-up"));
}

#[test]
fn heads_and_places_of_sheets_change_in_the_kloxy_copy() {
    heads(Rig::down("head-down"));
}

fn deleted_sheet<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let last = r.sheet(105);
    r.step_book(SheetEdit::Delete { sheet: last });
    let report = r.sync();
    assert_eq!(report.counts.sheets_deleted, 1, "{:?}", report.counts);
    assert_eq!(r.t.sheets().len(), r.a.sheets().len());
}

#[test]
fn a_deleted_sheet_is_deleted_in_the_ewf_original() {
    deleted_sheet(Rig::up("sheetdel-up"));
}

#[test]
fn a_deleted_sheet_is_deleted_in_the_kloxy_copy() {
    deleted_sheet(Rig::down("sheetdel-down"));
}

/// A sheet is copied with its devices as a new sheet: the target gets a new sheet with the same content. The copied
/// parts that belong to no main symbol hang on each other in the target and no operation takes them off again: that,
/// and the location texts that follow from it, is all that is reported as left over.
fn copied_sheet<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let sheet = r.sheet(PAGE);
    let copy = r.step_book(SheetEdit::Copy { sheet, number: 202, title: "Kopie".into(), swaps: vec![], along: vec![] }).expect("the copy");
    let report = r.run();
    assert!(report.refused.is_empty(), "refused: {:#?}", report.refused);
    assert_eq!(report.counts.sheets_added, 1, "{:?}", report.counts);
    assert!(r.map.target_of(copy).is_some());
    // the wrong main symbol and the location texts that come from it
    let mut master = 0;
    for d in &report.remaining {
        match d.kind {
            DifferenceKind::Master => master += 1,
            DifferenceKind::Text if d.detail.contains("Location") => {}
            _ => panic!("not expected: {d}"),
        }
    }
    assert_eq!(master, 10, "{:#?}", report.remaining);
}

#[test]
fn a_copied_sheet_is_made_in_the_ewf_original() {
    copied_sheet(Rig::up("copy-up"));
}

#[test]
fn a_copied_sheet_is_made_in_the_kloxy_copy() {
    copied_sheet(Rig::down("copy-down"));
}
