//! Pipes, flow arrows and medium codes on a principle sheet of the sample project.

use super::{ewf_library, principle_sheet};
use kxewf::library::SymbolFile;
use kxewf::session::Session;
use kxsdk::api::principle::arrows::{place_arrow, place_label, route_pipe};
use kxsdk::api::principle::media::{medium_of, style, MEDIA};

#[test]
fn a_pipe_between_two_points_has_right_angles_and_the_medium() {
    let (_scratch, dir) = crate::domain::sample("routepipe");
    let mut s = Session::open(&dir).unwrap();
    principle_sheet(&mut s, 102, 50, "Prinzip");
    let kw = MEDIA.iter().find(|m| m.short == "KW").unwrap();
    let new = route_pipe(&mut s, 50, [100.0, 100.0], [300.0, 200.0], &style(kw), kxsdk::api::wiring::linemode::LineMode::Ortho, &[], 10.0);
    assert_eq!(new.len(), 2, "one corner");
    let d = s.doc(50).unwrap();
    for i in &new {
        let v = d.obj(*i).unwrap().raw_nums("line").unwrap();
        assert!(v[0] == v[2] || v[1] == v[3], "right angles: {v:?}");
        assert!(medium_of(&kxewf::session::store::stroke_of_style(&d.obj(*i).unwrap().style)).is_some_and(|m| m.short == "KW"));
    }
    // the legs meet: the net has both
    let g = kxewf::session::nets::page_graph(d);
    assert_eq!(g.nets.len(), 1);
}

/// A placed three-way valve turns around its insertion point: ports, picture and the wire on its port.
#[test]
fn a_placed_symbol_turns_with_its_ports_and_wires() {
    use kxmodel::transform::Transform;
    let (_scratch, dir) = crate::domain::sample("rotate-sym");
    let hlk = ewf_library("HLK-Technik");
    let mut s = Session::open(&dir).unwrap();
    principle_sheet(&mut s, 102, 50, "Prinzip");
    let sym = SymbolFile::load(&hlk.find("KTY003").unwrap()).unwrap();
    let at = [300.0, 600.0];
    let range = s.place_symbol(50, &sym, at, None).unwrap();
    let ports = |s: &Session| {
        let mut v: Vec<[f64; 2]> = s.port_points(50).into_iter().map(|p| p.0).collect();
        v.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        v
    };
    let before = ports(&s);
    assert!(before.len() >= 2, "{before:?}");
    // a wire on the first port
    let w = s.add_line(50, before[0], [before[0][0] - 40.0, before[0][1]], &kxewf::session::default_line_style()).unwrap();
    assert_eq!(s.rotate_symbols(50, &range, Transform::Rot90), 1);
    let after = ports(&s);
    let rot = |p: [f64; 2]| [at[0] - (p[1] - at[1]), at[1] + (p[0] - at[0])];
    let mut want: Vec<[f64; 2]> = before.iter().map(|p| rot(*p)).collect();
    want.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    assert_eq!(after, want, "ports turned 90° left about the insertion point");
    // the wire end went with its port
    let l = s.doc(50).unwrap().obj(w).unwrap().raw_nums("line").unwrap();
    assert_eq!([l[0], l[1]], rot(before[0]), "wire follows");
    // the picture turned with it: what is drawn spans the turned frame of the original
    let extent = |s: &Session| {
        let d = s.doc(50).unwrap();
        let mut prims = Vec::new();
        for o in d.objs(&range) {
            kxewf::draw::object_prims(d, o, &(), &mut prims);
        }
        let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for p in &prims {
            if let kxmodel::draw::Prim::Path { pts, .. } = p {
                for q in pts {
                    bb = [bb[0].min(q[0]), bb[1].min(q[1]), bb[2].max(q[0]), bb[3].max(q[1])];
                }
            }
        }
        bb
    };
    let turned = extent(&s);
    assert!(turned[0] > at[0] - 60.0 && turned[2] < at[0] + 60.0 && turned[1] > at[1] - 60.0 && turned[3] < at[1] + 60.0, "picture stays around the insertion point: {turned:?}");
    // four quarter turns are the identity; the file saves and reads back
    for _ in 0..3 {
        s.rotate_symbols(50, &range, Transform::Rot90);
    }
    assert_eq!(ports(&s), before);
    let restored = extent(&s);
    assert!(restored[2] - restored[0] > 1.0);
    s.rotate_symbols(50, &range, Transform::Rot90);
    s.save().unwrap();
    let mut again = Session::open(&dir).unwrap();
    again.ensure_loaded(50).unwrap();
    let mut v: Vec<[f64; 2]> = again.port_points(50).into_iter().map(|p| p.0).collect();
    v.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    assert_eq!(v, after);
}

#[test]
fn arrow_and_label_are_put_on_a_real_sheet() {
    let (_scratch, dir) = crate::domain::sample("pipearrow");
    let mut s = Session::open(&dir).unwrap();
    principle_sheet(&mut s, 102, 50, "Prinzip");
    let hv = MEDIA.iter().find(|m| m.short == "HV").unwrap();
    let i = s.add_line(50, [100.0, 100.0], [300.0, 100.0], &kxewf::session::store::style_of_stroke(&style(hv))).unwrap();
    let line = s.doc(50).unwrap().obj(i).unwrap().raw_nums("line").unwrap();
    let (a, b) = ([line[0], line[1]], [line[2], line[3]]);
    let arrow = place_arrow(&mut s, 50, hv, a, b, [180.0, 104.0], true).unwrap();
    let o = s.doc(50).unwrap().obj(arrow).unwrap();
    assert_eq!(o.raw_kind(), "Poly");
    let text = place_label(&mut s, 50, hv, a, b, [180.0, 104.0]).unwrap();
    assert_eq!(s.doc(50).unwrap().obj(text).unwrap().text().as_deref(), Some("HV"));
    // the arrow is no wire: the line net stays one line
    let g = kxewf::session::nets::page_graph(s.doc(50).unwrap());
    assert_eq!(g.nets.iter().map(|n| n.wires.len()).sum::<usize>(), 1);
}
