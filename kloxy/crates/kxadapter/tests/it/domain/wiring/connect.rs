//! The units to connect, read from a sheet of the twin of the sample project.

use kxmodel::edit::{Book, Store};
use kxsdk::api::wiring::autolayout::{connect_units, ConnUnit};
use std::collections::BTreeSet;

#[test]
fn connect_units_reads_devices_and_wires_of_a_sheet() {
    let p = kxtest::Projekt::mehrzweckhalle("domain-connect-units");
    let mut k = kxadapter::ewf::open_twin(p.path(), None).expect("the twin of the sample project").project;
    let sheet = k.open_sheet(102).expect("sheet 102");
    let m = k.sheet(sheet).expect("model");
    let looks = k.appearances(sheet);
    let dev = m.devices.iter().find(|d| !d.pins.is_empty()).expect("a device with pins");
    let sel: BTreeSet<kxmodel::ElementId> = dev.members.iter().copied().collect();
    let units = connect_units(&m, &looks, &sel, &|_| false);
    assert_eq!(units.len(), 1);
    match &units[0] {
        ConnUnit::Device { pins, free, .. } => {
            assert!(!pins.is_empty());
            assert_eq!(pins.len(), free.len(), "nothing is connected when `connected` says so");
        }
        _ => panic!("device expected"),
    }
    // everything connected: no free pins left
    let units = connect_units(&m, &looks, &sel, &|_| true);
    match &units[0] {
        ConnUnit::Device { free, .. } => assert!(free.is_empty()),
        _ => panic!("device expected"),
    }
    // empty selection: nothing
    assert!(connect_units(&m, &looks, &BTreeSet::new(), &|_| false).is_empty());
}
