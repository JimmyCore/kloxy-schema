//! Clipboard and arrow keys: copy, cut, paste (at the pointer and at the original position), undo, arrow steps. Works
//! on a copy of the sample project.

use super::hilfe::*;

/// The motor `-102M2` on sheet 102.
const MOTOR: &str = "102M2";

/// The device with tag `tag` on sheet `page`: all its objects selected.
fn select_device(w: &mut Workspace, page: i64, tag: &str) {
    let m = w.doc.session.as_ref().unwrap().model(page).unwrap();
    let d = m.devices.iter().find(|d| d.tag().trim_start_matches('-') == tag).unwrap_or_else(|| panic!("{tag} not on sheet {page}"));
    w.select_ids(page, d.members.iter().copied());
}

/// Tags of the devices of sheet `page`.
fn tags(w: &Workspace, page: i64) -> Vec<String> {
    w.doc.session.as_ref().unwrap().model(page).unwrap().devices.iter().map(|d| d.tag()).collect()
}

/// Lower left corner of the devices the selection belongs to.
fn corner(w: &Workspace) -> P {
    let m = w.doc.session.as_ref().unwrap().model(w.view.sel_page()).unwrap();
    let sel = w.sel_ids();
    let bb = m
        .devices
        .iter()
        .filter(|d| d.members.iter().any(|i| sel.contains(i)))
        .filter_map(|d| d.bbox)
        .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, c| [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[2]), b[3].max(c[3])]);
    [bb[0], bb[1]]
}

/// Selects some device of sheet `page` by clicking it.
fn select_any_device(w: &mut Workspace, page: i64) -> P {
    let p = device_point(w, page);
    let at = |kind: &str| InputEv { kind: kind.into(), page, x: p[0], y: p[1], tol: 3.0, shift: false, alt: false, ctrl: false };
    w.input(at("down"));
    w.input(at("up"));
    assert!(!w.view.selection().is_empty());
    p
}

#[test]
fn copy_needs_a_selection_and_does_not_touch_the_sheet() {
    let (mut w, _p) = open("copy");
    w.view.set_sel_page(PAGE);
    assert!(!exec(&mut w, "edit.copy").ok);
    assert!(!exec(&mut w, "edit.paste").ok, "empty clipboard");
    select_device(&mut w, PAGE, MOTOR);
    let (n0, b0) = (count(&w), bytes(&mut w));
    let r = exec(&mut w, "edit.copy");
    assert!(r.ok, "{}", r.message);
    assert!(r.changed.is_empty() && !r.flags.unwrap().can_undo);
    assert_eq!((count(&w), bytes(&mut w)), (n0, b0));
    assert!(w.clip_info().unwrap() > 1, "a device has several objects");
}

#[test]
fn paste_at_the_pointer_lands_there_with_a_new_tag_and_one_undo_step() {
    let (mut w, _p) = open("paste");
    select_device(&mut w, PAGE, MOTOR);
    let from = corner(&w);
    assert!(exec(&mut w, "edit.copy").ok);
    let (n0, b0) = (count(&w), bytes(&mut w));
    let r = exec_arg(&mut w, "edit.paste", Some(&format!("seite={PAGE};x={};y={}", FAR[0], FAR[1])));
    assert!(r.ok, "{}", r.message);
    assert!(r.changed.contains(&PAGE));
    let added = count(&w) - n0;
    assert_eq!(added, w.clip_info().unwrap());
    assert_eq!(w.view.selection().len(), added, "the new objects are selected");
    assert_eq!(w.view.sel_page(), PAGE);
    // the corner of the copy lies at the pointer (snapped to the grid), not at the original
    let at = corner(&w);
    assert!((at[0] - FAR[0]).abs() <= 10.0 && (at[1] - FAR[1]).abs() <= 10.0, "copy at {at:?}, original at {from:?}");
    // the original keeps its tag, the copy gets a new one
    let t = tags(&w, PAGE);
    assert_eq!(t.iter().filter(|x| x.trim_start_matches('-') == MOTOR).count(), 1, "{t:?}");
    assert!(r.message.contains("Kennzeichen"), "{}", r.message);
    // the report to the UI carries the selection
    let g = w.take_goto().expect("jump request");
    assert_eq!((g.page, g.selection.len()), (PAGE, added));
    // one step back
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w), b0);
}

#[test]
fn paste_without_pointer_is_offset_and_original_keeps_the_coordinates() {
    let (mut w, _p) = open("orig");
    select_device(&mut w, PAGE, MOTOR);
    let from = corner(&w);
    assert!(exec(&mut w, "edit.copy").ok);
    let r = exec(&mut w, "edit.paste");
    assert!(r.ok, "{}", r.message);
    let c = corner(&w);
    assert!((c[0] - from[0] - 20.0).abs() < 0.01 && (c[1] - from[1] + 20.0).abs() < 0.01, "offset: {c:?} against {from:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    // original position: same coordinates, also on another sheet
    let r = exec_arg(&mut w, "edit.paste.orig", Some("seite=103"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.view.sel_page(), 103);
    let c = corner(&w);
    assert!((c[0] - from[0]).abs() < 0.01 && (c[1] - from[1]).abs() < 0.01, "{c:?} against {from:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    // invalid input
    let b_ok = bytes(&mut w);
    assert!(!exec_arg(&mut w, "edit.paste", Some("seite=abc")).ok);
    assert!(!exec_arg(&mut w, "edit.paste", Some("x=nan;y=1")).ok);
    assert!(!exec_arg(&mut w, "edit.paste", Some("seite=999;x=1;y=1")).ok);
    assert_eq!(bytes(&mut w), b_ok, "failures change nothing");
}

#[test]
fn cut_removes_and_paste_brings_the_device_back_with_its_tag() {
    let (mut w, _p) = open("cut");
    select_device(&mut w, PAGE, MOTOR);
    let (n0, b0) = (count(&w), bytes(&mut w));
    let r = exec(&mut w, "edit.cut");
    assert!(r.ok, "{}", r.message);
    let clip = w.clip_info().unwrap();
    assert_eq!(count(&w), n0 - clip);
    assert!(w.view.selection().is_empty());
    assert!(!tags(&w, PAGE).iter().any(|t| t.trim_start_matches('-') == MOTOR));
    // paste again: the tag is free and stays
    let r = exec_arg(&mut w, "edit.paste.orig", Some(&format!("seite={PAGE}")));
    assert!(r.ok, "{}", r.message);
    assert_eq!(count(&w), n0);
    assert_eq!(tags(&w, PAGE).iter().filter(|t| t.trim_start_matches('-') == MOTOR).count(), 1);
    // two steps back: the state before cutting
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w), b0);
}

#[test]
fn the_commands_are_registered_in_the_core() {
    let known = kxcore::commands::implemented();
    for id in ["edit.copy", "edit.cut", "edit.paste", "edit.paste.orig", "edit.nudge", "edit.find", "edit.replace", "xlink.follow", "xlink.goto", "nav.back", "nav.forward"] {
        assert!(known.contains(&id), "{id}");
    }
}

#[test]
fn nudge_moves_the_selection_by_grid_steps_and_a_held_key_is_one_undo_step() {
    let (mut w, _p) = open("nudge");
    let ids = place_free(&mut w, FAR);
    w.select_ids(PAGE, ids.iter().copied());
    let from = corner(&w);
    let b0 = bytes(&mut w);
    let r = exec_arg(&mut w, "edit.nudge", Some("dx=1;dy=0"));
    assert!(r.ok, "{}", r.message);
    let c = corner(&w);
    assert!((c[0] - from[0] - 10.0).abs() < 0.01 && (c[1] - from[1]).abs() < 0.01, "{c:?} against {from:?}");
    // shift: five steps, downwards; a held key = the same step
    for _ in 0..3 {
        w.set_nudge_age(std::time::Duration::ZERO);
        assert!(exec_arg(&mut w, "edit.nudge", Some("dx=0;dy=-5")).ok);
    }
    let c = corner(&w);
    assert!((c[1] - from[1] + 150.0).abs() < 0.01, "{c:?}");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w), b0, "all arrow steps back in one step");
    // errors
    w.select_ids(PAGE, ids.iter().copied());
    assert!(!exec_arg(&mut w, "edit.nudge", Some("dx=0;dy=0")).ok);
    assert!(!exec_arg(&mut w, "edit.nudge", Some("dx=abc")).ok);
    assert!(!exec_arg(&mut w, "edit.nudge", Some("dx=1e9")).ok);
    w.view.clear_selection();
    assert!(!exec_arg(&mut w, "edit.nudge", Some("dx=1")).ok);
}

#[test]
fn a_new_selection_starts_a_new_nudge_step() {
    let (mut w, _p) = open("nudge2");
    let ids = place_free(&mut w, FAR);
    w.select_ids(PAGE, ids.iter().copied());
    assert!(exec_arg(&mut w, "edit.nudge", Some("dx=1")).ok);
    let b1 = bytes(&mut w);
    let mut fewer = ids.clone();
    fewer.pop();
    w.select_ids(PAGE, fewer);
    let r = exec_arg(&mut w, "edit.nudge", Some("dy=1"));
    assert!(r.ok, "{}", r.message);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(bytes(&mut w), b1, "another selection, a step of its own");
}

#[test]
fn switching_the_schema_keeps_the_clipboard_and_is_refused_while_the_ai_is_busy() {
    let proj = work_copy("switch");
    let mut w = Workspace::open_ewf(proj.path());
    select_any_device(&mut w, PAGE);
    assert!(exec(&mut w, "edit.copy").ok);
    assert!(w.clip_info().is_some());
    assert!(w.switch_blocker().is_none());
    // proposal open or request under way: no switch
    let zeichner = w.ai.agents.agents.first().unwrap().id;
    let sid = w.ai_session_for(zeichner).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().status = kxagents::agents::Status::Running;
    assert!(w.switch_blocker().unwrap().contains("KI-Anfrage"));
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().status = kxagents::agents::Status::Ready;
    assert!(w.switch_blocker().is_none());
    // switch: the clipboard comes along, the session stays
    let proj = work_copy("switch2");
    let other = Workspace::open_ewf(proj.path());
    w.replace_with(other);
    assert!(w.clip_info().is_some(), "the clipboard stays");
    assert!(w.ai.sessions.iter().any(|s| s.id == sid), "idle AI sessions stay");
    assert!(!w.flags().can_undo, "the new schema has a history of its own");
}
