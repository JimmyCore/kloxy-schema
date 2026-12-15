//! The cabinet commands on the kloxy twin of an EWF project: written back with the project.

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

#[test]
fn a_cabinet_view_with_its_moves_is_written_back() {
    let _einst = SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("cabinet-twin-kloxy");
    let (files, a) = after_in(&p, cabinet);
    assert!(a.ok, "{}", a.message);
    assert!(files.contains_key("0110.ewd"), "the new sheet is written");
    // the saved project reads with the view on its sheet
    let mut y = Workspace::open(p.path());
    assert!(y.doc.twin.is_some());
    assert!(shown(&mut y).contains(PLACE));
    assert!(!geometry(&mut y, VIEW_SHEET).is_empty());
    let kept = y.doc.devices().placements().iter().filter(|p| p.page == VIEW_SHEET).count();
    assert!(kept > 0, "devices are placed on the view sheet");
}
