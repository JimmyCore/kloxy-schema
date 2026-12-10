//! Moves and look changes of the standard fixes and of the following wires give the bytes of the session's own paths,
//! each on a twin of the sample project.

use kxewf::session::Session;
use kxmodel::edit::Look;
use kxmodel::{ElementId, Field};
use kxsdk::standard::drawing::{apply_fixes, StdFix};
use kxsdk::wiring::follow::{move_following, FollowRouter};

const PAGE: i64 = 102;

fn twin(tag: &str) -> (Session, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("follow-{tag}"));
    let mut s = Session::open(p.path()).expect("sample project");
    s.ensure_loaded(PAGE).unwrap();
    (s, p)
}

fn bytes(s: &Session) -> Vec<u8> {
    s.doc(PAGE).unwrap().to_bytes()
}

/// The session's path before moves went through the operation: the router of the wiring, then the move with wires.
fn old_move(s: &mut Session, ids: &[ElementId], d: [f64; 2], grid: f64, dots: bool) {
    let router = FollowRouter::of_session(s, PAGE, ids, d, grid);
    s.move_with_wires(PAGE, ids, d, &|a, c, axis| router.route(a, c, axis), dots);
}

#[test]
fn a_device_moves_with_its_wires_around_the_other_nets_like_before() {
    let (mut a, _pa) = twin("dev-a");
    let (mut b, _pb) = twin("dev-b");
    let m = a.model(PAGE).unwrap();
    let q2 = m.devices.iter().find(|d| d.tag() == "-102Q2").expect("-102Q2").clone();
    for dots in [true, false] {
        move_following(&mut a, PAGE, &q2.members, [10.0, -20.0], 5.0, dots);
        old_move(&mut b, &q2.members, [10.0, -20.0], 5.0, dots);
        assert_eq!(bytes(&a), bytes(&b), "dots {dots}");
    }
    assert!(a.router.is_none(), "the session keeps its own state");
}

#[test]
fn a_text_of_a_device_moves_alone_like_before() {
    let (mut a, _pa) = twin("text-a");
    let (mut b, _pb) = twin("text-b");
    let m = a.model(PAGE).unwrap();
    let tag = m.devices.iter().find(|d| d.tag() == "-102Q2").and_then(|d| d.text(&Field::Tag)).expect("the tag text").id;
    let gone = ElementId::from_u32(m.next_id.as_u32() + 50);
    move_following(&mut a, PAGE, &[gone, tag], [0.0, 10.0], 10.0, true);
    old_move(&mut b, &[tag], [0.0, 10.0], 10.0, true);
    assert_eq!(bytes(&a), bytes(&b));
    let dev = a.model(PAGE).unwrap().devices.iter().find(|d| d.tag() == "-102Q2").unwrap().at;
    assert_eq!(dev, m.devices.iter().find(|d| d.tag() == "-102Q2").unwrap().at, "the device stays");
}

#[test]
fn the_fixes_of_the_standard_change_looks_and_move_devices_like_the_session_does() {
    let (mut a, _pa) = twin("fix-a");
    let (mut b, _pb) = twin("fix-b");
    let m = a.model(PAGE).unwrap();
    let text = m.devices.iter().find_map(|d| d.text(&Field::Tag).map(|t| t.id)).expect("a tag");
    let wire = m.wires.first().expect("a wire").id;
    let dev = m.devices.iter().find(|d| d.tag() == "-102Q2").unwrap().clone();
    let gone = ElementId::from_u32(m.next_id.as_u32() + 50);
    let fixes = [
        StdFix::Styles {
            page: PAGE,
            changes: vec![(text, Look::TextSize(11.0)), (text, Look::Bold(true)), (text, Look::Font("Courier".into())), (wire, Look::LineWidth(2.0)), (gone, Look::Bold(false))],
        },
        StdFix::Moves { page: PAGE, moves: vec![(dev.symbol, [0.0, 10.0])] },
    ];
    assert_eq!(apply_fixes(&mut a, &fixes, true).unwrap(), 5, "four looks and a move; the element that is gone is skipped");
    let grid = Some(a.doc(PAGE).unwrap().header().grid).filter(|g| *g > 0.0).unwrap_or(10.0);

    use kxewf::style::Attr;
    let face = b.doc(PAGE).unwrap().obj(text).unwrap().style.tface() | 1;
    b.set_obj_style(PAGE, text, Attr::Tsize, "11");
    b.set_obj_style(PAGE, text, Attr::Tface, &face.to_string());
    b.set_obj_style(PAGE, text, Attr::Tfont, "Courier");
    b.set_obj_style(PAGE, wire, Attr::Lsize, "2");
    let ids = b.expand_groups(PAGE, &[dev.symbol]);
    old_move(&mut b, &ids, [0.0, 10.0], grid, true);
    assert_eq!(bytes(&a), bytes(&b));
}
