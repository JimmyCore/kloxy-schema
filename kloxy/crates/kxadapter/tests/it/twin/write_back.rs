use super::{changed, snapshot};
use kxadapter::ewf::{hash_files, open_twin, write_back, Twin, WriteBack};
use kxewf::session::Session;
use kxmodel::edit::{Book, Edit, Store, Wires};
use kxmodel::{Class, ElementId, FieldKind};

const PAGE: i64 = 102;

/// The motors of the sheet in the twin: element id and place.
fn motor(t: &mut Twin) -> (kxmodel::SheetId, ElementId, kxmodel::P) {
    let sheet = t.project.open_sheet(PAGE).expect("the sheet");
    let m = Store::sheet(&t.project, sheet).unwrap();
    let d = m.devices.iter().find(|d| d.class == Class::Field(FieldKind::Motor) && d.placement.is_some()).expect("a motor");
    (sheet, d.id, d.at)
}

/// Where the EWF project at `p` has the device `id` on the sheet.
fn place_in_ewf(p: &std::path::Path, id: ElementId) -> kxmodel::P {
    let mut s = Session::open(p).unwrap();
    s.ensure_loaded(PAGE).unwrap();
    s.model(PAGE).unwrap().devices.iter().find(|d| d.id == id).expect("the device").at
}

fn backups(p: &kxtest::Projekt) -> usize {
    std::fs::read_dir(p.dir()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(".backup-")).count()
}

#[test]
fn writing_a_twin_back_without_a_change_leaves_every_ewf_file_as_it_is() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-same");
    let mut t = open_twin(p.path(), None).unwrap();
    let before = snapshot(p.path());
    let done = write_back(&mut t.project, &mut t.link, None).expect("written back");
    assert_eq!(done, WriteBack::Done { saved: false, sheets: 0, left: vec![] });
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new(), "no EWF file changed");
    assert_eq!(backups(&p), 0);
}

#[test]
fn one_moved_device_changes_its_page_and_what_ewf_derives_and_nothing_else() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-move");
    let mut t = open_twin(p.path(), None).unwrap();
    let (sheet, id, at) = motor(&mut t);
    assert_eq!(place_in_ewf(p.path(), id), at);
    let before = snapshot(p.path());
    t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [20.0, 0.0], wires: Wires::Follow }).expect("moved");
    let done = write_back(&mut t.project, &mut t.link, None).expect("written back");
    let WriteBack::Done { saved, sheets, left } = done else { panic!("written") };
    assert!(saved && sheets == 1 && left.is_empty(), "saved {saved}, sheets {sheets}, left {left:?}");
    // the page and the main file (date of the change, page record); the other pages keep their bytes
    let files = changed(&before, &snapshot(p.path()));
    assert_eq!(files, ["0102.ewd", "main.ewm"].map(String::from), "{files:?}");
    // the project read directly shows the device where it was moved to
    assert_eq!(place_in_ewf(p.path(), id), [at[0] + 20.0, at[1]]);
    // the link follows the files: written back again without a change touches nothing
    assert_eq!(t.link.hashes, hash_files(p.path()).unwrap());
    let before = snapshot(p.path());
    let again = write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(again, WriteBack::Done { saved: false, sheets: 0, left: vec![] });
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
}

#[test]
fn the_first_write_copies_the_project_and_later_writes_do_not() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-backup");
    let mut t = open_twin(p.path(), None).unwrap();
    let (sheet, id, _) = motor(&mut t);
    for _ in 0..2 {
        t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [10.0, 0.0], wires: Wires::Follow }).unwrap();
        write_back(&mut t.project, &mut t.link, None).unwrap();
    }
    assert!(t.link.backed_up);
    assert_eq!(backups(&p), 1);
}

#[test]
fn nothing_is_written_when_the_ewf_project_changed_since_the_last_sync() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-guard");
    let mut t = open_twin(p.path(), None).unwrap();
    let (sheet, id, _) = motor(&mut t);
    // somebody saved the main file in MacSchema
    let main = p.path().join("main.ewm");
    let mut bytes = std::fs::read(&main).unwrap();
    bytes.extend_from_slice(b"\r\n");
    std::fs::write(&main, bytes).unwrap();
    t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [20.0, 0.0], wires: Wires::Follow }).unwrap();
    let before = snapshot(p.path());
    assert_eq!(write_back(&mut t.project, &mut t.link, None).unwrap(), WriteBack::Outside);
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
}

#[test]
fn what_ewf_cannot_keep_is_listed_and_the_rest_is_written() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-left");
    let mut t = open_twin(p.path(), None).unwrap();
    let (sheet, id, _) = motor(&mut t);
    t.project.apply(&Edit::Move { sheet, ids: vec![id], by: [20.0, 0.0], wires: Wires::Follow }).unwrap();
    // a terminal kind the person set in the kloxy project
    let term = t.project.folder.data.placements.iter_mut().find(|x| x.terminal.is_some()).expect("a terminal");
    term.terminal = Some(kxkxp::file::Known { value: kxkxp::file::TerminalKind::Fuse, origin: kxkxp::file::Origin::Set });
    let WriteBack::Done { saved, left, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert!(saved);
    assert_eq!(left.len(), 1, "{left:?}");
}
