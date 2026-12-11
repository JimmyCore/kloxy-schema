//! Drawing wires: the line tool and its modes, typed length, multi wire.

use super::hilfe::*;

/// Undo (Ctrl+Z) while a wire is being drawn: the wire goes on from the point taken back, the next piece must not hang
/// free in the air.
#[test]
fn undo_while_drawing_a_line_leaves_a_dangling_start() {
    let (mut w, _p) = open("b16");
    exec(&mut w, "tool.line");
    let a = [FAR[0], FAR[1] + 4.0];
    let b = [FAR[0] + 100.0, FAR[1] + 4.0];
    let c = [FAR[0] + 100.0, FAR[1] + 104.0];
    w.input(ev("down", a[0], a[1]));
    w.input(ev("move", b[0], b[1]));
    w.input(ev("down", b[0], b[1]));
    assert!(exec(&mut w, "edit.undo").ok);
    let mv = w.input(ev("move", c[0], c[1]));
    eprintln!("Vorschau nach Rückgängig: {:?}", mv.preview);
    w.input(ev("down", c[0], c[1]));
    let ls = lines(&w).into_iter().filter(|(_, l)| l[0] >= FAR[0] - 1.0).collect::<Vec<_>>();
    eprintln!("Leitungen: {ls:?}");
    let dangling = ls.iter().any(|(_, l)| near([l[0], l[1]], b, 0.01) || near([l[2], l[3]], b, 0.01)) && !ls.iter().any(|(_, l)| near([l[0], l[1]], a, 0.01) || near([l[2], l[3]], a, 0.01));
    assert!(!dangling, "nach Rückgängig beginnt das nächste Stück frei bei {b:?}");
}

#[test]
fn line_tool_draws_wire_chain_and_undo_removes_it() {
    let (mut w, _p) = open("line");
    let n0 = count(&w);
    assert!(exec(&mut w, "tool.line").ok);
    assert_eq!(w.tool(), kxcore::Tool::Line);
    // two clicks in a free corner of the sheet, the second one diagonal: 90° mode puts in a bend
    let a = [120.0, 80.0];
    let b = [200.0, 140.0];
    w.input(ev("down", a[0], a[1]));
    let mv = w.input(ev("move", b[0], b[1]));
    assert_eq!(mv.preview.len(), 2, "preview in 90° mode: two pieces, is {:?}", mv.preview);
    let up = w.input(ev("down", b[0], b[1]));
    assert!(up.committed.is_some());
    assert_eq!(count(&w), n0 + 2, "two wire pieces");
    // Esc ends the chain
    w.input(ev("cancel", 0.0, 0.0));
    let n1 = count(&w);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), n0);
    assert!(n1 > n0);
}

#[test]
fn line_modes_change_the_route() {
    let (mut w, _p) = open("modes");
    exec(&mut w, "tool.line");
    w.input(ev("down", 120.0, 80.0));
    exec(&mut w, "linemode.frei");
    let free = w.input(ev("move", 200.0, 140.0));
    assert_eq!(free.preview.len(), 1, "free: one straight wire");
    exec(&mut w, "linemode.45");
    let d45 = w.input(ev("move", 200.0, 140.0));
    assert!(!d45.preview.is_empty());
    exec(&mut w, "linemode.90");
    let ortho = w.input(ev("move", 200.0, 140.0));
    assert_eq!(ortho.preview.len(), 2);
    // Tab switches which direction runs first
    let first = ortho.preview[0];
    w.input(ev("flip", 0.0, 0.0));
    let flipped = w.input(ev("move", 200.0, 140.0));
    assert_ne!(first, flipped.preview[0]);
}

#[test]
fn typed_length_draws_the_wire_in_the_direction_of_the_pointer() {
    let (mut w, _p) = open("typelen");
    assert!(exec(&mut w, "tool.line").ok);
    let dig = |w: &mut Workspace, d: u8| w.input(ev("digit", d as f64, 0.0));
    // without a start point digits do nothing
    let out = dig(&mut w, 5);
    assert!(out.hint.is_none());
    w.input(ev("down", FAR[0], FAR[1]));
    // pointer to the right: the hint shows length and angle
    let out = w.input(ev("move", FAR[0] + 80.0, FAR[1] + 3.0));
    assert!(out.hint.as_deref().unwrap_or("").contains("pt"), "{:?}", out.hint);
    // typed 4 2 , 5
    dig(&mut w, 4);
    dig(&mut w, 2);
    dig(&mut w, 10);
    let out = dig(&mut w, 5);
    assert_eq!(out.hint.as_deref(), Some("Länge 42.5▏ pt, Enter"));
    // backspace removes the 5
    let out = dig(&mut w, 11);
    assert_eq!(out.hint.as_deref(), Some("Länge 42.▏ pt, Enter"));
    dig(&mut w, 5);
    let n0 = count(&w);
    let out = w.input(ev("finish", 0.0, 0.0));
    assert!(out.committed.is_some(), "nothing drawn: {}", out.message);
    assert_eq!(count(&w), n0 + 1);
    // the wire is 42.5 long and horizontal (90° mode, pointer to the right)
    let m = w.doc.session.as_ref().unwrap().model(PAGE).unwrap();
    assert!(m.wires.iter().any(|l| l.horizontal() && ((l.b[0] - l.a[0]).abs() - 42.5).abs() < 1e-6), "no wire of length 42.5");
    // Enter without a number ends the wire; the next click starts anew
    let out = w.input(ev("finish", 0.0, 0.0));
    assert!(out.committed.is_none());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), n0, "undo takes the wire away");
}

#[test]
fn multi_wire_marks_points_then_sets_parallel_wires_as_one_step() {
    let (mut w, _p) = open("multi");
    assert!(exec(&mut w, "tool.multi").ok);
    // a frame over the whole sheet
    w.input(ev("down", 0.0, 0.0));
    let out = w.input(ev("up", 3000.0, 3000.0));
    assert!(!out.marks.is_empty(), "no pins marked: {}", out.message);
    let n0 = count(&w);
    // Esc clears the marks
    let out = w.input(ev("cancel", 0.0, 0.0));
    assert!(out.marks.is_empty());
    // mark again, then click a target far below
    w.input(ev("down", 0.0, 0.0));
    let out = w.input(ev("up", 3000.0, 3000.0));
    let first = out.marks[0];
    let out = w.input(ev("move", first[0] + 3.0, first[1] - 200.0));
    assert!(!out.marks.is_empty());
    let out = w.input(ev("down", first[0] + 3.0, first[1] - 200.0));
    assert!(out.committed.is_some(), "the multi wire set nothing: {}", out.message);
    assert!(count(&w) > n0);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), n0, "all wires back in one step");
}
