use super::{changed, snapshot};
use kxadapter::ewf::{losses, open_twin, LossKind};
use kxmodel::edit::{Book, Store};
use kxmodel::PlacementId;

/// Sets the kind of the first terminal of the twin, as the person would in kloxy.
fn set_terminal_kind(t: &mut kxadapter::ewf::Twin) -> PlacementId {
    let term = t.project.folder.data.placements.iter_mut().find(|x| x.terminal.is_some()).expect("a terminal");
    term.terminal = Some(kxkxp::file::Known { value: kxkxp::file::TerminalKind::Fuse, origin: kxkxp::file::Origin::Set });
    PlacementId::from_i64(term.id)
}

#[test]
fn an_unchanged_project_loses_nothing() {
    let p = kxtest::Projekt::mehrzweckhalle("loss-none");
    let mut t = open_twin(p.path(), None).unwrap();
    let list = losses(&mut t.project, &t.link, None).unwrap();
    assert!(list.is_empty(), "{:?}", list.lines());
}

#[test]
fn a_value_only_kloxy_holds_is_listed_with_its_sheet_and_element_before_anything_is_written() {
    let p = kxtest::Projekt::mehrzweckhalle("loss-attr");
    let mut t = open_twin(p.path(), None).unwrap();
    let placement = set_terminal_kind(&mut t);
    let before = snapshot(p.path());
    let list = losses(&mut t.project, &t.link, None).unwrap();
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new(), "asking writes nothing");
    assert_eq!(list.len(), 1, "{:?}", list.lines());
    let l = &list.entries[0];
    assert_eq!(l.kind, LossKind::Attribute);
    let sheet = t.project.open_sheet(l.sheet.expect("the sheet")).unwrap();
    let device = t.project.sheet(sheet).unwrap().devices.iter().find(|d| Some(d.id) == l.element).cloned().expect("the element is on that sheet");
    assert_eq!(device.placement, Some(placement));
    // grouped by sheet, with a line the save message can use
    assert_eq!(list.by_sheet().len(), 1);
    assert!(list.lines()[0].starts_with(&format!("Blatt {}: ", l.sheet.unwrap())), "{:?}", list.lines());
}
