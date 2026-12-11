//! Changing the selection by command: copy, delete, align, rotate, mirror, order, array.

use super::hilfe::*;
use kxcore::Tool;

#[test]
fn delete_and_copy_with_undo() {
    let (mut w, _p) = open("delcopy");
    let n0 = count(&w);
    let p = device_point(&mut w, PAGE);
    w.input(ev("down", p[0], p[1]));
    w.input(ev("up", p[0], p[1]));
    let k = w.view.selection().len();
    assert!(exec(&mut w, "mod.copy").ok);
    assert_eq!(count(&w), n0 + k, "the copy inserts the selection");
    assert!(exec(&mut w, "mod.delete").ok);
    assert_eq!(count(&w), n0, "the copy is deleted again");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), n0 + k);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), n0);
    assert!(!exec(&mut w, "mod.delete").ok, "nothing to delete without a selection");
}

#[test]
fn align_and_distribute_move_devices_and_undo() {
    let (mut w, _p) = open("align");
    let mut ids = place_free(&mut w, FAR);
    ids.extend(place_free(&mut w, [FAR[0] + 100.0, FAR[1] - 200.0]));
    let before = bytes(&mut w);
    w.select_ids(PAGE, ids.iter().copied());
    let r = exec(&mut w, "align.left");
    assert!(r.ok, "{}", r.message);
    assert_ne!(bytes(&mut w), before, "aligning moved nothing");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w), before);
    // undo clears the selection: select again, then onto the grid
    w.select_ids(PAGE, ids.iter().copied());
    let r = exec(&mut w, "arr.grid");
    assert!(r.ok, "{}", r.message);
}

#[test]
fn rotate_mirror_order_change_the_page_with_one_undo_step_each() {
    let (mut w, _p) = open("rotate");
    assert!(!exec(&mut w, "mod.rotate").ok, "nothing to rotate without a selection");
    let ids = place_free(&mut w, FAR);
    let before = bytes(&mut w);
    for id in ["mod.rotate", "mod.mirror", "mod.flip", "mod.rotate.left", "mod.rotate.180"] {
        w.select_ids(PAGE, ids.iter().copied());
        let b0 = bytes(&mut w);
        let r = exec(&mut w, id);
        assert!(r.ok, "{id}: {}", r.message);
        assert_ne!(bytes(&mut w), b0, "{id} changed nothing");
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(bytes(&mut w), b0, "{id}: undo does not restore");
    }
    assert_eq!(bytes(&mut w), before);
    w.select_ids(PAGE, ids.iter().copied());
    assert!(exec(&mut w, "mod.front").ok);
    assert!(exec(&mut w, "mod.back").ok);
}

#[test]
fn rotate_right_turns_clockwise_and_rotate_left_counter_clockwise() {
    let (mut w, _p) = open("rotate-dir");
    let ids = place_free(&mut w, FAR);
    let before = pins_from_insertion(&w, &ids);
    assert!(before.iter().any(|v| v[0].abs() + v[1].abs() > 1.0), "a pin away from the insertion point: {before:?}");
    // y points up: clockwise takes (x, y) to (y, -x), counter-clockwise to (-y, x)
    let near = |a: &[P], b: &[P]| a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p[0] - q[0]).abs() < 0.5 && (p[1] - q[1]).abs() < 0.5);
    w.select_ids(PAGE, ids.iter().copied());
    assert!(exec(&mut w, "mod.rotate").ok);
    let cw: Vec<P> = before.iter().map(|v| [v[1], -v[0]]).collect();
    assert!(near(&pins_from_insertion(&w, &ids), &cw), "rotate turns clockwise: {:?} → {:?}", before, pins_from_insertion(&w, &ids));
    w.select_ids(PAGE, ids.iter().copied());
    assert!(exec(&mut w, "mod.rotate.left").ok);
    assert!(near(&pins_from_insertion(&w, &ids), &before), "90° left takes it back");
    w.select_ids(PAGE, ids.iter().copied());
    assert!(exec(&mut w, "mod.rotate.left").ok);
    let ccw: Vec<P> = before.iter().map(|v| [-v[1], v[0]]).collect();
    assert!(near(&pins_from_insertion(&w, &ids), &ccw), "90° left turns counter-clockwise");
}

#[test]
fn array_copies_the_selection_with_preview_typed_count_and_one_undo_step() {
    let (mut w, _p) = open("array");
    // without a selection
    let r = exec(&mut w, "mod.array");
    assert!(!r.ok && r.message.contains("auswählen"), "{}", r.message);
    let ids = place_free(&mut w, FAR);
    w.select_ids(PAGE, ids.iter().copied());
    let k = w.view.selection().len();
    assert!(k > 0);
    let n0 = count(&w);
    let r = exec(&mut w, "mod.array");
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.tool(), Tool::Array);
    // drag far to the right: preview with step and count
    let out = w.input(ev("move", FAR[0] + 150.0, FAR[1]));
    let (step, n) = out.array.expect("no preview");
    assert!(n >= 1 && step[0] > 0.0, "{step:?} {n}");
    // typing a number sets the count
    let out = w.input(ev("digit", 3.0, 0.0));
    assert_eq!(out.array.map(|a| a.1), Some(3), "typed count");
    let out = w.input(ev("down", FAR[0] + 150.0, FAR[1]));
    assert!(out.committed.is_some(), "{}", out.message);
    assert_eq!(count(&w), n0 + 3 * k, "three copies of the selection");
    assert_eq!(w.tool(), Tool::Select);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), n0, "one step takes back the whole row");
    // Esc cancels
    w.select_ids(PAGE, ids.iter().copied());
    assert!(exec(&mut w, "mod.array").ok);
    w.input(ev("cancel", 0.0, 0.0));
    assert_eq!(w.tool(), Tool::Select);
    assert_eq!(count(&w), n0);
}
