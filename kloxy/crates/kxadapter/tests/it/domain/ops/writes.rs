//! The helpers by sheet number give the bytes of the session's own write paths, each on a twin of the sample project.

use kxewf::session::{default_line_style, Session};
use kxmodel::{ElementId, Field, Sheet, What};
use kxsdk::api::ops;
use std::sync::Arc;

const PAGE: i64 = 102;

fn twin(tag: &str) -> (Session, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("ops-{tag}"));
    let mut s = Session::open(p.path()).expect("sample project");
    s.ensure_loaded(PAGE).unwrap();
    (s, p)
}

fn model(s: &Session) -> Arc<Sheet> {
    s.model(PAGE).unwrap()
}

fn bytes(s: &Session) -> Vec<u8> {
    s.doc(PAGE).unwrap().to_bytes()
}

#[test]
fn texts_are_set_like_the_session_does_for_every_kind() {
    let (mut a, _pa) = twin("text-a");
    let (mut b, _pb) = twin("text-b");
    let m = model(&a);
    let tag = m.devices.iter().find_map(|d| d.text(&Field::Tag).map(|t| t.id)).expect("a tag");
    let pin = m.devices.iter().find_map(|d| d.pins.first().map(|p| p.id)).expect("a pin");
    let desc = m.devices.iter().find_map(|d| d.text(&Field::Desc).map(|t| t.id));
    let free = m.texts.first().map(|t| t.id);
    let mut targets: Vec<ElementId> = vec![tag, pin];
    targets.extend(desc);
    targets.extend(free);
    assert!(matches!(m.what(pin), What::Device { .. }));
    for (n, id) in targets.iter().enumerate() {
        let text = format!("-X{n}");
        ops::set_text(&mut a, PAGE, *id, &text).unwrap();
        b.set_object_text(PAGE, *id, &text);
    }
    assert_eq!(bytes(&a), bytes(&b));
}

#[test]
fn a_wire_with_the_wire_style_or_a_thin_style_is_drawn_like_the_session_does() {
    let (mut a, _pa) = twin("wire-a");
    let (mut b, _pb) = twin("wire-b");
    let area = model(&a).header.page_area().expect("page area");
    let o = [area[0] + 20.0, area[1] + 20.0];
    let mut thin = default_line_style();
    thin.set(kxewf::style::Attr::Lsize, "0.5");
    let styles = [None, Some(default_line_style()), Some(thin)];
    for (n, st) in styles.iter().enumerate() {
        let (p, q) = ([o[0], o[1] + 20.0 * n as f64], [o[0] + 100.0, o[1] + 20.0 * n as f64]);
        assert!(!ops::add_wires(&mut a, PAGE, &[(p, q)], st.as_ref().map(kxewf::session::store::stroke_of_style).as_ref(), true).is_empty());
        b.add_wire(PAGE, p, q, &st.clone().unwrap_or_else(default_line_style));
    }
    assert_eq!(bytes(&a), bytes(&b));
}

#[test]
fn deleting_skips_what_is_gone_and_takes_a_device_whole() {
    let (mut a, _pa) = twin("delete-a");
    let (mut b, _pb) = twin("delete-b");
    let m = model(&a);
    let dev = m.devices.first().expect("a device").id;
    let gone = ElementId::from_u32(m.next_id.as_u32() + 50);
    ops::delete(&mut a, PAGE, &[gone, dev]).unwrap();
    b.delete_objects(PAGE, &[dev]);
    assert_eq!(bytes(&a), bytes(&b));
    assert!(model(&a).devices.iter().all(|d| d.id != dev));
}

#[test]
fn a_definition_is_placed_like_the_session_places_its_file_on_a_sheet_not_yet_open() {
    let p = kxtest::Projekt::mehrzweckhalle("ops-place-a");
    let q = kxtest::Projekt::mehrzweckhalle("ops-place-b");
    let (mut a, mut b) = (Session::open(p.path()).unwrap(), Session::open(q.path()).unwrap());
    let lib = kxtest::vendor("MacSchema_Data/Bibliotheken/Elektrotechnik.ewl");
    let def = crate::domain::read_symbol(&kxmodel::library::Library::open(&lib).find("ETR016").expect("ETR016")).unwrap();
    let at = [400.0, 400.0];
    let new = ops::place(&mut a, PAGE, &def, at, Some("-102K7")).unwrap();
    let old = b.place_symbol(PAGE, &kxewf::symdef::symbol_file_of(&def).unwrap(), at, Some("-102K7")).unwrap();
    assert_eq!(new, old);
    assert_eq!(bytes(&a), bytes(&b));
    assert!(ops::place(&mut a, 9999, &def, at, None).is_err());
}

#[test]
fn an_unknown_sheet_number_is_refused_with_a_reason() {
    let (mut a, _pa) = twin("nosheet");
    let e = ops::apply(&mut a, 9999, |sheet| kxmodel::edit::Edit::AddJunction { sheet, at: [0.0, 0.0] }).unwrap_err();
    assert!(e.to_string().contains("9999"), "{e}");
}

#[test]
fn thin_lines_are_drawn_without_dots_like_the_session_does() {
    let (mut a, _pa) = twin("thin-a");
    let (mut b, _pb) = twin("thin-b");
    let area = model(&a).header.page_area().expect("page area");
    let o = [area[0] + 40.0, area[1] + 40.0];
    // a wire, and a thin run whose second piece ends on its middle
    for s in [&mut a, &mut b] {
        s.add_line(PAGE, o, [o[0] + 100.0, o[1]], &default_line_style());
    }
    let mut thin = default_line_style();
    thin.set(kxewf::style::Attr::Lsize, "0.5");
    let pieces = [([o[0] + 50.0, o[1] + 60.0], [o[0] + 50.0, o[1] + 30.0]), ([o[0] + 50.0, o[1] + 30.0], [o[0] + 50.0, o[1]])];
    let new = ops::add_wires(&mut a, PAGE, &pieces, Some(&kxewf::session::store::stroke_of_style(&thin)), true);
    let lines: Vec<ElementId> = pieces.iter().filter_map(|(p, q)| b.add_line(PAGE, *p, *q, &thin)).collect();
    b.auto_junctions(PAGE, &lines);
    assert_eq!(new.len(), 2, "two lines and no dot: {new:?}");
    assert_eq!(bytes(&a), bytes(&b));
}

#[test]
fn a_text_without_an_operation_of_its_own_is_set_like_the_session_does() {
    let p = kxtest::Projekt::mehrzweckhalle("ops-othertext-a");
    let q = kxtest::Projekt::mehrzweckhalle("ops-othertext-b");
    let (mut a, mut b) = (Session::open(p.path()).unwrap(), Session::open(q.path()).unwrap());
    let mut found = None;
    for (page, _) in a.page_list() {
        a.ensure_loaded(page).unwrap();
        let m = a.model(page).unwrap();
        let second = m.devices.iter().find_map(|d| d.texts.iter().enumerate().find(|(i, t)| d.texts[..*i].iter().any(|u| u.field == t.field)).map(|(_, t)| t.id));
        if let Some(id) = second.or_else(|| m.loose_texts.first().map(|t| t.id)) {
            found = Some((page, id));
            break;
        }
    }
    let (page, id) = found.expect("the sample has a second text of a field or a loose text");
    b.ensure_loaded(page).unwrap();
    ops::set_text(&mut a, page, id, "Probe").unwrap();
    b.set_object_text(page, id, "Probe");
    assert_eq!(a.doc(page).unwrap().to_bytes(), b.doc(page).unwrap().to_bytes());
}

#[test]
fn a_wire_continues_in_the_style_of_the_wire_it_starts_at() {
    let (mut a, _pa) = twin("like-a");
    let (mut b, _pb) = twin("like-b");
    let area = model(&a).header.page_area().expect("page area");
    let o = [area[0] + 40.0, area[1] + 40.0];
    let mut st = default_line_style();
    st.set(kxewf::style::Attr::Lcaps, "0");
    let like = a.add_line(PAGE, o, [o[0] + 100.0, o[1]], &st).unwrap();
    b.add_line(PAGE, o, [o[0] + 100.0, o[1]], &st);
    let piece = ([o[0] + 100.0, o[1]], [o[0] + 100.0, o[1] + 40.0]);
    let new = ops::add_wires_like(&mut a, PAGE, &[piece], Some(like), true);
    b.add_wire(PAGE, piece.0, piece.1, &st);
    assert_eq!(bytes(&a), bytes(&b));
    assert_eq!(a.doc(PAGE).unwrap().obj(new[0]).unwrap().style.get(kxewf::style::Attr::Lcaps), Some("0"));
    // a wire that is gone: drawn like the wires of the project
    let gone = ElementId::from_u32(model(&a).next_id.as_u32() + 50);
    let plain = ops::add_wires_like(&mut a, PAGE, &[([o[0], o[1] + 80.0], [o[0] + 50.0, o[1] + 80.0])], Some(gone), false);
    assert_eq!(a.doc(PAGE).unwrap().obj(plain[0]).unwrap().style.get(kxewf::style::Attr::Lcaps), default_line_style().get(kxewf::style::Attr::Lcaps));
}
