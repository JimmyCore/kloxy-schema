//! Editing existing wires: corner / end drag with re-routing, sideways
//! segment move, bend insertion and tidy-up.

use crate::common::*;
use kxewf::session::default_line_style;
use kxewf::session::wireedit::WireEdit;
use kxewf::session::Session;

fn open(name: &str) -> Option<(std::path::PathBuf, Session)> {
    let (base, dir) = setup(name)?;
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(11).unwrap();
    Some((base, s))
}

fn lines(s: &Session, page: i64) -> Vec<[f64; 4]> {
    let d = s.doc(page).unwrap();
    d.objects.iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line")).filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[2], v[3]]).collect()
}

fn free(a: [f64; 2], c: [f64; 2]) -> Vec<[f64; 2]> {
    vec![a, c]
}

/// L-shaped chain in an empty corner of the sheet: horizontal then vertical.
fn chain(s: &mut Session) -> (kxmodel::ElementId, kxmodel::ElementId) {
    let st = default_line_style();
    let h = s.add_line(11, [1000.0, 700.0], [1100.0, 700.0], &st).unwrap();
    let v = s.add_line(11, [1100.0, 700.0], [1100.0, 760.0], &st).unwrap();
    (h, v)
}

#[test]
fn corner_drag_reroutes_both_segments() {
    let (_b, mut s) = open("we_corner_drag_reroutes_both_segments").expect("Testprojekt oder Bibliothek fehlt");
    let before = lines(&s, 11).len();
    let (h, _v) = chain(&mut s);
    // drag the corner (end 1 of the horizontal line) down-left; straight routing
    let e = s.plan_wire_end(11, h, 1, [1060.0, 730.0], &free).unwrap();
    assert_eq!(e.remove.len(), 2);
    assert_eq!(e.add.len(), 2);
    s.apply_wire_edit(11, &e, false);
    let l = lines(&s, 11);
    assert_eq!(l.len(), before + 2);
    assert!(l.contains(&[1000.0, 700.0, 1060.0, 730.0]), "{l:?}");
    assert!(l.contains(&[1100.0, 760.0, 1060.0, 730.0]), "{l:?}");
}

#[test]
fn corner_drag_with_ortho_route_keeps_right_angles() {
    let (_b, mut s) = open("we_corner_drag_with_ortho_route_keeps_right_angles").expect("Testprojekt oder Bibliothek fehlt");
    let (h, _v) = chain(&mut s);
    let ortho = |a: [f64; 2], c: [f64; 2]| -> Vec<[f64; 2]> {
        if a[0] == c[0] || a[1] == c[1] {
            vec![a, c]
        } else {
            vec![a, [c[0], a[1]], c]
        }
    };
    let e = s.plan_wire_end(11, h, 1, [1060.0, 730.0], &ortho).unwrap();
    s.apply_wire_edit(11, &e, false);
    for l in lines(&s, 11).iter().filter(|l| l[0] >= 1000.0 && l[1] >= 700.0) {
        assert!(l[0] == l[2] || l[1] == l[3], "diagonal segment {l:?}");
    }
}

#[test]
fn segment_move_stretches_perpendicular_neighbour() {
    let (_b, mut s) = open("we_segment_move_stretches_perpendicular_neighbour").expect("Testprojekt oder Bibliothek fehlt");
    let (h, _v) = chain(&mut s);
    // move the horizontal line down by 20: its free end moves along, the
    // vertical neighbour at the other end is shortened
    let e = s.plan_wire_mid(11, h, [0.0, 20.0]).unwrap();
    assert!(e.add.is_empty(), "no jog needed: {e:?}");
    s.apply_wire_edit(11, &e, false);
    let l = lines(&s, 11);
    assert!(l.contains(&[1000.0, 720.0, 1100.0, 720.0]), "{l:?}");
    assert!(l.contains(&[1100.0, 720.0, 1100.0, 760.0]), "{l:?}");
}

#[test]
fn segment_move_keeps_attached_ends_with_a_jog() {
    let (_b, mut s) = open("we_segment_move_keeps_attached_ends_with_a_jog").expect("Testprojekt oder Bibliothek fehlt");
    let st = default_line_style();
    // three collinear-ish pieces: moving the middle one sideways must keep
    // the outer ones where they are and connect them with jogs
    let a = s.add_line(11, [1000.0, 700.0], [1050.0, 700.0], &st).unwrap();
    let m = s.add_line(11, [1050.0, 700.0], [1100.0, 700.0], &st).unwrap();
    let _c = s.add_line(11, [1100.0, 700.0], [1150.0, 700.0], &st).unwrap();
    let _ = a;
    let e = s.plan_wire_mid(11, m, [0.0, 30.0]).unwrap();
    assert_eq!(e.add.len(), 2, "two jogs: {e:?}");
    s.apply_wire_edit(11, &e, false);
    let l = lines(&s, 11);
    assert!(l.contains(&[1050.0, 700.0, 1050.0, 730.0]), "{l:?}");
    assert!(l.contains(&[1100.0, 700.0, 1100.0, 730.0]), "{l:?}");
    assert!(l.contains(&[1050.0, 730.0, 1100.0, 730.0]), "{l:?}");
}

#[test]
fn split_and_tidy_are_inverse() {
    let (_b, mut s) = open("we_split_and_tidy_are_inverse").expect("Testprojekt oder Bibliothek fehlt");
    let st = default_line_style();
    let before = lines(&s, 11).len();
    let i = s.add_line(11, [1000.0, 700.0], [1100.0, 700.0], &st).unwrap();
    let (x, y) = s.split_wire(11, i, [1040.0, 700.0]).unwrap();
    assert_ne!(x, y);
    assert_eq!(lines(&s, 11).len(), before + 2);
    s.tidy_wires_at(11, &[[1040.0, 700.0]]);
    let l = lines(&s, 11);
    assert_eq!(l.len(), before + 1, "merged again");
    assert!(l.contains(&[1000.0, 700.0, 1100.0, 700.0]) || l.contains(&[1100.0, 700.0, 1000.0, 700.0]), "{l:?}");
}

#[test]
fn ends_on_device_connections_are_fixed() {
    let (_b, s) = open("we_ends_on_device_connections_are_fixed").expect("Testprojekt oder Bibliothek fehlt");
    let d = s.doc(11).unwrap();
    // some wire end of the sample lies on a connection; it must not be draggable
    let mut found_fixed = false;
    for (i, o) in d.objects.iter().enumerate() {
        if o.raw_kind() != "Line" {
            continue;
        }
        for end in 0..2 {
            if !s.wire_end_free(11, eid(&s, 11, i), end) {
                found_fixed = true;
                assert!(s.plan_wire_end(11, eid(&s, 11, i), end, [0.0, 0.0], &free).is_none());
            }
        }
    }
    assert!(found_fixed, "sample has wires on connections");
    let _: Option<WireEdit> = None;
}

fn ortho_route(a: [f64; 2], c: [f64; 2], axis: bool) -> Vec<[f64; 2]> {
    if !axis || a[0] == c[0] || a[1] == c[1] {
        vec![a, c]
    } else {
        vec![a, [c[0], a[1]], c]
    }
}

#[test]
fn chain_is_the_whole_run() {
    let (_b, mut s) = open("we_chain").expect("Testprojekt oder Bibliothek fehlt");
    let (h, v) = chain(&mut s);
    let c = s.wire_chain(11, h);
    assert_eq!(c.len(), 2);
    assert!(c.contains(&h) && c.contains(&v));
    let (a, b) = s.chain_ends(11, &c).unwrap();
    let ends = [a, b];
    assert!(ends.contains(&[1000.0, 700.0]) && ends.contains(&[1100.0, 760.0]), "{ends:?}");
}

#[test]
fn moving_one_segment_drags_the_attached_one_along() {
    // the case from the screenshot: L-shaped wire, the vertical piece is
    // moved sideways – the horizontal piece must stay connected
    let (_b, mut s) = open("we_move_attached").expect("Testprojekt oder Bibliothek fehlt");
    let (_h, v) = chain(&mut s);
    s.move_with_wires(11, &[v], [30.0, 0.0], &ortho_route, false);
    let l = lines(&s, 11);
    assert!(l.contains(&[1130.0, 700.0, 1130.0, 760.0]), "vertical moved: {l:?}");
    assert!(l.iter().any(|x| (*x == [1000.0, 700.0, 1130.0, 700.0]) || (*x == [1130.0, 700.0, 1000.0, 700.0])), "horizontal stretched, still connected: {l:?}");
    assert!(s.doc(11).unwrap().obj(v).is_some(), "moved line keeps its id");
}

#[test]
fn moving_perpendicular_keeps_right_angles() {
    let (_b, mut s) = open("we_move_perp").expect("Testprojekt oder Bibliothek fehlt");
    let (_h, v) = chain(&mut s);
    // vertical piece moved up/right: the horizontal neighbour is laid again eckig
    s.move_with_wires(11, &[v], [30.0, 20.0], &ortho_route, false);
    for l in lines(&s, 11).iter().filter(|l| l[0] >= 1000.0 && l[1] >= 700.0 && l[0] <= 1200.0) {
        assert!(l[0] == l[2] || l[1] == l[3], "diagonal segment {l:?}");
    }
    // the run is still connected end to end. (1000, 700) lies on a vertical wire of page 11 (a T branch): the branch slides
    // along that wire by the vertical part of the move, the horizontal piece stays straight
    let l = lines(&s, 11);
    let start = l.iter().position(|x| x[0] == 1000.0 && x[1] == 720.0 || x[2] == 1000.0 && x[3] == 720.0).expect("branch slid to (1000, 720)");
    let mut idx = None;
    for (i, o) in s.doc(11).unwrap().objects.iter().enumerate() {
        if o.raw_kind() == "Line" && o.raw_nums("line").map(|v| v[..4] == l[start][..]).unwrap_or(false) {
            idx = Some(i);
        }
    }
    let run = s.wire_chain(11, eid(&s, 11, idx.unwrap()));
    let (a, b) = s.chain_ends(11, &run).unwrap();
    assert!([a, b].contains(&[1000.0, 720.0]) && [a, b].contains(&[1130.0, 780.0]), "{a:?} {b:?}");
}

/// Like `moving_perpendicular_keeps_right_angles`, but in a really empty area (no branch at the fixed end): the
/// horizontal neighbour is laid again with right angles and the run still hangs at its old start. The neighbour keeps its
/// id: its piece at the fixed end is the same wire, only the rest of the new path is new.
#[test]
fn moving_perpendicular_in_an_empty_area_relays_the_neighbour() {
    let (_b, mut s) = open("we_move_perp_empty").expect("test data Schema_A3 (cargo xtask testdata)");
    let st = default_line_style();
    let h = s.add_line(11, [5000.0, 700.0], [5100.0, 700.0], &st).unwrap();
    let v = s.add_line(11, [5100.0, 700.0], [5100.0, 760.0], &st).unwrap();
    s.move_with_wires(11, &[v], [30.0, 20.0], &ortho_route, false);
    let l: Vec<[f64; 4]> = lines(&s, 11).into_iter().filter(|l| l[0] >= 4900.0).collect();
    assert!(l.iter().all(|l| l[0] == l[2] || l[1] == l[3]), "diagonal segment {l:?}");
    assert!(l.iter().any(|x| [x[0], x[1]] == [5000.0, 700.0] || [x[2], x[3]] == [5000.0, 700.0]), "still starts at (5000, 700): {l:?}");
    assert!(l.iter().any(|x| [x[0], x[1]] == [5130.0, 780.0] || [x[2], x[3]] == [5130.0, 780.0]), "{l:?}");
    let m = s.model(11).unwrap();
    let kept = m.wires.iter().find(|x| x.id == h).expect("the neighbour keeps its id");
    assert!(kxmodel::same(kept.a, [5000.0, 700.0]) || kxmodel::same(kept.b, [5000.0, 700.0]), "{kept:?}");
}

/// A following wire that stays straight is only stretched: same wire, same id, no new piece.
#[test]
fn a_straight_following_wire_is_stretched_not_replaced() {
    let (_b, mut s) = open("we_stretch").expect("test data Schema_A3 (cargo xtask testdata)");
    let st = default_line_style();
    let h = s.add_line(11, [5000.0, 700.0], [5100.0, 700.0], &st).unwrap();
    let v = s.add_line(11, [5100.0, 700.0], [5100.0, 760.0], &st).unwrap();
    let before = s.model(11).unwrap().wires.len();
    s.move_with_wires(11, &[v], [30.0, 0.0], &ortho_route, false);
    let m = s.model(11).unwrap();
    assert_eq!(m.wires.len(), before, "no piece added");
    let w = m.wires.iter().find(|x| x.id == h).expect("same id");
    assert!(kxmodel::same(w.a, [5000.0, 700.0]) && kxmodel::same(w.b, [5130.0, 700.0]), "{w:?}");
}

/// A stub from a rail whose lower end moves along: the branch slides along the rail, the stub stays straight, nothing lies
/// twice on the rail. If something hangs on the stub, it does not slide (the connection would stay behind).
#[test]
fn a_stub_slides_along_its_rail_unless_something_hangs_on_it() {
    let (_b, mut s) = open("we_slide").expect("Testprojekt oder Bibliothek fehlt");
    let st = default_line_style();
    s.add_line(11, [5000.0, 704.0], [5400.0, 704.0], &st).unwrap();
    s.add_line(11, [5200.0, 704.0], [5200.0, 804.0], &st).unwrap();
    let m = s.add_line(11, [5200.0, 804.0], [5100.0, 804.0], &st).unwrap();
    s.move_with_wires(11, &[m], [30.0, 0.0], &ortho_route, false);
    let l: Vec<[f64; 4]> = lines(&s, 11).into_iter().filter(|l| l[0] >= 4900.0).collect();
    assert!(l.iter().any(|x| *x == [5230.0, 704.0, 5230.0, 804.0] || *x == [5230.0, 804.0, 5230.0, 704.0]), "stub slid: {l:?}");
    let on_rail = l.iter().filter(|x| x[1] == 704.0 && x[3] == 704.0).count();
    assert_eq!(on_rail, 1, "nothing doubled on the rail: {l:?}");

    let (_b, mut s) = open("we_slide_branch").expect("Testprojekt oder Bibliothek fehlt");
    s.add_line(11, [5000.0, 704.0], [5400.0, 704.0], &st).unwrap();
    s.add_line(11, [5200.0, 704.0], [5200.0, 804.0], &st).unwrap();
    let m = s.add_line(11, [5200.0, 804.0], [5100.0, 804.0], &st).unwrap();
    // a branch in the middle of the stub; the path as the blind L-shape (`kxcore::tools::follow_route`): longer leg first
    s.add_line(11, [5200.0, 754.0], [5300.0, 754.0], &st).unwrap();
    let longer_first = |a: [f64; 2], c: [f64; 2], _axis: bool| if (c[1] - a[1]).abs() >= (c[0] - a[0]).abs() { vec![a, [a[0], c[1]], c] } else { vec![a, [c[0], a[1]], c] };
    s.move_with_wires(11, &[m], [30.0, 0.0], &longer_first, false);
    let l: Vec<[f64; 4]> = lines(&s, 11).into_iter().filter(|l| l[0] >= 4900.0).collect();
    let held = l.iter().any(|x| x[0] == 5200.0 && x[2] == 5200.0 && x[1].min(x[3]) < 754.0 && x[1].max(x[3]) > 754.0);
    assert!(held, "the branch at (5200, 754) still sits on the stub: {l:?}");
}

#[test]
fn reroute_chain_direct_and_eckig() {
    let (_b, mut s) = open("we_reroute").expect("Testprojekt oder Bibliothek fehlt");
    let (h, _v) = chain(&mut s);
    let run = s.wire_chain(11, h);
    let straight = |a: [f64; 2], c: [f64; 2]| vec![a, c];
    let e = s.plan_reroute_chain(11, &run, &straight).unwrap();
    let new = s.apply_wire_edit(11, &e, false);
    assert_eq!(new.len(), 1, "direct = one segment");
    let run = s.wire_chain(11, new[0]);
    let e = s.plan_reroute_chain(11, &run, &|a, c| ortho_route(a, c, true)).unwrap();
    let new = s.apply_wire_edit(11, &e, false);
    assert_eq!(new.len(), 2, "eckig = two segments");
}

/// Id of the object at place `i` (the tests count places).
fn eid(s: &kxewf::session::Session, page: i64, i: usize) -> kxmodel::ElementId {
    kxmodel::ElementId::from_u32(s.doc(page).unwrap().ids()[i])
}
