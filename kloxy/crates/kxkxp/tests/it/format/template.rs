//! A sheet template kept as a file: captured from a sheet, written, read again and refused when damaged.

use crate::format::fixture::{project, sheet, Dir};
use kxkxp::file::SheetKind;
use kxkxp::store::Project;
use kxkxp::template::{SheetTemplate, EXTENSION};
use kxkxp::Folder;
use kxmodel::SheetId;

/// The sample project with two sheets, open.
fn opened(d: &Dir) -> Project {
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    Project::new(Folder::open(d.path()).unwrap())
}

#[test]
fn a_sheet_is_captured_with_its_form_title_and_everything_drawn() {
    let d = Dir::new("template-capture");
    let mut p = opened(&d);
    let t = SheetTemplate::capture(&mut p, SheetId::from_u32(2)).expect("the sheet");
    assert_eq!(t.title, "Steuerung");
    assert_eq!(t.form.as_ref().map(|f| f.name.as_str()), Some("A3 quer"));
    // the elements of the sheet: the wire, the junction, the text, the shape, the graphic and the device
    assert_eq!(t.drawing.items.len(), 6);
    assert_eq!(t.drawing.devices.len(), 1);
    assert_eq!(t.drawing.symbols.len(), 1);
    // the kind of the sample is estimated: not carried
    assert_eq!(t.kind, None);
    assert!(SheetTemplate::capture(&mut p, SheetId::from_u32(9)).is_none());
}

#[test]
fn a_chosen_kind_is_carried_and_an_estimated_one_is_not() {
    let d = Dir::new("template-kind");
    let mut p = opened(&d);
    p.set_sheet_kind(SheetId::from_u32(2), Some(kxmodel::SheetKind::Principle)).unwrap();
    let t = SheetTemplate::capture(&mut p, SheetId::from_u32(2)).unwrap();
    assert_eq!(t.kind, Some(SheetKind::Principle));
}

#[test]
fn a_template_is_written_to_a_file_and_read_again() {
    let d = Dir::new("template-file");
    let mut p = opened(&d);
    let t = SheetTemplate::capture(&mut p, SheetId::from_u32(2)).unwrap();
    let file = d.path().join(format!("Steuerung.{EXTENSION}"));
    t.save(&file).unwrap();
    assert_eq!(SheetTemplate::load(&file), Ok(t));
    assert!(SheetTemplate::load(&d.path().join("gibt-es-nicht.kxt")).is_err());
}
