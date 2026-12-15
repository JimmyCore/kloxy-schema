//! Tests of the snap: order, magnet, on a wire, intersection, acquired track points, Alt, absolute dragging. On the sample
//! project; the controlled cases lie far beside the form on the enlarged sheet.

use super::snap::{SnapKind, MAX_ACQUIRED};
use super::tools::{Drag, InputEv, Tool};
use crate::workspace::Workspace;
use kxewf::draw::P;

/// Fan power section of the sample project.
const PAGE: i64 = 102;

/// Working copy of the sample with an enlarged sheet; hold the copy as `_p`.
fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("snap-{tag}"));
    let mut w = Workspace::open_ewf(p.path()); // needs the EWF session: the test sheet is enlarged through it
    super::big_test_page(&mut w, PAGE);
    (w, p)
}

/// Wire without junction dots (for controlled cases far outside the form).
fn put_line(w: &mut Workspace, a: P, b: P) {
    let st = kxewf::session::default_line_style();
    w.doc.session.as_mut().unwrap().add_line(PAGE, a, b, &st).expect("Leitung");
    w.doc.touch(PAGE);
}

fn ev(kind: &str, x: f64, y: f64, alt: bool) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt, ctrl: false }
}

/// A grid point along an axis, as the snap forms it.
fn on_grid(w: &Workspace, v: f64, axis: usize) -> f64 {
    let (g, z) = w.doc.grid_of(PAGE);
    z[axis] + ((v - z[axis]) / g).round() * g
}

/// Order: wire end before intersection before wire before grid.
#[test]
fn snap_order_end_cross_line_grid() {
    let (mut w, _p) = open("order-end-cross-lin");
    w.set_grid_snap(true);
    w.set_track(false);
    // horizontal and vertical wire crossing in (4100, 4000)
    put_line(&mut w, [4000.0, 4000.0], [4200.0, 4000.0]);
    put_line(&mut w, [4100.0, 3900.0], [4100.0, 4100.0]);
    // intersection
    let (p, pin) = w.snap_point(PAGE, [4100.5, 4000.5], 3.0);
    assert_eq!((p, pin), ([4100.0, 4000.0], false));
    assert_eq!(w.tool.snap_kind.get(), SnapKind::Cross);
    // a wire end beats everything else
    let (p, _) = w.snap_point(PAGE, [4200.5, 4000.5], 3.0);
    assert_eq!(p, [4200.0, 4000.0]);
    assert_eq!(w.tool.snap_kind.get(), SnapKind::End);
    // on the wire (half radius = 3 pt): along the wire onto the grid, across it onto the wire
    let want_x = on_grid(&w, 4053.0, 0);
    let (p, pin) = w.snap_point(PAGE, [4053.0, 4002.0], 3.0);
    assert_eq!((p, pin), ([want_x, 4000.0], false));
    assert_eq!(w.tool.snap_kind.get(), SnapKind::OnLine);
    // vertical likewise
    let want_y = on_grid(&w, 3953.0, 1);
    let (p, _) = w.snap_point(PAGE, [4101.5, 3953.0], 3.0);
    assert_eq!(p, [4100.0, want_y]);
    assert_eq!(w.tool.snap_kind.get(), SnapKind::OnLine);
    // too far from every wire (more than half the radius): grid
    let (p, _) = w.snap_point(PAGE, [4053.0, 4009.0], 3.0);
    assert_eq!(p, [on_grid(&w, 4053.0, 0), on_grid(&w, 4009.0, 1)]);
    assert_eq!(w.tool.snap_kind.get(), SnapKind::Grid);
    // snap on the wire without grid: free along the wire
    w.set_grid_snap(false);
    let (p, _) = w.snap_point(PAGE, [4053.3, 4002.0], 3.0);
    assert_eq!(p, [4053.3, 4000.0]);
    assert_eq!(w.tool.snap_kind.get(), SnapKind::OnLine);
}

/// The snap radius of the setting is in pixels: `tol` is five pixels, the radius ten.
#[test]
fn reach_follows_the_pixel_radius() {
    let (w, _p) = open("reach-follows-the-pixel-");
    assert!((w.doc.snap_reach(3.0) - 6.0).abs() < 1e-9, "Vorgabe 10 px = 2 × tol");
    assert!((w.doc.snap_reach(0.5) - 1.0).abs() < 1e-9);
}

/// Magnet: a grabbed point holds up to 1.5 times the radius; a near other one replaces it only with margin.
#[test]
fn magnet_holds_and_switches_with_margin() {
    let (mut w, _p) = open("magnet-holds-and-switche");
    w.set_grid_snap(true);
    put_line(&mut w, [5000.0, 5000.0], [5000.0, 5100.0]);
    // two end points 8 pt apart (radius 6)
    put_line(&mut w, [5008.0, 5000.0], [5008.0, 5100.0]);
    let at = |w: &Workspace, x: f64| w.snap_point(PAGE, [x, 5000.3], 3.0).0;
    assert_eq!(at(&w, 5001.0), [5000.0, 5000.0]);
    // B is only 1 pt closer: the held point stays (no flicker)
    assert_eq!(at(&w, 5004.5), [5000.0, 5000.0]);
    // B is clearly closer: switch
    assert_eq!(at(&w, 5006.5), [5008.0, 5000.0]);
    // and now B holds
    assert_eq!(at(&w, 5003.6), [5008.0, 5000.0]);
}

/// Hold zone: beyond the snap radius up to 1.5 times the radius, then free. A new sheet state and zoom drop the hold.
#[test]
fn magnet_extends_to_one_and_a_half_radii_and_resets() {
    let (mut w, _p) = open("magnet-extends-to-one-an");
    w.set_grid_snap(false);
    put_line(&mut w, [6000.0, 6000.0], [6000.0, 6100.0]);
    let q = |w: &Workspace, dx: f64, tol: f64| w.snap_point(PAGE, [6000.0 + dx, 6000.0], tol).0;
    assert_eq!(q(&w, 3.0, 3.0), [6000.0, 6000.0]);
    // 8 pt: outside the radius (6), inside the hold (9)
    assert_eq!(q(&w, 8.0, 3.0), [6000.0, 6000.0]);
    assert_eq!(w.tool.snap_kind.get(), SnapKind::End);
    // 9.5 pt: hold released
    assert_eq!(q(&w, 9.5, 3.0), [6009.5, 6000.0]);
    // without a hold the radius alone does not reach 8 pt
    assert_eq!(q(&w, 8.0, 3.0), [6008.0, 6000.0]);
    // other zoom (tol): the hold no longer applies
    assert_eq!(q(&w, 3.0, 3.0), [6000.0, 6000.0]);
    assert_eq!(q(&w, 4.5, 2.0), [6004.5, 6000.0], "Radius 4 bei tol 2: der Halt aus tol 3 gilt nicht");
    // a new sheet state drops the hold
    assert_eq!(q(&w, 2.0, 3.0), [6000.0, 6000.0]);
    put_line(&mut w, [7000.0, 7000.0], [7100.0, 7000.0]);
    assert_eq!(q(&w, 8.0, 3.0), [6008.0, 6000.0]);
    // a tool change and cancel drop the hold too
    assert_eq!(q(&w, 2.0, 3.0), [6000.0, 6000.0]);
    w.set_tool(Tool::Point);
    assert_eq!(q(&w, 8.0, 3.0), [6008.0, 6000.0]);
    assert_eq!(q(&w, 2.0, 3.0), [6000.0, 6000.0]);
    w.tool.cancel();
    assert_eq!(q(&w, 8.0, 3.0), [6008.0, 6000.0]);
}

/// Alt held: no grid, no points, no track; the input reports "free".
#[test]
fn alt_gives_the_free_pointer() {
    let (mut w, _p) = open("alt-gives-the-free-point");
    put_line(&mut w, [4000.0, 4000.0], [4200.0, 4000.0]);
    assert!(crate::exec(&mut w, "tool.point").ok);
    let raw = [4200.4, 4000.3];
    let out = w.input(ev("move", raw[0], raw[1], false));
    assert_eq!(out.snap, Some([4200.0, 4000.0]));
    let out = w.input(ev("move", raw[0], raw[1], true));
    assert_eq!(out.snap, Some(raw));
    assert_eq!(out.snap_kind, Some(SnapKind::Free));
    // without Alt the snap works again (the state does not stick)
    let out = w.input(ev("move", raw[0], raw[1], false));
    assert_eq!(out.snap, Some([4200.0, 4000.0]));
    // a click with Alt sets the point freely
    let n = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects.len();
    let out = w.input(ev("down", raw[0], raw[1], true));
    assert!(out.committed.is_some());
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    assert_eq!(doc.objects.len(), n + 1);
    let pt = doc.objects.last().unwrap().raw_nums("pt").unwrap();
    assert_eq!([pt[0], pt[1]], raw);
}

/// Tracks run only from the start point and from acquired points (pointer at rest = `dwell`), not from all points of the sheet.
#[test]
fn tracks_come_only_from_acquired_points() {
    let (mut w, _p) = open("tracks-come-only-from-ac");
    w.set_grid_snap(false);
    w.set_track(true);
    put_line(&mut w, [7000.0, 7000.0], [7100.0, 7000.0]);
    assert!(crate::exec(&mut w, "tool.line").ok);
    // the pointer passes a far point at the same height: no track (there used to be one from every point)
    let out = w.input(ev("move", 7400.0, 7002.0, false));
    assert!(out.tracks.is_empty(), "keine Spur ohne erworbenen Punkt: {:?}", out.tracks);
    assert_eq!(out.snap, Some([7400.0, 7002.0]));
    assert!(out.acquired.is_empty());
    // the pointer rests on the wire end: acquired
    let out = w.input(ev("dwell", 7100.5, 7000.5, false));
    assert_eq!(out.acquired, vec![[7100.0, 7000.0]]);
    // now the vertical track of the acquired point pulls the pointer, the horizontal one too
    let out = w.input(ev("move", 7101.5, 7400.0, false));
    assert_eq!(out.snap, Some([7100.0, 7400.0]));
    assert_eq!(out.snap_kind, Some(SnapKind::Track));
    assert_eq!(out.tracks, vec![[7100.0, 7000.0, 7100.0, 7400.0]]);
    let out = w.input(ev("move", 7400.0, 7001.5, false));
    assert_eq!(out.snap, Some([7400.0, 7000.0]));
    // Alt: no track
    let out = w.input(ev("move", 7400.0, 7001.5, true));
    assert!(out.tracks.is_empty());
    assert_eq!(out.snap, Some([7400.0, 7001.5]));
    // cancel drops the acquired points
    let out = w.input(ev("cancel", 0.0, 0.0, false));
    assert!(out.acquired.is_empty());
    let out = w.input(ev("move", 7101.5, 7400.0, false));
    assert!(out.tracks.is_empty());
}

/// Resting on nothing acquires nothing, neither does the select tool; the number is limited, the oldest drops out.
#[test]
fn acquiring_is_limited_and_needs_a_point() {
    let (mut w, _p) = open("acquiring-is-limited-and");
    w.set_grid_snap(false);
    w.set_track(true);
    for k in 0..10 {
        put_line(&mut w, [8000.0 + 100.0 * k as f64, 8000.0], [8000.0 + 100.0 * k as f64, 8050.0]);
    }
    assert!(crate::exec(&mut w, "tool.select").ok);
    let out = w.input(ev("dwell", 8000.0, 8000.0, false));
    assert!(out.acquired.is_empty(), "im Auswahl-Werkzeug wird nichts erworben");
    assert!(crate::exec(&mut w, "tool.line").ok);
    let out = w.input(ev("dwell", 8350.0, 8025.0, false));
    assert!(out.acquired.is_empty(), "ins Leere ruhen erwirbt nichts");
    for k in 0..10 {
        w.input(ev("dwell", 8000.0 + 100.0 * k as f64, 8000.0, false));
    }
    let out = w.input(ev("move", 8000.0, 8000.0, false));
    assert_eq!(out.acquired.len(), MAX_ACQUIRED);
    assert!(!out.acquired.contains(&[8000.0, 8000.0]), "der älteste ist herausgefallen");
    assert!(out.acquired.contains(&[8900.0, 8000.0]));
    // the same point twice: only once
    w.input(ev("dwell", 8900.0, 8000.0, false));
    let out = w.input(ev("move", 8000.0, 8000.0, false));
    assert_eq!(out.acquired.len(), MAX_ACQUIRED);
}

/// The parts of contactor -102Q2.
fn first_device(w: &Workspace) -> Vec<kxmodel::ElementId> {
    let m = w.doc.model(PAGE).expect("model");
    let q2 = m.devices.iter().find(|d| d.tag().trim_start_matches('-') == "102Q2").expect("contactor -102Q2");
    q2.members.clone()
}

/// Pins of the device made of `ids`, in the order of the device.
fn pins_of(w: &Workspace, ids: &[kxmodel::ElementId]) -> Vec<P> {
    let m = w.doc.model(PAGE).expect("model");
    let d = m.devices.iter().find(|d| d.members == ids).expect("device");
    d.pins.iter().map(|p| p.at).collect()
}

fn line_ends(w: &Workspace) -> Vec<P> {
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    doc.objects.iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line")).flat_map(|v| [[v[0], v[1]], [v[2], v[3]]]).collect()
}

fn slanted_lines(w: &Workspace) -> usize {
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    doc.objects.iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line")).filter(|v| (v[0] - v[2]).abs() > 0.01 && (v[1] - v[3]).abs() > 0.01).count()
}

/// Dragging snaps absolutely: a device lying off the grid gets its first pin onto the grid, the wires at the device
/// stay connected and horizontal/vertical; a tremble while clicking moves nothing; Alt drags freely.
#[test]
fn dragging_snaps_the_anchor_absolutely_and_keeps_wires_attached() {
    let (mut w, _p) = open("dragging-snaps-the-ancho");
    w.set_grid_snap(true);
    let ids = first_device(&w);
    // move the device by (3, 4) off the grid (wires follow as when moving)
    {
        let s = w.doc.session.as_mut().unwrap();
        s.move_with_wires(PAGE, &ids, [3.0, 4.0], &super::tools::follow_route, true);
    }
    w.doc.touch(PAGE);
    let ids = first_device(&w);
    let pins = pins_of(&w, &ids);
    let anchor = pins[0];
    assert!((anchor[0] - on_grid(&w, anchor[0], 0)).abs() > 0.5 || (anchor[1] - on_grid(&w, anchor[1], 1)).abs() > 0.5, "Bezugspunkt liegt schief");
    assert_eq!(w.doc.drag_anchor(PAGE, &ids), Some(anchor));
    let slanted0 = slanted_lines(&w);
    let ends0 = line_ends(&w);
    let connected: Vec<P> = pins.iter().copied().filter(|p| ends0.iter().any(|e| (e[0] - p[0]).abs() < 0.01 && (e[1] - p[1]).abs() < 0.01)).collect();
    w.select_ids(PAGE, ids.clone());
    let start = [anchor[0] + 2.0, anchor[1] + 2.0];
    let begin = |w: &mut Workspace| {
        w.tool.drag = Some(Drag { page: PAGE, start, moved: ids.clone(), d: [0.0, 0.0], anchor: w.doc.drag_anchor(PAGE, &ids), active: false, exact: false, pins: vec![], frame: None });
    };
    // tremble (1 pt at tol 3): no movement, nothing to save
    begin(&mut w);
    let out = w.input(ev("move", start[0] + 1.0, start[1] - 1.0, false));
    assert_eq!(out.drag.as_ref().map(|d| d.d), Some([0.0, 0.0]));
    let out = w.input(ev("up", start[0] + 1.0, start[1] - 1.0, false));
    assert!(out.committed.is_none(), "Zittern ändert nichts");
    // Alt: free offset
    begin(&mut w);
    let out = w.input(ev("move", start[0] + 17.3, start[1] + 9.9, true));
    let d = out.drag.as_ref().expect("Vorschau").d;
    assert!((d[0] - 17.3).abs() < 1e-9 && (d[1] - 9.9).abs() < 1e-9, "Alt: freier Versatz, nicht gerastert: {d:?}");
    w.tool.drag = None;
    // real dragging: the anchor lands on the grid; away from the wires of the neighbouring poles (the rules refuse a move onto them)
    let (dx, dy) = (-33.0, 21.0);
    begin(&mut w);
    let out = w.input(ev("move", start[0] + dx, start[1] + dy, false));
    let d = out.drag.as_ref().expect("Vorschau").d;
    let target = [anchor[0] + d[0], anchor[1] + d[1]];
    assert!((target[0] - on_grid(&w, target[0], 0)).abs() < 1e-6 && (target[1] - on_grid(&w, target[1], 1)).abs() < 1e-6, "Ziel {target:?} liegt nicht im Raster");
    // the target is near the pointer (up to half a grid step aside)
    let (g, _) = w.doc.grid_of(PAGE);
    assert!((target[0] - (anchor[0] + dx)).abs() <= g / 2.0 + 1e-6 && (target[1] - (anchor[1] + dy)).abs() <= g / 2.0 + 1e-6);
    let out = w.input(ev("up", start[0] + dx, start[1] + dy, false));
    assert!(out.committed.is_some(), "{}", out.message);
    let moved = pins_of(&w, &first_device(&w));
    assert!((moved[0][0] - target[0]).abs() < 1e-6 && (moved[0][1] - target[1]).abs() < 1e-6, "Gerät steht am Ziel: {}", out.message);
    // wires stay at the device and no slanted pieces appear
    let ends1 = line_ends(&w);
    for (k, p) in pins.iter().enumerate() {
        if connected.contains(p) {
            let np = moved[k];
            assert!(ends1.iter().any(|e| (e[0] - np[0]).abs() < 0.01 && (e[1] - np[1]).abs() < 0.01), "Anschluss {k} hat seine Leitung verloren");
        }
    }
    assert!(slanted_lines(&w) <= slanted0, "schräge Leitungen: vorher {slanted0}, nachher {}", slanted_lines(&w));
    // undo restores exactly the state before
    assert!(w.undo());
    assert_eq!(pins_of(&w, &first_device(&w)), pins);
}

fn last_line(w: &Workspace) -> [f64; 4] {
    let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
    let v = doc.objects.iter().rev().find(|o| o.raw_kind() == "Line").and_then(|o| o.raw_nums("line")).expect("Leitung");
    [v[0], v[1], v[2], v[3]]
}

/// Move tool: base and target point are snapped, the offset is exactly their distance (no second rounding onto the grid).
#[test]
fn move_tool_uses_the_snapped_points_exactly() {
    let (mut w, _p) = open("move-tool-uses-the-snapp");
    w.set_grid_snap(true);
    // wire with ends off the grid; the target (wire end) is off the grid too
    put_line(&mut w, [9003.0, 9004.0], [9103.0, 9004.0]);
    let moving = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap().objects.len() - 1;
    put_line(&mut w, [9500.0, 9300.0], [9600.0, 9300.0]);
    put_line(&mut w, [9507.0, 9309.0], [9607.0, 9309.0]);
    w.select(PAGE, vec![moving]);
    assert!(w.start_move().is_ok());
    // base point: the end (9003, 9004); target: the end (9507, 9309): distance (504, 305), not on the grid
    w.input(ev("down", 9003.4, 9004.3, false));
    let out = w.input(ev("move", 9507.3, 9309.2, false));
    assert_eq!(out.drag.as_ref().map(|d| d.d), Some([504.0, 305.0]), "Vorschau: Abstand der gefangenen Punkte");
    let out = w.input(ev("down", 9507.3, 9309.2, false));
    assert!(out.committed.is_some());
    let l = w
        .doc
        .session
        .as_ref()
        .unwrap()
        .doc(PAGE)
        .unwrap()
        .objects
        .iter()
        .filter(|o| o.raw_kind() == "Line")
        .filter_map(|o| o.raw_nums("line"))
        .any(|v| (v[0] - 9507.0).abs() < 1e-6 && (v[1] - 9309.0).abs() < 1e-6 && (v[2] - 9607.0).abs() < 1e-6);
    assert!(l, "die Leitung liegt mit ihrem Ende genau auf dem Zielpunkt");
    let _ = last_line(&w);
}

/// The start point of the running wire is no snap target and is not held: the first grid step beside it can be drawn.
#[test]
fn the_start_of_a_line_does_not_hold_the_pointer() {
    let (mut w, _p) = open("the-start-of-a-line-does");
    w.set_grid_snap(true);
    w.set_track(false);
    put_line(&mut w, [5000.0, 5000.0], [5000.0, 5100.0]);
    assert!(crate::exec(&mut w, "tool.line").ok);
    // start at the wire end
    w.input(ev("move", 5000.2, 5000.1, false));
    let out = w.input(ev("down", 5000.2, 5000.1, false));
    assert_eq!(out.snap, Some([5000.0, 5000.0]));
    // 8 pt aside (radius 6, hold 9): the end used to hold the pointer, now it snaps to the grid
    let (g, _) = w.doc.grid_of(PAGE);
    let out = w.input(ev("move", 5008.0, 5000.2, false));
    assert_eq!(out.snap, Some([on_grid(&w, 5008.0, 0), on_grid(&w, 5000.2, 1)]), "Raster {g}");
    assert_eq!(out.snap_kind, Some(SnapKind::Grid));
    // other wire ends still snap, and hold
    put_line(&mut w, [5020.0, 5000.0], [5020.0, 5100.0]);
    let out = w.input(ev("move", 5019.0, 5000.2, false));
    assert_eq!(out.snap, Some([5020.0, 5000.0]));
    assert_eq!(out.snap_kind, Some(SnapKind::End));
}

/// The acquired point is the one the mark shows (the held one), not another that happens to be closer.
#[test]
fn acquiring_takes_the_point_the_mark_shows() {
    let (mut w, _p) = open("acquiring-takes-the-poin");
    w.set_grid_snap(true);
    w.set_track(true);
    put_line(&mut w, [5000.0, 5000.0], [5000.0, 5100.0]);
    put_line(&mut w, [5008.0, 5000.0], [5008.0, 5100.0]);
    assert!(crate::exec(&mut w, "tool.line").ok);
    let out = w.input(ev("move", 5001.0, 5000.3, false));
    assert_eq!(out.snap, Some([5000.0, 5000.0]));
    // 4.5 pt: B is closer, but the magnet holds A
    let out = w.input(ev("move", 5004.5, 5000.3, false));
    assert_eq!(out.snap, Some([5000.0, 5000.0]));
    let out = w.input(ev("dwell", 5004.5, 5000.3, false));
    assert_eq!(out.acquired, vec![[5000.0, 5000.0]]);
    // resting on the grid acquires nothing
    let out = w.input(ev("dwell", 5400.0, 5400.0, false));
    assert_eq!(out.acquired.len(), 1);
}

/// Undo: acquired points that no longer exist drop out.
#[test]
fn acquired_points_vanish_with_their_objects() {
    let (mut w, _p) = open("acquired-points-vanish-w");
    w.set_grid_snap(false);
    w.set_track(true);
    assert!(crate::exec(&mut w, "tool.line").ok);
    w.doc.checkpoint();
    put_line(&mut w, [8000.0, 8000.0], [8100.0, 8000.0]);
    let out = w.input(ev("dwell", 8100.2, 8000.1, false));
    assert_eq!(out.acquired, vec![[8100.0, 8000.0]]);
    assert!(w.undo());
    let out = w.input(ev("move", 8300.0, 8000.0, false));
    assert!(out.acquired.is_empty(), "Phantom: {:?}", out.acquired);
    assert!(out.tracks.is_empty());
    assert!(w.redo());
    let out = w.input(ev("move", 8300.0, 8000.0, false));
    assert!(out.acquired.is_empty(), "einmal verworfen bleibt verworfen");
}

/// Absurd (finite) pointer values while dragging: no panic, nothing infinite in the document.
#[test]
fn dragging_with_absurd_pointer_values_keeps_the_document_finite() {
    for snap in [true, false] {
        let (mut w, _p) = open("dragging-with-absurd-poi");
        w.set_grid_snap(snap);
        let ids = first_device(&w);
        w.select_ids(PAGE, ids.clone());
        let start = w.doc.drag_anchor(PAGE, &ids).unwrap();
        w.tool.drag = Some(Drag { page: PAGE, start, moved: ids.clone(), d: [0.0, 0.0], anchor: w.doc.drag_anchor(PAGE, &ids), active: false, exact: false, pins: vec![], frame: None });
        w.input(ev("move", 1.7e308, -1.7e308, false));
        let out = w.input(ev("up", 1.7e308, -1.7e308, false));
        let doc = w.doc.session.as_ref().unwrap().doc(PAGE).unwrap();
        let bad = doc.objects.iter().any(|o| ["line", "pt", "rect"].iter().any(|k| o.raw_nums(k).is_some_and(|v| v.iter().any(|x| !x.is_finite()))));
        assert!(!bad, "nicht endliche Koordinaten im Dokument (Fang {snap}, committed {:?})", out.committed);
    }
}

/// Zoomed far out (large snap tolerance in sheet units) the grid row beside a wire stays reachable.
#[test]
fn the_grid_row_next_to_a_line_stays_reachable_when_zoomed_out() {
    let (mut w, _p) = open("the-grid-row-next-to-a-l");
    w.set_grid_snap(true);
    w.set_track(false);
    put_line(&mut w, [4000.0, 4000.0], [4200.0, 4000.0]);
    let (g, _) = w.doc.grid_of(PAGE);
    // tol = 2 x grid step: half the radius (10 px) would be a whole grid step
    let tol = 2.0 * g;
    let near_next_row = [4053.0, 4000.0 + 0.7 * g];
    let (p, _) = w.snap_point(PAGE, near_next_row, tol);
    assert_eq!(p[1], on_grid(&w, 4000.0 + 0.7 * g, 1), "die nächste Rasterzeile, nicht die Leitung");
    assert_eq!(w.tool.snap_kind.get(), SnapKind::Grid);
    // close to the wire (under 0.45 grid step) it snaps onto the wire
    let (p, _) = w.snap_point(PAGE, [4053.0, 4000.0 + 0.3 * g], tol);
    assert_eq!(p[1], 4000.0);
    assert_eq!(w.tool.snap_kind.get(), SnapKind::OnLine);
}

/// The magnet holds no point that no longer exists after undo.
#[test]
fn the_magnet_forgets_points_removed_by_undo() {
    let (mut w, _p) = open("the-magnet-forgets-point");
    w.set_grid_snap(false);
    w.doc.checkpoint();
    put_line(&mut w, [6000.0, 6000.0], [6000.0, 6100.0]);
    assert_eq!(w.snap_point(PAGE, [6001.0, 6000.0], 3.0).0, [6000.0, 6000.0]);
    // 8 pt: inside the hold zone (9), outside the radius (6)
    assert_eq!(w.snap_point(PAGE, [6008.0, 6000.0], 3.0).0, [6000.0, 6000.0]);
    assert!(w.undo());
    assert_eq!(w.snap_point(PAGE, [6008.0, 6000.0], 3.0).0, [6008.0, 6000.0], "der gehaltene Punkt ist weg");
    assert!(w.redo());
    assert_eq!(w.snap_point(PAGE, [6008.0, 6000.0], 3.0).0, [6008.0, 6000.0], "nach Wiederholen fängt erst der Radius wieder");
}
