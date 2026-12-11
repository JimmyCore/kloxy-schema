//! Copying and pasting gives the same sheet and register on an EWF project and on its kloxy copy: new placements, the
//! device of the tag a copy shows, fresh tags for devices still drawn elsewhere, terminals counted on after their strip.

use super::parity::{both, compare, PAGE};
use kxmodel::{ElementId, P};

/// Pastes the elements `ids` of the sheet shifted by `by` on both, with fresh tags and terminal numbers as the editor
/// does; gives the new elements of both.
fn paste_both(s: &mut kxewf::session::Session, k: &mut kxkxp::store::Project, ids: &[ElementId], by: P) -> (Vec<ElementId>, kxkxp::store::Pasted) {
    let sheet = s.sheet_id(PAGE).unwrap();
    let clip = s.copy(PAGE, ids).expect("an EWF clip");
    let a = s.paste(PAGE, &clip, by[0], by[1]).expect("pasted on EWF");
    s.retag_pasted(PAGE, &a);
    s.number_pasted_terminals(PAGE, &a);
    let c = k.copy(sheet, ids).expect("a kloxy clip");
    assert!(!c.is_empty());
    let b = k.paste(sheet, &c, by, true).expect("pasted on kloxy");
    compare(s, k, sheet, "pasting");
    (a, b)
}

#[test]
fn pasting_devices_wires_and_texts_gives_the_same_sheet_and_register_on_both_stores() {
    let (mut s, mut k, _, _p) = both("paste");
    let m = s.model(PAGE).unwrap();
    let ids: Vec<ElementId> = m.devices.iter().map(|d| d.id).chain(m.wires.iter().map(|w| w.id)).chain(m.junctions.iter().map(|j| j.id)).chain(m.texts.iter().map(|t| t.id)).collect();
    let (a, b) = paste_both(&mut s, &mut k, &ids, [20.0, -20.0]);
    assert_eq!(a, b.new, "the same new elements");
    assert!(b.retagged > 0, "devices drawn elsewhere get new tags");
}

#[test]
fn pasted_terminals_count_on_after_their_strip_on_both_stores() {
    let (mut s, mut k, _, _p) = both("paste-terminals");
    let m = s.model(PAGE).unwrap();
    let terminals: Vec<ElementId> = m.devices.iter().filter(|d| d.class == kxmodel::Class::Terminal).map(|d| d.id).take(3).collect();
    assert!(!terminals.is_empty(), "terminals on sheet {PAGE}");
    let (a, b) = paste_both(&mut s, &mut k, &terminals, [0.0, -40.0]);
    assert_eq!(a, b.new);
    assert!(b.numbered > 0, "the copies count on");
}
