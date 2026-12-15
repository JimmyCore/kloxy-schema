//! The field feeder tool: terminals, cable, device and wires in one step; the preview stands where the click places it.

use super::hilfe::*;
use kxcore::Tool;

/// The sheet in its own size (the paper is the reference for the click position).
fn plain(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = work_copy(tag);
    let w = Workspace::open_ewf(p.path()); // needs the EWF session: the tool tests address objects by their place in the sheet file
    (w, p)
}

fn first_field_device(w: &mut Workspace) -> String {
    let devs = w.doc.field_devices();
    assert!(!devs.is_empty(), "no field devices in the libraries");
    devs[0].name.clone()
}

fn paper(w: &Workspace) -> [f64; 4] {
    w.info().pages.iter().find(|p| p.num == PAGE).expect("sheet 102").paper
}

#[test]
fn feeder_tool_sets_a_field_feeder_as_one_undo_step() {
    let (mut w, _p) = plain("feeder");
    let name = first_field_device(&mut w);
    let paper = paper(&w);
    let n0 = count(&w);
    let r = exec_arg(&mut w, "tool.feeder", Some(&name));
    assert!(r.ok, "{}", r.message);
    assert!(r.ghost.is_some());
    assert_eq!(w.tool(), Tool::Feeder);
    let out = w.input(ev("down", paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.7));
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(count(&w) > n0 + 4, "terminals, cable, device and wires are missing");
    assert!(!w.view.selection().is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), n0, "one undo step takes back the whole feeder");
    // unknown device: error with a list, nothing placed
    let bad = exec_arg(&mut w, "tool.feeder", Some("Gibt es nicht"));
    assert!(!bad.ok && bad.message.contains("Verfügbar"));
}

/// Preview == click: the ghost of the field device stands where the click places it, also when the terminal line snaps
/// onto an existing terminal row (it used to stand 60 pt below the pointer and jump on the click).
#[test]
fn feeder_preview_is_where_the_click_places() {
    let (mut w, _p) = plain("feederpv");
    let name = first_field_device(&mut w);
    let paper = paper(&w);
    assert!(exec_arg(&mut w, "tool.feeder", Some(&name)).ok);
    let (x, y) = (paper[0] + paper[2] * 0.5 + 3.0, paper[1] + paper[3] * 0.7 + 4.0);
    let mv = w.input(ev("move", x, y));
    let fp = mv.feeder.clone().expect("preview of the feeder");
    assert!(!mv.preview.is_empty(), "wires of the preview");
    assert_eq!(mv.snap.map(|s| s[1]), Some(fp.k), "the mark stands on the terminal line");
    let out = w.input(ev("down", x, y));
    assert!(out.committed.is_some(), "{}", out.message);
    let m = w.doc.model(PAGE).unwrap();
    let sel = w.sel_ids();
    let pts: Vec<P> = m.devices.iter().filter(|d| d.members.iter().any(|i| sel.contains(i))).map(|d| d.at).collect();
    assert!(pts.iter().any(|p| near(*p, fp.device, 1e-6)), "device set at {pts:?}, preview {:?}", fp.device);
    for t in &fp.terms {
        assert!(pts.iter().any(|p| near(*p, *t, 1e-6)), "terminal {t:?} missing in {pts:?}");
    }
    // second feeder 25 pt above the new terminal row: the preview snaps onto the row, like the click
    let mv = w.input(ev("move", x + 300.0, fp.k + 25.0));
    let fp2 = mv.feeder.expect("preview");
    assert!(fp2.row, "aligned with a terminal row");
    assert!((fp2.k - (fp.k + 25.0)).abs() <= 60.0 && (fp2.k - (fp.k + 25.0)).abs() > 0.5, "the row, not the pointer: {}", fp2.k);
}
