//! Point tool and the shape tools: preview, one undo step each.

use super::hilfe::*;

#[test]
fn point_tool_adds_a_point() {
    let (mut w, _p) = open("point");
    let n0 = count(&w);
    exec(&mut w, "tool.point");
    let out = w.input(ev("down", 150.0, 100.0));
    assert!(out.committed.is_some());
    assert_eq!(count(&w), n0 + 1);
}

#[test]
fn shape_tool_draws_all_kinds_with_preview_and_one_undo_step_each() {
    let (mut w, _p) = open("shapes");
    // two-click shapes
    for id in ["tool.rect", "tool.rrect", "tool.oval", "tool.arc", "tool.arrow"] {
        assert!(exec(&mut w, id).ok, "{id}");
        let n0 = count(&w);
        w.input(ev("down", 100.0, 100.0));
        let out = w.input(ev("move", 180.0, 160.0));
        assert!(!out.preview.is_empty(), "{id}: no preview");
        let out = w.input(ev("down", 180.0, 160.0));
        assert!(out.committed.is_some(), "{id}: nothing set");
        assert_eq!(count(&w), n0 + 1, "{id}");
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(count(&w), n0, "{id}: undo");
    }
    // polygon: three points, a double click ends; curve: "finish" stands for Enter
    for (id, end) in [("tool.poly", "double"), ("tool.curve", "finish")] {
        assert!(exec(&mut w, id).ok);
        let n0 = count(&w);
        for (x, y) in [(100.0, 100.0), (160.0, 140.0), (200.0, 100.0)] {
            w.input(ev("down", x, y));
        }
        let out = w.input(ev("move", 230.0, 130.0));
        assert!(!out.preview.is_empty());
        let out = w.input(ev(end, 230.0, 130.0));
        assert!(out.committed.is_some(), "{id}: nothing set");
        assert_eq!(count(&w), n0 + 1);
        assert!(exec(&mut w, "edit.undo").ok);
        assert_eq!(count(&w), n0);
    }
    // a single point makes no polygon
    assert!(exec(&mut w, "tool.poly").ok);
    let n0 = count(&w);
    w.input(ev("down", 100.0, 100.0));
    let out = w.input(ev("finish", 100.0, 100.0));
    assert!(out.committed.is_none());
    assert_eq!(count(&w), n0);
}
