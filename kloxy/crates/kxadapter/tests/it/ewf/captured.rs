//! A drawing captured from a sheet: the same from an EWF sheet and from its kloxy copy.

use super::parity::{both, PAGE};
use kxkxp::drawing::Drawing;
use kxkxp::file::Item;
use kxmodel::ElementId;

/// Every element of the sample sheet that is not part of the form.
fn drawn(s: &kxewf::session::Session) -> Vec<ElementId> {
    let m = s.model(PAGE).unwrap();
    m.order.iter().copied().filter(|id| !m.form.contains(id)).collect()
}

/// Both drawings are the same; else the first part that differs.
fn same(a: &Drawing, b: &Drawing, what: &str) {
    fn first<T: PartialEq + std::fmt::Debug>(name: &str, a: &[T], b: &[T], what: &str) {
        if let Some(k) = (0..a.len().max(b.len())).find(|k| a.get(*k) != b.get(*k)) {
            panic!(
                "{what}: {name} ({} / {}) differ first at {k}:
  ewf    {:?}
  kloxy  {:?}",
                a.len(),
                b.len(),
                a.get(k),
                b.get(k)
            );
        }
    }
    first("items", &a.items, &b.items, what);
    first("placements", &a.placements, &b.placements, what);
    first("devices", &a.devices, &b.devices, what);
    first("symbols", &a.symbols, &b.symbols, what);
}

#[test]
fn a_selection_captured_from_either_store_gives_the_same_drawing() {
    let (mut s, mut k, sheet, _p) = both("capture");
    let ids = drawn(&s);
    let a = kxadapter::ewf::capture(&mut s, PAGE, &ids).expect("the sheet");
    let b = Drawing::capture(&mut k, sheet, &ids).expect("the sheet");
    same(&a, &b, "the whole sheet without its form");
    let count = |f: &dyn Fn(&Item) -> bool| a.items.iter().filter(|i| f(i)).count();
    assert!(count(&|i| matches!(i, Item::Device(_))) > 5 && count(&|i| matches!(i, Item::Wire { .. })) > 5, "devices and wires");
    assert!(!a.items.iter().any(|i| matches!(i, Item::Form { .. })), "no form parts");
    assert!(!a.placements.is_empty() && !a.symbols.is_empty() && !a.devices.is_empty(), "with their register and symbols");
    assert!(a.bbox().is_some());

    // one part of a device names it whole, with its placement and symbol only
    let m = s.model(PAGE).unwrap();
    let d = m.devices.iter().find(|d| d.placement.is_some() && d.members.len() > 2).expect("a device with parts");
    let one = kxadapter::ewf::capture(&mut s, PAGE, &[d.members[1]]).unwrap();
    same(&one, &Drawing::capture(&mut k, sheet, &[d.members[1]]).unwrap(), "one device");
    assert_eq!(one.items.len(), 1, "{one:?}");
    assert_eq!(one.placements.iter().map(|p| p.id).collect::<Vec<_>>(), [d.placement.unwrap().as_i64()]);
    assert_eq!(one.symbols.len(), 1);
}
