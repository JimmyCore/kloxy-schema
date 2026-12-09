//! Sheet ids: every sheet has one, it stays with the sheet when the sheet gets another number, through undo and redo,
//! and no new or copied sheet ever gets one given before.

use kxewf::session::{Delta, Session};
use std::collections::BTreeSet;

fn open(tag: &str) -> (Session, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let s = Session::open(p.path()).expect("sample project");
    (s, p)
}

#[test]
fn every_sheet_has_its_own_id_also_before_it_is_loaded() {
    let (mut s, _p) = open("sheet-ids-all");
    let nums = s.page_nums();
    let before: Vec<_> = nums.iter().map(|n| s.sheet_id(*n).expect("every sheet has an id")).collect();
    assert_eq!(before.iter().collect::<BTreeSet<_>>().len(), nums.len(), "ids are unique: {before:?}");
    for (n, id) in nums.iter().zip(&before) {
        s.ensure_loaded(*n).unwrap();
        assert_eq!(s.sheet_id(*n), Some(*id), "loading keeps the id of sheet {n}");
        assert_eq!(s.sheet_num(*id), Some(*n));
        let m = s.model(*n).unwrap();
        assert_eq!(m.id, *id, "the model names its sheet");
        assert!(m.order.iter().all(|e| *e < m.next_id), "the next element id is above every id on sheet {n}");
    }
    assert_eq!(s.sheet_id(9999), None);
}

#[test]
fn a_moved_sheet_keeps_its_id_through_undo_and_redo() {
    let (mut s, _p) = open("sheet-ids-move");
    let id = s.sheet_id(104).unwrap();
    let before = s.snapshot();
    s.move_page(104, 150).unwrap();
    assert_eq!(s.sheet_id(150), Some(id));
    assert_eq!(s.sheet_id(104), None);
    assert_eq!(s.sheet_num(id), Some(150));
    assert_eq!(s.model(150).unwrap().id, id);

    let step = Delta::between(&before, &s.snapshot());
    step.revert(&mut s);
    assert_eq!(s.sheet_num(id), Some(104), "undo brings the sheet back under its old number");
    step.apply(&mut s);
    assert_eq!(s.sheet_num(id), Some(150), "redo moves it again");

    s.restore(before);
    assert_eq!(s.sheet_id(104), Some(id), "a restored snapshot keeps the id");
}

#[test]
fn new_and_copied_sheets_get_ids_never_given_before() {
    let (mut s, _p) = open("sheet-ids-new");
    let mut given: BTreeSet<_> = s.page_nums().iter().map(|n| s.sheet_id(*n).unwrap()).collect();
    let original = s.sheet_id(104).unwrap();
    s.remove_page(103).unwrap();

    s.copy_page(104, 160, "Kopie", &[], &[]).unwrap();
    let copy = s.sheet_id(160).unwrap();
    assert_ne!(copy, original, "a copy is a new sheet");
    assert!(given.insert(copy), "the copy gets an id never given before, not the one of the removed sheet");
    assert_eq!(s.sheet_id(104), Some(original), "the source keeps its id");

    let template = s.doc(104).unwrap().clone();
    s.add_page_doc(103, template, "Neu").unwrap();
    let new = s.sheet_id(103).unwrap();
    assert!(given.insert(new), "a new sheet under the number of a removed one gets a new id");
}
