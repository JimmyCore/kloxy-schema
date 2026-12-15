use super::{changed, snapshot};
use kxadapter::ewf::{open_sheet_twin, write_back, LossList, WriteBack};
use kxmodel::edit::{Book, Edit, Store, Wires};
use kxmodel::{Class, ElementId, FieldKind};

/// A sheet file of its own (no project): page 102 of the sample copied into a folder of its own.
fn single(tag: &str) -> (kxtest::Temp, std::path::PathBuf) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let dir = kxtest::Temp::new(tag);
    let file = dir.join("Blatt.ewd");
    std::fs::copy(p.path().join("0102.ewd"), &file).unwrap();
    (dir, file)
}

fn motor(t: &mut kxadapter::ewf::Twin) -> (kxmodel::SheetId, ElementId) {
    let sheet = t.project.open_sheet(0).expect("the sheet has the number 0");
    let m = Store::sheet(&t.project, sheet).unwrap();
    let d = m.devices.iter().find(|d| d.class == Class::Field(FieldKind::Motor)).expect("a motor");
    (sheet, d.id)
}

#[test]
fn a_sheet_file_opens_as_a_project_of_one_sheet_in_a_folder_of_its_own() {
    let (dir, file) = single("sheet-open");
    let t = open_sheet_twin(&file, None).expect("the twin");
    assert_eq!(t.project.folder.data.project.sheets.len(), 1);
    assert!(!t.kxs.starts_with(dir.path()), "the file's folder stays as it is");
    assert_eq!(snapshot(dir.path()).keys().collect::<Vec<_>>(), ["Blatt.ewd"]);
    assert_eq!(t.link.ewf_of(&t.kxs), file);
    assert!(t.link.is_current(&t.kxs));
}

#[test]
fn writing_a_sheet_back_without_a_change_leaves_the_file_as_it_is() {
    let (dir, file) = single("sheet-same");
    let mut t = open_sheet_twin(&file, None).unwrap();
    let before = snapshot(dir.path());
    let done = write_back(&mut t.project, &mut t.link, None).expect("written back");
    assert_eq!(done, WriteBack::Done { saved: false, sheets: 0, losses: LossList::default() });
    assert_eq!(changed(&before, &snapshot(dir.path())), Vec::<String>::new(), "byte for byte");
}

#[test]
fn a_changed_sheet_is_written_into_the_file_with_one_backup() {
    let (dir, file) = single("sheet-move");
    let mut t = open_sheet_twin(&file, None).unwrap();
    let (sheet, id) = motor(&mut t);
    let before = snapshot(dir.path());
    t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [20.0, 0.0], wires: Wires::Follow }).expect("moved");
    let WriteBack::Done { saved, losses, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(saved && losses.is_empty(), "{:?}", losses.lines());
    let files = changed(&before, &snapshot(dir.path()));
    assert_eq!(files.len(), 2, "the file and its backup: {files:?}");
    assert!(files.contains(&"Blatt.ewd".to_string()));
    // the file read again shows the motor moved
    let at = |p: &mut kxkxp::store::Project| {
        let sheet = p.open_sheet(0).unwrap();
        Store::sheet(p, sheet).unwrap().devices.iter().find(|d| d.id == id).unwrap().at
    };
    let mut again = open_sheet_twin(&file, None).unwrap();
    assert_eq!(at(&mut again.project), at(&mut t.project));
    // later writes make no further backup
    t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [10.0, 0.0], wires: Wires::Follow }).unwrap();
    write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(changed(&before, &snapshot(dir.path())).len(), 2);
}
