//! What the project keeps about forms and table sheets: it survives saving, and each change is one undo step.

use crate::format::fixture::{project, sheet, Dir};
use kxkxp::store::Project;
use kxkxp::Folder;
use kxmodel::edit::{History, Undo};
use kxmodel::form::layout::ListArea;
use kxmodel::SheetId;

fn area(top: f64) -> ListArea {
    ListArea { rect: [70.0, 180.0, 1610.0, top], header_size: 10.0, size: 9.0, header_gap: 20.0, row_height: 12.5 }
}

fn opened(d: &Dir) -> Project {
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    Project::new(Folder::open(d.path()).unwrap())
}

#[test]
fn list_areas_and_table_sheets_are_read_back_after_saving() {
    let d = Dir::new("forms-save");
    let mut p = opened(&d);
    assert_eq!(p.form_list_areas("A3 quer"), [area(1088.0)]);
    assert_eq!(p.table_sheets("devices"), vec![SheetId::from_u32(2)]);
    assert!(p.set_form_list_areas("A3 quer", vec![area(1000.0), area(900.0)]));
    assert!(p.set_table_sheets("parts", &[SheetId::from_u32(1), SheetId::from_u32(2)]));
    assert!(!p.set_form_list_areas("No such form", vec![area(1.0)]), "a form the project does not have changes nothing");
    p.folder.save().unwrap();
    let q = Project::new(Folder::open(d.path()).unwrap());
    assert_eq!(q.form_list_areas("A3 quer"), [area(1000.0), area(900.0)]);
    assert_eq!(q.table_sheets("parts"), vec![SheetId::from_u32(1), SheetId::from_u32(2)]);
    assert_eq!(q.table_sheets("devices"), vec![SheetId::from_u32(2)]);
    assert_eq!(q.form_name(SheetId::from_u32(1)).as_deref(), Some("A3 quer"));
}

#[test]
fn undo_takes_back_the_areas_and_the_table_sheets_and_leaves_what_someone_else_changed() {
    let d = Dir::new("forms-undo");
    let mut p = opened(&d);
    let mark = p.mark();
    assert!(p.set_form_list_areas("A3 quer", vec![area(1000.0)]));
    assert!(p.set_table_sheets("devices", &[SheetId::from_u32(1)]));
    assert!(!p.set_table_sheets("devices", &[SheetId::from_u32(1)]), "the same marks change nothing");
    let step = p.since(&mark);
    assert!(!step.is_empty());
    assert_eq!(step.revert(&mut p), 0);
    assert_eq!(p.form_list_areas("A3 quer"), [area(1088.0)]);
    assert_eq!(p.table_sheets("devices"), vec![SheetId::from_u32(2)]);
    assert_eq!(step.apply(&mut p), 0);
    assert_eq!(p.form_list_areas("A3 quer"), [area(1000.0)]);
    assert_eq!(p.table_sheets("devices"), vec![SheetId::from_u32(1)]);
    // somebody else changed the areas since: undo leaves that and counts it
    p.set_form_list_areas("A3 quer", vec![area(500.0)]);
    assert_eq!(step.revert(&mut p), 1);
    assert_eq!(p.form_list_areas("A3 quer"), [area(500.0)]);
    assert_eq!(p.table_sheets("devices"), vec![SheetId::from_u32(2)]);
}
