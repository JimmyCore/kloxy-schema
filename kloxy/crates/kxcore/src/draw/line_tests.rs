//! Tests of the wire tool: the marks of the preview are exactly what the click does (junction dots, end at a pin,
//! crossings), backspace, double click, continuing a wire in its style and the hover. On the sample project; the wires
//! are drawn far beside the form on the enlarged sheet.

use super::linetool::LineMark;
use super::tools::{InputEv, InputOut, Tool};
use crate::commands::exec;
use crate::workspace::Workspace;
use kxmodel::P;

/// Fan power section of the sample project.
const PAGE: i64 = 102;

/// Working copy of the sample with an enlarged sheet; hold the copy as `_p`.
fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("line-{tag}"));
    let w = super::testkit::open_enlarged(p.path(), &[PAGE]);
    (w, p)
}

fn ev(kind: &str, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

/// Wire tool without grid: the points lie exactly where the test puts them.
fn line_tool(tag: &str) -> (Workspace, kxtest::Projekt) {
    let (mut w, p) = open(tag);
    w.set_grid_snap(false);
    w.set_track(false);
    assert!(exec(&mut w, "tool.line").ok);
    assert_eq!(w.tool(), Tool::Line);
    (w, p)
}

fn style(size: &str) -> kxmodel::edit::Stroke {
    kxmodel::edit::Stroke { width: size.parse().expect("a width"), ..Default::default() }
}

fn put_line(w: &mut Workspace, a: P, b: P) -> usize {
    super::testkit::put_line(w, PAGE, a, b)
}

fn put_styled(w: &mut Workspace, a: P, b: P, st: &kxmodel::edit::Stroke) -> usize {
    super::testkit::put_styled(w, PAGE, a, b, Some(st))
}

fn count(w: &Workspace) -> usize {
    super::testkit::count(w, PAGE)
}

/// Junction dots from place `from` on.
fn dots_since(w: &Workspace, from: usize) -> Vec<P> {
    super::testkit::dots_since(w, PAGE, from)
}

fn marks_of(out: &InputOut, kind: &str) -> Vec<P> {
    let mut v: Vec<P> = out.line_marks.iter().filter(|m| m.kind == kind).map(|m| m.p).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

fn down(w: &mut Workspace, x: f64, y: f64) -> InputOut {
    w.input(ev("down", x, y))
}

/// A branch ending in the middle of a wire: the preview shows the junction dot and the click sets exactly that one.
#[test]
fn preview_dot_equals_the_click_on_a_branch() {
    let (mut w, _p) = line_tool("branch");
    put_line(&mut w, [6100.0, 6000.0], [6100.0, 6100.0]);
    down(&mut w, 6000.0, 6050.0);
    let out = w.input(ev("move", 6100.0, 6050.0));
    assert_eq!(out.snap, Some([6100.0, 6050.0]));
    assert_eq!(marks_of(&out, "dot"), vec![[6100.0, 6050.0]], "{:?}", out.line_marks);
    assert_eq!(marks_of(&out, "start"), vec![[6000.0, 6050.0]], "der Anfang der Leitung ist ein Ring");
    assert!(marks_of(&out, "cross").is_empty() && marks_of(&out, "end").is_empty());
    let n = count(&w);
    let out = down(&mut w, 6100.0, 6050.0);
    assert!(out.committed.is_some(), "{}", out.message);
    assert_eq!(dots_since(&w, n), vec![[6100.0, 6050.0]], "der Klick setzt genau den Punkt der Vorschau");
}

/// A path with an elbow whose corner and end lie on a wire: both dots are in the preview and afterwards in the file.
#[test]
fn preview_of_an_elbow_matches_the_click() {
    let (mut w, _p) = line_tool("elbow");
    put_line(&mut w, [6100.0, 6000.0], [6100.0, 6200.0]);
    down(&mut w, 6000.0, 6050.0);
    let out = w.input(ev("move", 6100.0, 6150.0));
    let dots = marks_of(&out, "dot");
    assert!(!dots.is_empty(), "{:?}", out.line_marks);
    let n = count(&w);
    let out = down(&mut w, 6100.0, 6150.0);
    assert!(out.committed.is_some());
    assert_eq!(dots_since(&w, n), dots, "Vorschau == Ergebnis");
}

/// The wire ends at a device pin: the preview shows the "ends here" ring and the click ends the wire.
#[test]
fn end_at_a_pin_shows_a_ring_and_the_click_ends_the_wire() {
    let (mut w, _p) = line_tool("pin-end");
    let ix = w.snap_index(PAGE).unwrap();
    // a pin of a device with free room to its left
    let pins: Vec<P> = w.doc.model(PAGE).unwrap().devices.iter().flat_map(|d| d.pins.iter().map(|p| p.at)).collect();
    assert!(!pins.is_empty(), "sheet {PAGE} has devices with pins");
    let pin = pins
        .into_iter()
        .find(|p| {
            let s = [p[0] - 60.0, p[1]];
            !ix.any_within(s, 25.0) && ix.on_line(s, 25.0, None, &[]).is_none() && ix.on_line([p[0] - 30.0, p[1]], 12.0, None, &[]).is_none()
        })
        .expect("pin with free room");
    drop(ix);
    let start = [pin[0] - 60.0, pin[1]];
    down(&mut w, start[0], start[1]);
    let out = w.input(ev("move", pin[0] + 0.4, pin[1] - 0.3));
    assert_eq!(out.snap, Some(pin));
    assert_eq!(out.snap_kind, Some(crate::draw::snap::SnapKind::Pin));
    assert_eq!(marks_of(&out, "end"), vec![pin], "{:?}", out.line_marks);
    let out = down(&mut w, pin[0] + 0.4, pin[1] - 0.3);
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(w.tool.line_from.is_none(), "Ende am Anschluss beendet die Leitung");
    assert!(out.line_marks.is_empty(), "keine Leitung mehr, kein Ring");
}

/// A new wire crossing another one without a connection shows the crossing mark; after the click they stay unconnected.
#[test]
fn a_crossing_is_marked_and_stays_unconnected() {
    let (mut w, _p) = line_tool("crossing");
    let a = put_line(&mut w, [6000.0, 6050.0], [6100.0, 6050.0]);
    down(&mut w, 6050.0, 6000.0);
    let out = w.input(ev("move", 6050.0, 6100.0));
    assert_eq!(marks_of(&out, "cross"), vec![[6050.0, 6050.0]], "{:?}", out.line_marks);
    assert!(marks_of(&out, "dot").is_empty(), "eine Kreuzung bekommt keinen Verbindungspunkt");
    let n = count(&w);
    assert!(down(&mut w, 6050.0, 6100.0).committed.is_some());
    assert!(dots_since(&w, n).is_empty());
    let m = w.doc.model(PAGE).unwrap();
    let id = |i: usize| m.at_pos(i).unwrap();
    assert_ne!(m.net_of(id(a)), m.net_of(id(n)), "die Leitungen sind nicht verbunden");
}

/// Backspace takes back one piece, several, up to the start point; each time the wire continues from the previous point.
#[test]
fn backspace_takes_back_the_last_piece() {
    let (mut w, _p) = line_tool("back");
    let n0 = count(&w);
    let a = [6000.0, 6400.0];
    let pts = [a, [6050.0, 6400.0], [6100.0, 6400.0], [6100.0, 6450.0]];
    for p in pts {
        assert!(down(&mut w, p[0], p[1]).message.len() < 200);
    }
    assert_eq!(count(&w), n0 + 3);
    assert_eq!(w.tool.line_trail.len(), 3);
    // step back once: piece C-D goes, the wire continues from C
    let out = w.input(ev("digit", 11.0, 0.0));
    assert!(out.committed.is_some(), "{}", out.message);
    assert_eq!(count(&w), n0 + 2);
    assert_eq!(w.tool.line_from, Some((PAGE, pts[2])));
    assert_eq!(out.snap, Some(pts[2]));
    assert_eq!(marks_of(&out, "start"), vec![a], "der Ring steht weiter am Anfang");
    // keep drawing after stepping back: another piece from C
    assert!(down(&mut w, 6100.0, 6350.0).committed.is_some());
    assert_eq!(count(&w), n0 + 3);
    // back until nothing is left
    for _ in 0..3 {
        assert!(w.input(ev("digit", 11.0, 0.0)).committed.is_some());
    }
    assert_eq!(count(&w), n0);
    assert_eq!(w.tool.line_from, Some((PAGE, a)), "alle Stücke weg, der Startpunkt steht noch");
    // once more: the start point goes
    let out = w.input(ev("digit", 11.0, 0.0));
    assert!(out.committed.is_none());
    assert!(w.tool.line_from.is_none());
    assert_eq!(count(&w), n0);
}

/// Backspace has two meanings: with a typed length it deletes a digit, without it takes the piece back.
#[test]
fn backspace_with_a_typed_length_only_deletes_the_digit() {
    let (mut w, _p) = line_tool("digit");
    let n0 = count(&w);
    down(&mut w, 6000.0, 6500.0);
    down(&mut w, 6050.0, 6500.0);
    assert_eq!(count(&w), n0 + 1);
    w.input(ev("digit", 5.0, 0.0));
    assert_eq!(w.tool.line_len, "5");
    // the digit goes, the piece stays
    let out = w.input(ev("digit", 11.0, 0.0));
    assert!(out.committed.is_none());
    assert_eq!(w.tool.line_len, "");
    assert_eq!(count(&w), n0 + 1);
    // now without a digit: the piece goes
    assert!(w.input(ev("digit", 11.0, 0.0)).committed.is_some());
    assert_eq!(count(&w), n0);
}

/// Stepping back is one undo step: redo brings the piece back, and undo applies to what came before.
#[test]
fn back_is_one_undo_step_and_redo_brings_the_piece_back() {
    let (mut w, _p) = line_tool("redo");
    let n0 = count(&w);
    down(&mut w, 6000.0, 6600.0);
    down(&mut w, 6050.0, 6600.0);
    down(&mut w, 6100.0, 6600.0);
    assert_eq!(count(&w), n0 + 2);
    w.input(ev("digit", 11.0, 0.0));
    assert_eq!(count(&w), n0 + 1);
    assert!(w.redo(), "das zurückgenommene Stück kommt mit Wiederholen zurück");
    assert_eq!(count(&w), n0 + 2);
    assert!(w.undo());
    assert!(w.undo());
    assert_eq!(count(&w), n0);
}

/// If something else changed in between (undo from outside), stepping back does not take back a wrong piece.
#[test]
fn back_does_not_take_back_a_foreign_step() {
    let (mut w, _p) = line_tool("foreign");
    let n0 = count(&w);
    down(&mut w, 6000.0, 6700.0);
    down(&mut w, 6050.0, 6700.0);
    assert!(w.undo(), "Rückgängig von aussen (Strg+Z)");
    assert_eq!(count(&w), n0);
    let out = w.input(ev("digit", 11.0, 0.0));
    assert!(out.committed.is_none(), "kein weiteres Rückgängig");
    assert_eq!(count(&w), n0);
    assert!(w.tool.line_from.is_none());
}

/// A double click ends the wire without setting an extra point.
#[test]
fn double_click_ends_the_wire_without_an_extra_point() {
    let (mut w, _p) = line_tool("double");
    let n0 = count(&w);
    down(&mut w, 6000.0, 6800.0);
    down(&mut w, 6050.0, 6800.0);
    // second click of the double click: same place, nothing happens
    let out = down(&mut w, 6050.0, 6800.0);
    assert!(out.committed.is_none());
    assert_eq!(count(&w), n0 + 1);
    let out = w.input(ev("double", 6050.0, 6800.0));
    assert!(w.tool.line_from.is_none(), "{}", out.message);
    assert_eq!(count(&w), n0 + 1);
    assert!(out.line_marks.is_empty());
    // Esc does not discard what is already set
    down(&mut w, 6000.0, 6900.0);
    down(&mut w, 6050.0, 6900.0);
    w.input(ev("cancel", 0.0, 0.0));
    assert_eq!(count(&w), n0 + 2);
}

/// Continuing at the end of a wire takes its style (thicker here); a start in free space takes the default style.
#[test]
fn continuing_a_wire_takes_its_style() {
    let (mut w, _p) = line_tool("style");
    let thick = put_styled(&mut w, [6000.0, 7000.0], [6100.0, 7000.0], &style("2"));
    assert!((super::testkit::width(&w, PAGE, thick) - 2.0).abs() < 1e-9);
    let n = count(&w);
    // start at the end and keep drawing
    let out = down(&mut w, 6100.0, 7000.0);
    assert_eq!(out.snap_kind, Some(crate::draw::snap::SnapKind::End));
    assert_eq!(marks_of(&out, "start"), vec![[6100.0, 7000.0]], "der Anfang der Fortsetzung ist ein Ring");
    assert!(down(&mut w, 6100.0, 7050.0).committed.is_some());
    assert!(down(&mut w, 6150.0, 7050.0).committed.is_some());
    for (i, _) in super::testkit::lines(&w, PAGE).into_iter().filter(|(i, _)| *i >= n) {
        assert!((super::testkit::width(&w, PAGE, i) - 2.0).abs() < 1e-9, "Stück {i} hat den Stil der Leitung");
    }
    w.input(ev("cancel", 0.0, 0.0));
    // a start in free space: default style
    let n = count(&w);
    down(&mut w, 6000.0, 7200.0);
    assert!(down(&mut w, 6050.0, 7200.0).committed.is_some());
    assert!((super::testkit::width(&w, PAGE, n) - 1.0).abs() < 1e-9);
    // a branch from the middle of a thick wire takes the style too
    w.input(ev("cancel", 0.0, 0.0));
    let n = count(&w);
    down(&mut w, 6050.0, 7000.0);
    assert!(down(&mut w, 6050.0, 7080.0).committed.is_some());
    let branch = super::testkit::lines(&w, PAGE).into_iter().map(|l| l.0).find(|i| *i >= n).unwrap();
    assert!((super::testkit::width(&w, PAGE, branch) - 2.0).abs() < 1e-9);
}

/// Hover on a wire: both ends as marks, open or connected; the info says "Leitung, length".
#[test]
fn hover_on_a_wire_marks_its_ends() {
    let (mut w, _p) = open("hover-wire");
    let a = put_line(&mut w, [6000.0, 7500.0], [6100.0, 7500.0]);
    // a second wire starts at the right end of the first: that end is connected
    put_line(&mut w, [6100.0, 7500.0], [6100.0, 7600.0]);
    let (marks, text) = w.hover_info(PAGE, &[w.doc.id_at(PAGE, a)]);
    assert_eq!(marks.len(), 2, "{marks:?}");
    assert!(marks.contains(&LineMark { p: [6000.0, 7500.0], kind: "end_open" }), "{marks:?}");
    assert!(marks.contains(&LineMark { p: [6100.0, 7500.0], kind: "end_joined" }), "{marks:?}");
    let text = text.expect("Auskunft");
    assert!(text.starts_with("Leitung, 100 pt") && text.contains("offenes Ende"), "{text}");
    // with the select tool the hover shows what a click grabs, the whole run (both pieces), with marks at its ends
    assert!(exec(&mut w, "tool.select").ok);
    let out = w.input(ev("move", 6050.0, 7500.0));
    let mut hv = out.hover.clone();
    hv.sort();
    assert_eq!(hv, vec![w.doc.id_at(PAGE, a), w.doc.id_at(PAGE, a + 1)]);
    assert_eq!(out.hover_marks.len(), 2, "{:?}", out.hover_marks);
    assert!(out.hover_marks.contains(&LineMark { p: [6100.0, 7600.0], kind: "end_open" }), "{:?}", out.hover_marks);
    assert!(out.hover_text.as_deref().is_some_and(|t| t.starts_with("Leitung, 200 pt")), "{:?}", out.hover_text);
    // beside it: nothing
    let out = w.input(ev("move", 6050.0, 7540.0));
    assert!(out.hover.is_empty() && out.hover_marks.is_empty() && out.hover_text.is_none());
}

/// Hover on a device: its pins as marks (used or open) like the connection points of the sheet, plus tag and counter.
#[test]
fn hover_on_a_device_marks_its_pins() {
    let (w, _p) = open("hover-dev");
    let mut checked = 0;
    for page in 101..=105 {
        let m = w.doc.model(page).expect("model");
        let pin_marks = w.doc.pin_marks(page);
        for d in m.devices.iter().filter(|d| d.placement.is_some() && !d.pins.is_empty()) {
            let (marks, text) = w.hover_info(page, &d.members);
            let n_pins = d.pins.len();
            assert_eq!(marks.len(), n_pins, "{}", d.tag());
            let text = text.expect("info text");
            assert!(text.contains(&format!("von {n_pins} Anschlüssen belegt")), "{text}");
            // the same answer as the connection points of the sheet (open = orange, used = green)
            for mk in &marks {
                let want = pin_marks.iter().filter(|(p, _)| (p[0] - mk.p[0]).abs() < 0.05 && (p[1] - mk.p[1]).abs() < 0.05).any(|(_, c)| *c);
                assert_eq!(mk.kind == "pin_joined", want, "pin {:?} in {text}", mk.p);
            }
            checked += 1;
        }
    }
    assert!(checked >= 10, "too few devices checked: {checked}");
}

/// Stepping back after a branch takes back the junction dot too (one undo step, nothing is left behind).
#[test]
fn back_removes_the_junction_dot_too() {
    let (mut w, _p) = line_tool("back-dot");
    put_line(&mut w, [6100.0, 6000.0], [6100.0, 6100.0]);
    let n = count(&w);
    down(&mut w, 6000.0, 6050.0);
    assert!(down(&mut w, 6100.0, 6050.0).committed.is_some());
    assert_eq!(dots_since(&w, n), vec![[6100.0, 6050.0]]);
    assert!(w.input(ev("digit", 11.0, 0.0)).committed.is_some());
    assert_eq!(count(&w), n, "Leitung und Punkt sind weg");
    assert_eq!(w.tool.line_from, Some((PAGE, [6000.0, 6050.0])));
    // nothing wrong was put on the redo list in between: one step
    assert!(w.redo());
    assert_eq!(dots_since(&w, n), vec![[6100.0, 6050.0]]);
}

/// If the snap jumps to another point at the second click of a double click and sets a piece there, the double click
/// takes it back (also from the redo list): the wire ends at the point of the first click.
#[test]
fn double_click_takes_back_the_piece_of_its_second_click() {
    // with grid: the first click is just before the middle between two grid points, the second 3 units further
    let (mut w, _p) = line_tool("double-back");
    w.set_grid_snap(true);
    let n0 = count(&w);
    let s0 = down(&mut w, 6000.0, 6800.0).snap.unwrap();
    let out = down(&mut w, s0[0] + 54.9, s0[1]);
    assert!(out.committed.is_some());
    let p2 = out.snap.unwrap();
    // second click: out of reach of the wire end, the snap jumps to the next grid point
    let out = down(&mut w, s0[0] + 57.9, s0[1]);
    assert!(out.committed.is_some(), "der zweite Klick setzt ein Stück: {}", out.message);
    assert!(out.snap.unwrap()[0] > p2[0] + 1.0);
    assert_eq!(count(&w), n0 + 2);
    let out = w.input(ev("double", s0[0] + 57.9, s0[1]));
    assert!(out.committed.is_some(), "{}", out.message);
    assert_eq!(count(&w), n0 + 1, "nur das Stück des ersten Klicks bleibt");
    assert!(w.tool.line_from.is_none() && w.tool.line_trail.is_empty() && w.tool.line_downs.is_empty());
    assert!(!w.redo(), "das zurückgenommene Stück liegt nicht in der Wiederholen-Liste");
    // a single undo takes the first piece, not another one
    assert!(w.undo());
    assert_eq!(count(&w), n0);
}

/// Two clicks further apart (no double click within 4 pixels) or a double click right after the start keep everything.
#[test]
fn double_click_keeps_far_pieces_and_the_first_piece_after_the_start() {
    let (mut w, _p) = line_tool("double-far");
    let n0 = count(&w);
    down(&mut w, 6000.0, 6900.0);
    down(&mut w, 6050.0, 6900.0);
    down(&mut w, 6100.0, 6900.0);
    assert_eq!(count(&w), n0 + 2);
    w.input(ev("double", 6100.0, 6900.0));
    assert_eq!(count(&w), n0 + 2, "weit auseinander: beide Stücke bleiben");
    // start, then a double click beside it: the first piece is wanted (no second point before it)
    let n1 = count(&w);
    down(&mut w, 6000.0, 7000.0);
    down(&mut w, 6002.0, 7000.0);
    w.input(ev("double", 6002.0, 7000.0));
    assert_eq!(count(&w), n1 + 1);
    assert!(w.tool.line_from.is_none());
}

/// Hover on a group of several devices names no single tag.
#[test]
fn hover_on_several_devices_counts_them() {
    let (w, _p) = open("hover-many");
    let m = w.doc.model(PAGE).expect("model");
    let mut devs = m.devices.iter().filter(|d| d.placement.is_some() && !d.pins.is_empty());
    let (a, b) = (devs.next().expect("first device"), devs.next().expect("second device"));
    let mut ids: Vec<kxmodel::ElementId> = a.members.iter().chain(&b.members).copied().collect();
    ids.sort_unstable();
    ids.dedup();
    let (_, text) = w.hover_info(PAGE, &ids);
    assert!(text.as_ref().is_some_and(|t| t.starts_with("2 Geräte, ")), "{text:?}");
}

#[test]
fn release_end_and_restart_do_not_join_wires_or_force_a_project_refresh() {
    for end in ["cancel", "finish", "escape"] {
        let (mut w, _p) = line_tool(&format!("restart-{end}"));
        let n = count(&w);
        w.input_answer(ev("down", 6000., 6000.));
        assert!(w.input_answer(ev("down", 6100., 6000.)).committed.is_some());
        assert!(w.follow_due());
        w.input_answer(ev("up", 6100., 6000.));
        assert!(w.follow_due());
        if end == "escape" {
            let cancelled = w.input_answer(ev("escape", 0., 0.));
            assert_eq!(cancelled.flags.unwrap().tool, Tool::Select);
            assert!(cancelled.preview.is_empty() && cancelled.line_marks.is_empty());
            assert!(exec(&mut w, "tool.line").ok);
        } else {
            w.input_answer(ev(end, 0., 0.));
        }
        assert!(w.tool.line_from.is_none());
        assert!(w.tool.snap_hold.get().is_none());
        let restart = w.input_answer(ev("down", 6200., 6100.));
        assert!(restart.committed.is_none());
        assert!(w.follow_due());
        assert_eq!(w.tool.line_from, Some((PAGE, [6200., 6100.])));
        assert_eq!(count(&w), n + 1);
        assert!(w.input_answer(ev("down", 6300., 6100.)).committed.is_some());
        assert_eq!(count(&w), n + 2);
        w.input_answer(ev("finish", 0., 0.));
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(count(&w), n + 1);
        assert!(exec(&mut w, "edit.redo").ok);
        assert_eq!(count(&w), n + 2);
    }
}

#[test]
fn a_refused_route_does_not_advance_or_silently_change_style() {
    let (mut w, _p) = line_tool("refused-route");
    down(&mut w, 6000., 6000.);
    let before = count(&w);
    let step = w.doc.step_mark();
    w.tool.line_like = Some(kxmodel::ElementId::from_u32(u32::MAX));
    let refused = down(&mut w, 6100., 6100.);
    assert!(refused.committed.is_none());
    assert!(!refused.message.is_empty());
    assert!(w.tool.line_trail.is_empty());
    assert_eq!(w.tool.line_from, Some((PAGE, [6000., 6000.])));
    assert_eq!(w.doc.step_mark(), step);
    assert_eq!(count(&w), before);
}
