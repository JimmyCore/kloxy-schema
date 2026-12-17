//! A cable of a field feeder, placed through `Store` on the twin of the sample project.

use kxmodel::edit::{Book, Store};
use kxmodel::Class;

const PAGE: i64 = 102;

#[test]
fn the_cores_of_a_new_cable_are_numbered_from_left_to_right() {
    let p = kxtest::Projekt::mehrzweckhalle("feeder-cable");
    // the symbols of Firma Elektro as its builders describe them
    let defs: Vec<_> = kxsdk::api::library::electrical::groups().into_iter().flat_map(|g| g.symbols).map(|(_, d)| d).collect();
    let sym = |name: &str| kxsdk::api::ops::symbol(defs.iter().find(|d| d.id == name).expect(name));
    let mut s = kxadapter::ewf::open_twin(p.path(), None).expect("the twin of the sample project").project;
    let sheet = kxsdk::api::ops::sheet_id(&mut s, PAGE).unwrap();
    let cores = [[400.0, 300.0], [420.0, 300.0], [440.0, 300.0]];
    let first = kxsdk::api::wiring::feeder::place_cable(&mut s, sheet, &cores, &sym("FEW001"), &sym("FEW002")).expect("the first core");
    let m = s.sheet(sheet).unwrap();
    let mut placed: Vec<_> = m.devices.iter().filter(|d| d.class == Class::Cable && cores.iter().any(|c| c[0] == d.at[0] && c[1] == d.at[1])).collect();
    placed.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    assert_eq!(placed.len(), 3);
    assert_eq!(placed[0].id, first[0]);
    let names: Vec<&str> = placed.iter().map(|d| d.pins[0].name.as_str()).collect();
    assert_eq!(names, ["1", "2", "3"]);
    // the cores are one cable, not a device
    assert!(placed[0].tag().starts_with("-W"), "{}", placed[0].tag());
    let devices = s.devices();
    let cable: Vec<_> = placed.iter().map(|d| d.placement.and_then(|p| devices.placement(p)?.cable)).collect();
    assert!(cable[0].is_some() && cable.iter().all(|c| *c == cable[0]), "{cable:?}");
    assert!(placed.iter().all(|d| d.placement.and_then(|p| devices.device_of(p)).is_none()), "no core belongs to a device");
}
