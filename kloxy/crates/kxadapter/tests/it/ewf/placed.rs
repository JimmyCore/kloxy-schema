//! A drawing placed through the operations of the model lands the same on an EWF project and on its kloxy copy, and what
//! was placed captures as the drawing it came from, moved by the offset.

use super::parity::{both, compare, PAGE};
use kxkxp::drawing::Drawing;
use kxkxp::file::Item;
use kxmodel::edit::Book;
use kxmodel::ElementId;
use kxsdk::api::wiring::drawing::place_drawing;

/// The elements of sheet `page` that are not the form.
fn drawn(s: &kxewf::session::Session, page: i64) -> Vec<ElementId> {
    let m = s.model(page).unwrap();
    m.order.iter().copied().filter(|id| !m.form.contains(id)).collect()
}

/// Wires of a drawing as sorted pairs of points, optionally moved back by `by`.
fn wires(d: &Drawing, by: [f64; 2]) -> Vec<String> {
    let mut v: Vec<String> =
        d.items.iter().filter_map(|i| if let Item::Wire { a, b, .. } = i { Some(format!("{:.1},{:.1}>{:.1},{:.1}", a[0] - by[0], a[1] - by[1], b[0] - by[0], b[1] - by[1])) } else { None }).collect();
    v.sort();
    v
}

#[test]
fn a_captured_drawing_placed_on_both_stores_gives_the_same_model() {
    let (mut s, mut k, sheet, _p) = both("placed");
    let ids = drawn(&s, PAGE);
    let first = kxadapter::ewf::capture(&mut s, PAGE, &ids).expect("the sheet");
    // a sheet after the sample sheet, shifted by a whole grid step
    let target = Book::sheets(&s).iter().map(|i| i.number).find(|n| *n > PAGE).expect("a later sheet");
    let (to_s, to_k) = (s.open_sheet(target).unwrap(), k.open_sheet(target).unwrap());
    assert_eq!(to_s, to_k);
    let by = [40.0, -30.0];
    let a = place_drawing(&mut s, to_s, &first, by);
    let b = place_drawing(&mut k, to_k, &first, by);
    assert_eq!(a, b, "what placing reports");
    assert!(a.objects.len() > 20, "{} new elements, left out: {:?}", a.objects.len(), a.left_out);
    compare(&s, &k, to_s, "the placed drawing");
    assert!(a.left_out.is_empty(), "{:?}", a.left_out);
    assert!(a.renewed > 0, "the tags of the first sheet are taken in the same plant and place");
    let _ = sheet;

    // what was placed captures as what it came from: the same wires moved by the offset
    let again = kxadapter::ewf::capture(&mut s, target, &a.objects).expect("the sheet");
    let again_k = Drawing::capture(&mut k, to_k, &b.objects).expect("the sheet");
    assert_eq!(again.items.len(), again_k.items.len());
    assert_eq!(wires(&again, by), wires(&first, [0.0, 0.0]), "the wires keep their form");
    let devices = |d: &Drawing| d.items.iter().filter(|i| matches!(i, Item::Device(_))).count();
    assert_eq!(devices(&again), devices(&first), "every device came");
}

#[test]
fn a_saved_ewd_macro_reads_into_a_drawing_that_places_on_a_kloxy_sheet() {
    let (mut s, mut k, _sheet, p) = both("macro");
    // some devices with their wires, as a user would select them
    let m = s.model(PAGE).unwrap();
    let mut ids: Vec<ElementId> = m.devices.iter().filter(|d| d.placement.is_some()).take(4).flat_map(|d| d.members.clone()).collect();
    ids.extend(m.wires.iter().take(6).map(|w| w.id));
    let file = p.dir().join("probe.ewd");
    s.save_macro(PAGE, &ids, &file).expect("saved");
    let d = kxadapter::ewf::macro_drawing(&file).expect("read");
    let direct = kxadapter::ewf::capture(&mut s, PAGE, &ids).unwrap();
    let count = |d: &Drawing, f: fn(&Item) -> bool| d.items.iter().filter(|i| f(i)).count();
    assert_eq!(count(&d, |i| matches!(i, Item::Device(_))), count(&direct, |i| matches!(i, Item::Device(_))), "the devices of the macro");
    assert_eq!(count(&d, |i| matches!(i, Item::Wire { .. })), count(&direct, |i| matches!(i, Item::Wire { .. })), "the wires of the macro");
    assert!(d.items.len() >= 8 && !d.symbols.is_empty(), "{} items, {} symbols", d.items.len(), d.symbols.len());

    // it places on a kloxy sheet with everything it needs, and keeps what a macro keeps
    let target = Book::sheets(&k).iter().map(|i| i.number).find(|n| *n > PAGE).expect("a later sheet");
    let id = k.open_sheet(target).unwrap();
    let placed = place_drawing(&mut k, id, &d, [0.0, 0.0]);
    assert!(placed.left_out.is_empty(), "{:?}", placed.left_out);
    let again = Drawing::capture(&mut k, id, &placed.objects).expect("the sheet");
    assert_eq!(count(&again, |i| matches!(i, Item::Device(_))), count(&d, |i| matches!(i, Item::Device(_))), "every device came");
    assert_eq!(count(&again, |i| matches!(i, Item::Wire { .. })), count(&d, |i| matches!(i, Item::Wire { .. })), "every wire came");
}
