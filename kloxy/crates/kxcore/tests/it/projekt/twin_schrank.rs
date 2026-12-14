//! The cabinet commands on the kloxy twin of an EWF project: written back with the project, the EWF project reads as after
//! the same commands on the EWF project itself.

use super::twin::{changed, switch};
use super::twin_commands::after_in;
use crate::geraete::schrank::{dimension, geometry, shown, PLACE, VIEW_SHEET};
use kxcore::settings::SettingsHere;
use kxcore::{exec_arg, CommandOut, Workspace};

/// Sizes eight devices, makes the view, moves a device along its rail and updates the view.
fn cabinet(w: &mut Workspace) -> CommandOut {
    dimension(w, 0..8);
    let made = exec_arg(w, "cab.new", Some(&format!("ort={PLACE};gehaeuse=ESA003;blatt={VIEW_SHEET}")));
    assert!(made.ok, "{}", made.message);
    let tag = w.doc.cabinet_overview().views[0].rails.iter().find(|r| r.groups.len() >= 2).map(|r| r.groups[0].tag.clone()).expect("a rail with two devices");
    let moved = exec_arg(w, "cab.move", Some(&format!("ort={PLACE};geraet={tag};rechts")));
    assert!(moved.ok, "{}", moved.message);
    exec_arg(w, "cab.update", Some(&format!("ort={PLACE}")))
}

/// The lines in which two files differ, as pairs; the files have as many lines.
fn differing_lines(a: &[u8], b: &[u8]) -> Vec<(String, String)> {
    let text = |x: &[u8]| String::from_utf8_lossy(x).replace('\r', "");
    let (x, y) = (text(a), text(b));
    assert_eq!(x.lines().count(), y.lines().count(), "the files have as many lines");
    x.lines().zip(y.lines()).filter(|(p, q)| p != q).map(|(p, q)| (p.to_string(), q.to_string())).collect()
}

#[test]
fn a_cabinet_view_with_its_moves_is_written_back_as_ewf_writes_it() {
    let _einst = SettingsHere::enter();
    let (pe, pt) = (kxtest::Projekt::mehrzweckhalle("cabinet-twin-ewf"), kxtest::Projekt::mehrzweckhalle("cabinet-twin-kloxy"));
    let (ewf, a) = after_in(&pe, false, cabinet);
    let (twin, b) = after_in(&pt, true, cabinet);
    assert_eq!((a.ok, &a.message), (b.ok, &b.message));
    // the project file and every sheet but the new one are the same bytes
    let different = changed(&ewf, &twin);
    assert_eq!(different, ["0110.ewd", "main.ewm"], "{different:?}");
    // the main file differs in the stale text EWF keeps of the tag its housing got when it was placed: the tags by path
    // renamed the device, EWF leaves the text of the group, the twin writes the tag the device has
    assert_eq!(differing_lines(&ewf["main.ewm"], &twin["main.ewm"]), [("num 2".to_string(), "num 3".to_string()), ("txt 110A2".to_string(), "txt A3".to_string())]);
    // the new sheet is written from the kloxy sheet, its form drawn a little differently than the form file does: the saved
    // projects are compared by what they read
    switch(false);
    let (mut x, mut y) = (Workspace::open(pe.path()), Workspace::open(pt.path()));
    assert!(x.doc.twin.is_none() && y.doc.twin.is_none());
    assert_eq!(shown(&mut x), shown(&mut y));
    assert_eq!(geometry(&mut x, VIEW_SHEET), geometry(&mut y, VIEW_SHEET));
    assert!(!geometry(&mut y, VIEW_SHEET).is_empty());
    let kept = |w: &mut Workspace| w.doc.devices().placements().iter().filter(|p| p.page == VIEW_SHEET).map(|p| p.symbol.clone()).collect::<Vec<_>>();
    assert_eq!(kept(&mut x), kept(&mut y));
}
