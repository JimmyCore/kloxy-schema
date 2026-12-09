//! The helpers give the bytes of the session's own write paths, on a twin of the sample project each.

use super::edits;
use crate::workspace::Workspace;
use kxmodel::{ElementId, Sheet, What};
use std::sync::Arc;

const PAGE: i64 = 102;

fn twin(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("edits-{tag}"));
    (Workspace::open(p.path()), p)
}

fn model(w: &Workspace) -> Arc<Sheet> {
    w.doc.session.as_ref().unwrap().model(PAGE).unwrap()
}

fn bytes(w: &mut Workspace) -> Vec<u8> {
    w.doc.page_bytes(PAGE).0
}

/// A free spot to the right of everything, for new wires.
fn spot(m: &Sheet) -> [f64; 2] {
    let area = m.header.page_area().expect("page area");
    [area[0] + 20.0, area[1] + 20.0]
}

#[test]
fn texts_are_set_like_the_session_does_for_every_kind() {
    let (mut a, _pa) = twin("text-a");
    let (mut b, _pb) = twin("text-b");
    let m = model(&a);
    let tag = m.devices.iter().find_map(|d| d.text(&kxmodel::Field::Tag).map(|t| t.id)).expect("a tag");
    let pin = m.devices.iter().find_map(|d| d.pins.first().map(|p| p.id)).expect("a pin");
    let desc = m.devices.iter().find_map(|d| d.text(&kxmodel::Field::Desc).map(|t| t.id));
    let free = m.texts.first().map(|t| t.id);
    let mut targets: Vec<ElementId> = vec![tag, pin];
    targets.extend(desc);
    targets.extend(free);
    assert!(matches!(m.what(pin), What::Device { .. }));
    for (n, id) in targets.iter().enumerate() {
        let text = format!("-X{n}");
        edits::set_text(a.doc.session.as_mut().unwrap(), PAGE, *id, &text).unwrap();
        b.doc.session.as_mut().unwrap().set_object_text(PAGE, *id, &text);
    }
    assert_eq!(bytes(&mut a), bytes(&mut b));
}

#[test]
fn a_wire_with_the_wire_style_or_a_thin_style_is_drawn_like_the_session_does() {
    let (mut a, _pa) = twin("wire-a");
    let (mut b, _pb) = twin("wire-b");
    let o = spot(&model(&a));
    let mut thin = kxewf::session::default_line_style();
    thin.set(kxewf::style::Attr::Lsize, "0.5");
    let styles = [None, Some(kxewf::session::default_line_style()), Some(thin)];
    for (n, st) in styles.iter().enumerate() {
        let (p, q) = ([o[0], o[1] + 20.0 * n as f64], [o[0] + 100.0, o[1] + 20.0 * n as f64]);
        assert!(edits::add_wire(a.doc.session.as_mut().unwrap(), PAGE, p, q, st.as_ref()).is_some());
        b.doc.session.as_mut().unwrap().add_wire(PAGE, p, q, &st.clone().unwrap_or_else(kxewf::session::default_line_style));
    }
    assert_eq!(bytes(&mut a), bytes(&mut b));
}

#[test]
fn deleting_skips_what_is_gone_and_takes_a_device_whole() {
    let (mut a, _pa) = twin("delete-a");
    let (mut b, _pb) = twin("delete-b");
    let m = model(&a);
    let dev = m.devices.first().expect("a device").id;
    let gone = ElementId::from_u32(m.next_id.as_u32() + 50);
    edits::delete(a.doc.session.as_mut().unwrap(), PAGE, &[gone, dev]).unwrap();
    b.doc.session.as_mut().unwrap().delete_objects(PAGE, &[dev]);
    assert_eq!(bytes(&mut a), bytes(&mut b));
    assert!(model(&a).devices.iter().all(|d| d.id != dev));
}
