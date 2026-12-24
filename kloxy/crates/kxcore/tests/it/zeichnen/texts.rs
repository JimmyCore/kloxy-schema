//! Free texts: the text tool asks for the text, a double click changes it; one undo step each.

use super::hilfe::*;
use kxmodel::draw::Prim;

#[test]
fn text_tool_asks_then_inserts_one_undo_step() {
    let (mut w, _p) = open("text");
    assert!(!exec_arg(&mut w, "tool.text.commit", Some("12\nHallo")).ok, "no place chosen yet");
    assert!(exec(&mut w, "tool.text").ok);
    let n0 = count(&w);
    let out = w.input(ev("down", 305.0, 405.0));
    assert!(out.ask_text.is_some(), "the core asks for the text");
    assert_eq!(count(&w), n0, "nothing changes until the input");
    assert!(!exec_arg(&mut w, "tool.text.commit", Some("12\n  ")).ok, "empty text");
    let r = exec_arg(&mut w, "tool.text.commit", Some("10\nHallo\nWelt"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(count(&w), n0 + 1);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), n0);
}

#[test]
fn double_click_on_free_text_asks_and_changes_it_with_one_undo_step() {
    let (mut w, _p) = open("textedit");
    // place a free text
    assert!(exec(&mut w, "tool.text").ok);
    w.input(ev("down", 305.0, 405.0));
    assert!(exec_arg(&mut w, "tool.text.commit", Some("12\nAlt")).ok);
    assert!(exec(&mut w, "tool.select").ok);
    // double click in the middle of the text
    let items = w.doc.page_items(PAGE);
    let last = items.iter().rev().find(|i| matches!(i.prim, Prim::Text { .. })).expect("text not drawn");
    let b = kxsdk::api::geom::prim_bbox(&last.prim);
    let at = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
    let out = w.input(ev("double", at[0], at[1]));
    let (id, text) = out.edit_text.expect("no change dialog asked for");
    assert_eq!(text, "Alt");
    assert!(w.sel_ids().contains(&id));
    let before = bytes(&mut w);
    assert!(!exec_arg(&mut w, "text.set", Some(&format!("{id}\n  "))).ok, "empty text");
    assert!(!exec_arg(&mut w, "text.set", Some(&format!("{id}\nAlt"))).ok, "unchanged");
    assert_eq!(bytes(&mut w), before);
    let r = exec_arg(&mut w, "text.set", Some(&format!("{id}\nNeuer Text\nzweite Zeile")));
    assert!(r.ok, "{}", r.message);
    assert_ne!(bytes(&mut w), before);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w), before, "undo restores the old text");
    // a double click into empty space asks nothing
    let out = w.input(ev("double", 1.0, 1.0));
    assert!(out.edit_text.is_none());
}

#[test]
fn undo_and_redo_of_local_text_reuse_unchanged_sheet_models() {
    let (mut w, _p) = open("local-history");
    let neighbour = w.doc.page_nums().into_iter().find(|&n| n != PAGE).unwrap();
    let original = bytes(&mut w);
    assert!(exec(&mut w, "tool.text").ok);
    w.input(ev("down", 305., 405.));
    assert!(exec_arg(&mut w, "tool.text.commit", Some("12\nLocal")).ok);
    let edited = bytes(&mut w);
    assert_ne!(edited, original);
    let other = w.doc.model(neighbour).unwrap();
    for (command, expected) in [("edit.undo", original), ("edit.redo", edited)] {
        assert!(exec(&mut w, command).ok);
        assert_eq!(bytes(&mut w), expected);
        assert!(std::sync::Arc::ptr_eq(&other, &w.doc.model(neighbour).unwrap()), "{command}");
    }
}

#[test]
fn only_a_column_title_requires_fresh_reports_after_a_plain_text_edit() {
    let (mut w, _p) = open("local-text-follow");
    let frame = w.doc.model(PAGE).unwrap().header.frame;
    for (at, title) in [(FAR, false), ([frame[0] + 50., frame[1] + frame[3] - 50.], true)] {
        let id = add_text(&mut w, PAGE, at, "Initial", 12.);
        w.select_ids(PAGE, [id]);
        w.follow_after();
        w.commit_text_edit(&format!("{id}\nRevised")).unwrap();
        assert_eq!(w.follow_ahead_job().is_some(), title);
        w.follow_after();
        assert!(w.undo());
        assert_eq!(w.follow_ahead_job().is_some(), title);
        w.follow_after();
        assert!(w.redo());
        assert_eq!(w.follow_ahead_job().is_some(), title);
        w.follow_after();
    }
}

#[test]
fn editing_free_text_keeps_the_neighbour_drawing_through_undo_and_redo() {
    let (mut w, _p) = open("local-text-picture");
    let other = w.doc.page_nums().into_iter().find(|n| *n != PAGE).unwrap();
    let id = add_text(&mut w, PAGE, FAR, "Original", 12.);
    w.select_ids(PAGE, [id]);
    w.settle_follow();
    let neighbour = w.doc.page_items(other);
    let original = bytes(&mut w);
    let out = exec_arg(&mut w, "text.set", Some(&format!("{id}\nRevised")));
    assert!(out.ok, "{}", out.message);
    let revised = bytes(&mut w);
    assert_ne!(original, revised);
    assert!(std::sync::Arc::ptr_eq(&neighbour, &w.doc.page_items(other)));
    for (action, expected) in [("edit.undo", original), ("edit.redo", revised)] {
        assert!(exec(&mut w, action).ok);
        assert_eq!(bytes(&mut w), expected);
        assert!(std::sync::Arc::ptr_eq(&neighbour, &w.doc.page_items(other)));
    }
}
