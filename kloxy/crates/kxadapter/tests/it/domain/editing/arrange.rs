//! The units of an arrangement on a sheet of the twin of the sample project.

use kxmodel::edit::{Book, Store};
use kxmodel::ElementId;
use kxsdk::api::editing::arrange::arrange_units;
use std::collections::BTreeSet;

#[test]
fn units_follow_device_groups_and_skip_loose_wires() {
    let p = kxtest::Projekt::mehrzweckhalle("domain-arrange-units");
    let mut k = kxadapter::ewf::open_twin(p.path(), None).expect("the twin of the sample project").project;
    let sheet = k.open_sheet(102).expect("sheet 102");
    let m = k.sheet(sheet).expect("model");
    let items = k.draw(sheet).expect("drawing");
    let dev = m.devices.first().expect("a device on sheet 102");
    let lines: Vec<ElementId> = m.wires.iter().filter(|w| m.device_of(w.id).is_none()).map(|l| l.id).take(2).collect();
    assert_eq!(lines.len(), 2, "two loose wires on sheet 102");
    // device selected: one unit with the whole group, loose wires are not units
    let mut sel: BTreeSet<ElementId> = dev.members.iter().copied().collect();
    sel.extend(lines.iter().copied());
    let units = arrange_units(&m, &items, &sel);
    assert_eq!(units.len(), 1, "only the device");
    assert_eq!(units[0].ids, dev.members);
    assert!(units[0].b[0] <= units[0].b[2] && units[0].b[1] <= units[0].b[3]);
    // only wires selected: each wire is its own unit
    let sel: BTreeSet<ElementId> = lines.iter().copied().collect();
    let units = arrange_units(&m, &items, &sel);
    assert_eq!(units.len(), 2);
    assert!(units.iter().all(|u| u.ids.len() == 1));
    // nothing selected, nothing to arrange
    assert!(arrange_units(&m, &items, &BTreeSet::new()).is_empty());
}
