//! The command register of the core: unknown commands are reported, every implemented command is reachable, a command
//! without effect keeps the redo list.

use kxcore::{exec, exec_arg, InputEv, Workspace};

const PAGE: i64 = 102;

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = kxtest::Projekt::mehrzweckhalle(&format!("commands-{tag}"));
    let w = Workspace::open_ewf(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

#[test]
fn unknown_commands_are_reported_not_panicking() {
    let (mut w, _p) = open("unknown");
    let r = exec(&mut w, "tool.symbol");
    assert!(!r.ok);
    assert!(r.message.contains("noch nicht"));
}

/// Every implemented command answers; none says "not yet in the core". The check of the connections, run first, changes
/// nothing on a plant that is up to date.
#[test]
fn every_implemented_command_is_reachable() {
    let (mut w, _p) = open("all");
    let r = exec(&mut w, "check.connections");
    assert!(r.ok && r.changed.is_empty(), "{}", r.message);
    for id in kxcore::commands::implemented() {
        let r = exec_arg(&mut w, id, None);
        assert!(!r.message.contains("gibt es im Kern noch nicht"), "{id}: {}", r.message);
        w.input(InputEv { kind: "cancel".into(), page: PAGE, x: 0.0, y: 0.0, tol: 3.0, shift: false, alt: false, ctrl: false });
        exec(&mut w, "tool.select");
        w.view.clear_selection();
    }
}

#[test]
fn a_command_without_effect_keeps_the_redo_list() {
    let (mut w, _p) = open("redo");
    // bring the terminal plan up to date first: a second run changes nothing
    w.doc.list_set_terminal_order(true).unwrap();
    assert!(exec(&mut w, "term.plan").ok);
    let m = w.doc.session.as_ref().unwrap().model(PAGE).unwrap();
    let d = m.devices.first().expect("a device on sheet 102");
    w.select_ids(PAGE, d.members.iter().copied());
    assert!(exec(&mut w, "mod.front").ok);
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(w.flags().can_redo);
    let r1 = exec(&mut w, "sheet.refresh");
    assert!(w.flags().can_redo, "sheet.refresh: {} changed={:?}", r1.message, r1.changed);
    let r2 = exec(&mut w, "term.plan");
    assert!(w.flags().can_redo, "term.plan: {} changed={:?}", r2.message, r2.changed);
    assert!(w.flags().can_redo, "a command without effect does not take redo away");
    assert!(exec(&mut w, "edit.redo").ok);
}

#[test]
fn odd_revision_dates_do_not_panic() {
    let (mut w, _p) = open("revdate");
    for d in ["€a-1-2", "2026-11-x", "", "--", "ä-ö-ü", "99999-1-1"] {
        let _ = exec_arg(&mut w, "proj.data", Some(&format!("datum={d}")));
        let _ = kxcore::lists::revision(&mut w, Some(&format!("neu;text=t;datum={d}")));
    }
}
