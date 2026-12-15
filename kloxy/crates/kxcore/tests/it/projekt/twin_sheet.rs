//! A sheet file of its own (`.ewd`, no project) opens as a kloxy project of one sheet and saves into the file.

use super::twin::{changed, snapshot};
use kxcore::settings::SettingsHere;
use kxcore::Workspace;
use kxmodel::{Class, ElementId, FieldKind};

/// Page 102 of the sample copied as a sheet file of its own.
fn single(tag: &str) -> (kxtest::Temp, std::path::PathBuf) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let dir = kxtest::Temp::new(tag);
    let file = dir.join("Blatt.ewd");
    std::fs::copy(p.path().join("0102.ewd"), &file).unwrap();
    (dir, file)
}

fn motor(w: &Workspace) -> (ElementId, kxmodel::P) {
    let page = w.doc.page_nums()[0];
    let m = w.doc.model(page).expect("the sheet");
    let d = m.devices.iter().find(|d| d.class == Class::Field(FieldKind::Motor)).expect("a motor");
    (d.id, d.at)
}

#[test]
fn a_sheet_file_opens_as_a_kloxy_document_and_saves_without_a_change_byte_for_byte() {
    let _settings = SettingsHere::enter();
    let (dir, file) = single("sheet-file-same");
    let mut w = Workspace::open(&file);
    assert!(w.doc.is_open() && w.doc.kloxy.is_some() && w.doc.session.is_none(), "{:?}", w.doc.error);
    assert_eq!(w.doc.page_nums().len(), 1);
    assert_eq!(w.info().path.as_deref(), Some(file.to_string_lossy().as_ref()), "the document shows the file the user opened");
    let before = snapshot(dir.path());
    w.save().expect("saved");
    assert_eq!(changed(&before, &snapshot(dir.path())), Vec::<String>::new(), "no file changed");
}

#[test]
fn an_edit_of_a_sheet_file_is_saved_into_the_file_with_a_backup_and_reads_back() {
    let _settings = SettingsHere::enter();
    let (dir, file) = single("sheet-file-move");
    let mut w = Workspace::open(&file);
    let page = w.doc.page_nums()[0];
    let sheet = w.doc.sheet_id(page).unwrap();
    let (id, at) = motor(&w);
    let by = [20.0, 0.0];
    w.doc.edit(page, |s| s.apply(&kxmodel::edit::Edit::Move { sheet, ids: vec![id], by, wires: kxmodel::edit::Wires::Follow })).expect("moved");
    assert!(w.info().dirty);
    let before = snapshot(dir.path());
    w.save().expect("saved");
    assert!(!w.info().dirty);
    let files = changed(&before, &snapshot(dir.path()));
    assert!(files.contains(&"Blatt.ewd".to_string()) && files.len() == 2, "the file and one backup: {files:?}");
    assert!(w.take_message().is_empty(), "nothing the format cannot keep");
    // the file opened again has the device moved
    let again = Workspace::open(&file);
    assert_eq!(motor(&again), (id, [at[0] + 20.0, at[1]]));
}

#[test]
fn a_file_that_is_no_schematic_does_not_open_and_says_why() {
    let _settings = SettingsHere::enter();
    let dir = kxtest::Temp::new("sheet-file-bad");
    let text = dir.join("Notiz.txt");
    std::fs::write(&text, "x").unwrap();
    let w = Workspace::open(&text);
    assert!(!w.doc.is_open());
    assert!(w.info().error.is_some_and(|e| e.contains("Das Format wird nicht geöffnet")));
    let broken = dir.join("Kaputt.ewd");
    std::fs::write(&broken, "keine Seite").unwrap();
    let w = Workspace::open(&broken);
    assert!(!w.doc.is_open() && w.info().error.is_some());
    let w = Workspace::open(&dir.join("gibt-es-nicht.ewd"));
    assert!(!w.doc.is_open() && w.info().error.is_some_and(|e| e.contains("gibt es nicht")));
}
