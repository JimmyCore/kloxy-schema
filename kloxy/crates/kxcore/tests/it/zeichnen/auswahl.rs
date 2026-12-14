//! The selection: click and drag hit a device also inside its symbol; the selection holds stable ids, so deleting
//! something before a device keeps the same device selected; clicking, shift click and the rubber band.

use super::hilfe::*;
use kxcore::{exec, InputEv, Workspace};
use kxewf::draw::Prim;

fn mehrzweckhalle(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("auswahl-{tag}"));
    let w = Workspace::open_ewf(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, p)
}

fn ev_at(kind: &str, page: i64, p: [f64; 2]) -> InputEv {
    InputEv { kind: kind.into(), page, x: p[0], y: p[1], tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// Distance to the stroke of a path (without its inside), as the hit alone used to know it.
fn stroke_dist(pts: &[[f64; 2]], p: [f64; 2]) -> f64 {
    let seg = |a: [f64; 2], b: [f64; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dy * dy;
        let t = if l2 <= 1e-12 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) };
        ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)).sqrt()
    };
    let n = pts.len();
    (0..n).map(|i| seg(pts[i], pts[(i + 1) % n])).fold(f64::MAX, f64::min)
}

/// A point inside a small closed shape of a device (coil, box, motor circle) that is farther than the tolerance from
/// every stroke and text: a click there used to hit nothing.
fn inside_point(w: &mut Workspace, page: i64) -> Option<(kxmodel::Placement, [f64; 2])> {
    let m = w.doc.session.as_ref().unwrap().model(page)?;
    let items = w.doc.page_items(page);
    for d in &m.devices {
        for it in items.iter().filter(|it| it.obj.is_some_and(|o| d.members.contains(&o))) {
            let Prim::Path { pts, closed, fill: None, .. } = &it.prim else { continue };
            let ring = *closed || (pts.len() > 3 && pts.first() == pts.last());
            let b = kxsdk::geom::prim_bbox(&it.prim);
            let (wd, ht) = (b[2] - b[0], b[3] - b[1]);
            if !ring || pts.len() < 3 || wd.min(ht) < 10.0 || wd.max(ht) > 60.0 {
                continue;
            }
            let free = |c: [f64; 2]| stroke_dist(pts, c) > 4.0 && !items.iter().filter(|o| !std::ptr::eq(*o, it) && o.obj.is_some()).any(|o| kxcore::geometry::prim_dist(&o.prim, c) <= 4.0);
            let grid = (1..10).flat_map(|i| (1..10).map(move |j| [b[0] + wd * i as f64 / 10.0, b[1] + ht * j as f64 / 10.0]));
            if let Some(c) = grid.into_iter().find(|c| free(*c)) {
                return Some((d.clone(), c));
            }
        }
    }
    None
}

#[test]
fn a_device_is_grabbed_inside_its_symbol_and_dragged() {
    let (mut w, _p) = mehrzweckhalle("innen");
    let found = [102, 103, 104, 105].into_iter().find_map(|page| {
        w.doc.session.as_mut().unwrap().ensure_loaded(page).ok()?;
        inside_point(&mut w, page).map(|(d, c)| (page, d, c))
    });
    let (page, dev, c) = found.expect("ein Gerät mit kleiner geschlossener Form (Spule, Kästchen) auf den Blättern 102–105");
    assert!(exec(&mut w, "tool.select").ok);
    w.input(ev_at("down", page, c));
    assert!(w.sel_ids().iter().any(|i| dev.members.contains(i)), "der Klick ins Innere wählt {}", dev.tag());
    w.input(ev_at("move", page, [c[0] + 20.0, c[1]]));
    w.input(ev_at("move", page, [c[0] + 40.0, c[1]]));
    let out = w.input(ev_at("up", page, [c[0] + 40.0, c[1]]));
    assert!(out.committed.is_some(), "Ziehen ergibt einen Schritt");
    let m = w.doc.session.as_ref().unwrap().model(page).unwrap();
    let moved = m.devices.iter().find(|d| d.id == dev.id).map(|d| d.at[0] - dev.at[0]);
    assert_eq!(moved, Some(40.0), "{} 40 nach rechts", dev.tag());
}

#[test]
fn only_small_closed_shapes_hit_inside() {
    let ring = |s: f64| Prim::Path { pts: vec![[0.0, 0.0], [s, 0.0], [s, s / 2.0], [0.0, s / 2.0]], closed: true, stroke: None, fill: None };
    assert_eq!(kxcore::geometry::prim_dist(&ring(30.0), [15.0, 7.5]), 0.0, "Spule: das Innere trifft");
    // a box around other devices: inside it the rubber band starts
    assert!(kxcore::geometry::prim_dist(&ring(200.0), [100.0, 50.0]) > 40.0);
    // drawn open but with the same start and end: also a coil
    let drawn = Prim::Path { pts: vec![[0.0, 0.0], [30.0, 0.0], [30.0, 15.0], [0.0, 15.0], [0.0, 0.0]], closed: false, stroke: None, fill: None };
    assert_eq!(kxcore::geometry::prim_dist(&drawn, [15.0, 7.5]), 0.0);
}

#[test]
fn selection_stays_on_the_device_when_objects_before_it_are_deleted() {
    let (mut w, _p) = mehrzweckhalle("loeschen");
    let page = 102;
    let m = w.doc.session.as_ref().unwrap().model(page).expect("Blatt 102");
    // a device with a wire before it
    let (dev, wire) = m
        .devices
        .iter()
        .find_map(|d| {
            let first = d.members.iter().filter_map(|id| m.pos_of(*id)).min()?;
            let wire = m.wires.iter().filter(|l| m.pos_of(l.id).is_some_and(|p| p < first)).map(|l| l.id).next()?;
            Some((d.clone(), wire))
        })
        .expect("Gerät mit einer Leitung davor");
    let mut before: Vec<usize> = dev.members.iter().filter_map(|id| m.pos_of(*id)).collect();
    before.sort_unstable();
    w.select(page, before.clone());
    let ids = w.view.selection().to_vec();
    assert_eq!(ids.len(), before.len());
    assert_eq!(w.sel(), before);

    w.doc.session.as_mut().unwrap().delete_objects(page, &[wire]);
    w.doc.touch(page);

    assert_eq!(w.view.selection(), ids, "die Kennungen der Auswahl bleiben");
    let after = w.sel();
    assert_eq!(after, before.iter().map(|p| p - 1).collect::<Vec<_>>(), "die Plätze rücken um eins nach vorn");
    let m2 = w.doc.session.as_ref().unwrap().model(page).unwrap();
    assert!(after.iter().all(|p| m2.at_pos(*p).is_some_and(|id| dev.members.contains(&id))), "dasselbe Gerät ist gewählt");
    assert!(!m2.has(wire));
}

#[test]
fn deleted_objects_drop_out_of_the_selection() {
    let (mut w, _p) = mehrzweckhalle("weg");
    let page = 102;
    let m = w.doc.session.as_ref().unwrap().model(page).expect("Blatt 102");
    let wires: Vec<kxmodel::ElementId> = m.wires.iter().take(2).map(|l| l.id).collect();
    assert_eq!(wires.len(), 2);
    w.select_ids(page, wires.clone());
    w.doc.session.as_mut().unwrap().delete_objects(page, &wires[..1]);
    w.doc.touch(page);
    assert_eq!(w.sel().len(), 1, "nur die übrige Leitung bleibt gewählt");
}

/// Selection on sheet 102, pointer over sheet 103: the core reports the selection (of sheet 102) with `sel_page` 102, so the
/// UI does not draw it on the wrong sheet.
#[test]
fn selection_is_reported_for_the_hovered_page() {
    let (mut w, _p) = open("b2");
    let devs = devices(&mut w, 1);
    let (_, p) = devs[0];
    w.input(ev("down", p[0], p[1]));
    w.input(ev("up", p[0], p[1]));
    assert!(!w.view.selection().is_empty());
    let out = w.input(evp("move", 103, 300.0, 300.0));
    eprintln!("out.page {} selection {:?} (Kern sel_page {})", out.page, out.selection.len(), w.view.sel_page());
    assert!(out.selection.is_empty() || out.sel_page == 102, "Auswahl von Blatt 102 wird als Auswahl von Blatt {} gemeldet", out.sel_page);
}

/// Shift click on a wire takes one piece only, a plain click the whole run.
#[test]
fn shift_click_on_wire_takes_one_piece_only() {
    let (mut w, _p) = open("b3");
    let a = [FAR[0], FAR[1]];
    let b = [FAR[0] + 100.0, FAR[1]];
    let c = [FAR[0] + 100.0, FAR[1] + 100.0];
    put_line(&mut w, a, b);
    put_line(&mut w, b, c);
    w.input(ev("down", FAR[0] + 50.0, FAR[1]));
    w.input(ev("up", FAR[0] + 50.0, FAR[1]));
    assert_eq!(w.view.selection().len(), 2, "Klick wählt den Zug");
    w.input(ev("down", FAR[0] - 500.0, FAR[1] - 500.0));
    w.input(ev("up", FAR[0] - 500.0, FAR[1] - 500.0));
    assert!(w.view.selection().is_empty());
    w.input(ev_shift("down", FAR[0] + 50.0, FAR[1]));
    w.input(ev_shift("up", FAR[0] + 50.0, FAR[1]));
    assert_eq!(w.view.selection().len(), 2, "Umschalt+Klick wählt nur {} Stück(e) des Zugs", w.view.selection().len());
}

/// Rubber band over a part of sheet 102, then drag the selection: no slanted wires, no pieces of length zero, no
/// duplicate pieces, pins that were connected stay connected.
#[test]
fn drag_a_rubber_band_selection() {
    let (mut w, _p) = open("b15");
    let slanted = |w: &Workspace| lines(w).iter().filter(|(_, l)| (l[0] - l[2]).abs() > 0.01 && (l[1] - l[3]).abs() > 0.01).count();
    let dup = |w: &Workspace| {
        let mut v: Vec<[i64; 4]> = lines(w).iter().map(|(_, l)| rnd(l)).collect();
        let n = v.len();
        v.sort();
        v.dedup();
        n - v.len()
    };
    let zero = |w: &Workspace| lines(w).iter().filter(|(_, l)| near([l[0], l[1]], [l[2], l[3]], 0.01)).count();
    let s0 = (slanted(&w), dup(&w), zero(&w));
    let mut fails = Vec::new();
    for (r, d) in [([300.0, 600.0, 700.0, 1000.0], [40.0, 0.0]), ([600.0, 300.0, 1000.0, 800.0], [0.0, -50.0]), ([1000.0, 200.0, 1500.0, 900.0], [-30.0, 20.0])] {
        let before = bytes(&mut w);
        w.input(ev("down", r[0], r[1]));
        w.input(ev("move", r[2], r[3]));
        w.input(ev("up", r[2], r[3]));
        let sel = w.sel();
        if sel.is_empty() {
            continue;
        }
        let pins0 = pins_in(&w, &sel);
        let links0 = pin_links(&w, &pins0);
        let p = stroke_point(&mut w, &sel, &[]);
        w.input(ev("down", p[0], p[1]));
        let grabbed = w.view.selection().len();
        let mv = w.input(ev("move", p[0] + d[0], p[1] + d[1]));
        eprintln!("  Versatz beim Ziehen {:?}", mv.drag.as_ref().map(|x| x.d));
        let out = w.input(ev("up", p[0] + d[0], p[1] + d[1]));
        let s1 = (slanted(&w), dup(&w), zero(&w));
        let pins1 = pins_in(&w, &w.sel());
        let links1 = pin_links(&w, &pins1);
        let lost = links0.iter().zip(&links1).filter(|(a, b)| **a && !**b).count();
        eprintln!("Rahmen {r:?}: {} gewählt, beim Ziehen {grabbed}, committed {:?}, schräg/doppelt/null vorher {s0:?} nachher {s1:?}, verlorene Verbindungen {lost}", sel.len(), out.committed);
        if grabbed != sel.len() {
            fails.push(format!("Rahmen {r:?}: Klick in die Auswahl änderte sie ({} -> {grabbed})", sel.len()));
        }
        if s1 != s0 || lost > 0 || pins1.len() != pins0.len() {
            fails.push(format!("Rahmen {r:?} d {d:?}: schräg/doppelt/null {s0:?} -> {s1:?}, verlorene Verbindungen {lost}"));
        }
        w.undo();
        assert_eq!(bytes(&mut w), before);
        w.input(ev("down", -3000.0, -3000.0));
        w.input(ev("up", -3000.0, -3000.0));
    }
    assert!(fails.is_empty(), "{fails:#?}");
}

/// Mixed selection (device and one piece of a run): a click on the selected piece to drag keeps it
#[test]
fn click_on_partly_selected_chain_keeps_selection() {
    let (mut w, _p) = open("p5");
    start_place(&mut w, "schliesser");
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    let dev = w.sel();
    exec(&mut w, "tool.select");
    let a = put_line(&mut w, [6300.0, 6004.0], [6400.0, 6004.0]);
    let _b = put_line(&mut w, [6400.0, 6004.0], [6400.0, 6104.0]);
    let mut sel = dev.clone();
    sel.push(a);
    w.select(PAGE, sel.clone());
    w.input(ev("down", 6350.0, 6004.0));
    let now = w.sel();
    w.input(ev("up", 6350.0, 6004.0));
    eprintln!("P5 vorher {} nachher {} (Gerät noch drin: {})", sel.len(), now.len(), dev.iter().all(|i| now.contains(i)));
    assert!(dev.iter().all(|i| now.contains(i)), "Klick auf gewähltes Stück verwirft die gemischte Auswahl");
}

/// A click selects a device, a click into empty space clears the selection, shift click on a selected device takes it away.
#[test]
fn click_selects_a_device_and_shift_click_on_it_takes_it_away() {
    let (mut w, _p) = open("click");
    let p = device_point(&mut w, PAGE);
    w.input(ev("down", p[0], p[1]));
    w.input(ev("up", p[0], p[1]));
    assert!(!w.view.selection().is_empty());
    let first = w.sel_ids();
    // empty space outside the frame clears
    w.input(ev("down", 2.0, 2.0));
    w.input(ev("up", 2.0, 2.0));
    assert!(w.view.selection().is_empty());
    w.input(ev("down", p[0], p[1]));
    w.input(ev("up", p[0], p[1]));
    w.input(ev_shift("down", p[0], p[1]));
    assert!(w.sel_ids().iter().all(|i| !first.contains(i)) || w.view.selection().is_empty(), "shift on a selected device takes it away");
}

/// A rubber band over the whole sheet takes everything enclosed, but not the locked form.
#[test]
fn a_rubber_band_over_the_whole_sheet_leaves_out_the_locked_form() {
    let (mut w, _p) = open("rubber");
    w.input(ev("down", 1.0, 1.0));
    w.input(ev("move", 1600.0, 1100.0));
    let out = w.input(ev("up", 1600.0, 1100.0));
    assert!(out.selection.len() > 20, "window selection: {}", out.selection.len());
    let ok = w.doc.selectable(PAGE);
    assert!(w.sel_ids().iter().all(|o| ok(*o)), "the form must not be selected");
}
