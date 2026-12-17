//! Devices: placed, turned, renamed and given texts on one store, they read the same on the other after the sync.

use super::rig::{Rig, PAGE};
use kxmodel::edit::{Edit, Splice, Store, Turn};
use kxmodel::{Class, ElementId, Field, FieldKind, Placement, PlacementId, SheetId, P};
use kxsdk::api::sync::SyncStore;

/// A point in the free right part of the frame.
fn spot<S: SyncStore, T: SyncStore>(r: &mut Rig<S, T>, dx: f64, dy: f64) -> P {
    let sheet = r.sheet(PAGE);
    let f = Store::sheet(&r.a, sheet).unwrap().header.frame;
    [(f[0] + f[2] * 0.7 / 10.0).round() * 10.0 + dx, (f[1] + f[3] * 0.5 / 10.0).round() * 10.0 + dy]
}

/// The first device of the sheet of that class that has a placement.
fn device_of<S: SyncStore, T: SyncStore>(r: &Rig<S, T>, sheet: SheetId, class: Class) -> Placement {
    Store::sheet(&r.a, sheet).unwrap().devices.iter().find(|d| d.class == class && d.placement.is_some()).unwrap_or_else(|| panic!("a device of class {class:?}")).clone()
}

/// Places a device of the symbol of `like` at `at`, laid on top, with the next free tag; gives its first element.
fn place_like<S: SyncStore, T: SyncStore>(r: &mut Rig<S, T>, sheet: SheetId, like: &Placement, at: P, tag: Option<&str>, turn: Vec<Turn>) -> ElementId {
    let symbol = r.symbol(&like.symbol_name);
    let new = r.step(Edit::Place { sheet, symbol, at, tag: tag.map(str::to_string), turn, splice: Splice::Lay });
    Store::sheet(&r.a, sheet).unwrap().devices.iter().find(|d| new.contains(&d.id)).expect("the new device").id
}

fn placed_devices<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let sheet = r.sheet(PAGE);
    let q = device_of(&r, sheet, Class::Protection);
    let motor = device_of(&r, sheet, Class::Field(FieldKind::Motor));
    let terminal = device_of(&r, sheet, Class::Terminal);
    // the next free tag, one of its own, one turned
    let at = spot(&mut r, 0.0, 0.0);
    place_like(&mut r, sheet, &q, at, None, vec![]);
    let at = spot(&mut r, 60.0, 0.0);
    place_like(&mut r, sheet, &q, at, Some("-9Q7"), vec![]);
    let at = spot(&mut r, 120.0, 0.0);
    place_like(&mut r, sheet, &motor, at, None, Turn::pose(1, true));
    // terminals that number on
    let at = spot(&mut r, 0.0, 80.0);
    place_like(&mut r, sheet, &terminal, at, None, vec![]);
    let at = spot(&mut r, 20.0, 80.0);
    place_like(&mut r, sheet, &terminal, at, None, vec![]);
    let report = r.sync();
    assert_eq!(report.counts.created, 5, "{:?}", report.counts);
    assert_eq!(report.touched.len(), 1);
    assert_eq!(report.counts.recreated, 0);
}

#[test]
fn placed_devices_are_placed_in_the_ewf_original() {
    placed_devices(Rig::up("place-up"));
}

#[test]
fn placed_devices_are_placed_in_the_kloxy_copy() {
    placed_devices(Rig::down("place-down"));
}

/// Article, pin names, other texts, numbered texts and the tag of devices of the sample change.
fn device_texts<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let sheet = r.sheet(PAGE);
    let q = device_of(&r, sheet, Class::Protection);
    let motor = device_of(&r, sheet, Class::Field(FieldKind::Motor));
    r.step(Edit::SetArticle { sheet, device: q.id, article: " 3RV2011-1AA10 ".into() });
    r.step(Edit::SetPinName { sheet, pin: q.pins[0].id, name: "13".into() });
    r.step(Edit::SetPinName { sheet, pin: q.pins[3].id, name: "A2/long".into() });
    r.step(Edit::SetDeviceText { sheet, device: motor.id, field: Field::Place, text: "Dach".into() });
    r.step(Edit::SetDeviceText { sheet, device: q.id, field: Field::Text(1), text: "Gerät A".into() });
    r.step(Edit::SetNumberedText { sheet, device: q.id, number: 2, text: "Mitte".into() });
    r.step(Edit::SetNumberedText { sheet, device: q.id, number: 4, text: "Schrank 2".into() });
    r.step(Edit::SetTag { sheet, device: motor.id, tag: "-102M9".into() });
    let report = r.sync();
    assert!(report.counts.texts >= 6, "{:?}", report.counts);
    assert_eq!(report.touched.len(), 1);
    // and back: the numbered text emptied, the article taken away
    r.step(Edit::SetNumberedText { sheet, device: q.id, number: 4, text: String::new() });
    r.step(Edit::SetArticle { sheet, device: q.id, article: String::new() });
    r.sync();
}

#[test]
fn texts_of_devices_change_in_the_ewf_original() {
    device_texts(Rig::up("texts-up"));
}

#[test]
fn texts_of_devices_change_in_the_kloxy_copy() {
    device_texts(Rig::down("texts-down"));
}

/// A device that has views on other sheets is renamed: the views show the new tag on every sheet.
fn renamed_device<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let devs = r.a.devices();
    let pages_of = |d: &kxmodel::Device| d.placements.iter().filter_map(|p| devs.placement(*p)).map(|x| x.page).collect::<std::collections::BTreeSet<i64>>();
    let dev = devs.devices().iter().find(|d| pages_of(d).len() > 1 && !d.tag.is_empty()).expect("a device with views on two sheets").clone();
    let page = *pages_of(&dev).first().unwrap();
    let sheet = r.sheet(page);
    let view = Store::sheet(&r.a, sheet).unwrap().devices.iter().find(|d| d.placement.is_some_and(|p| dev.placements.contains(&p))).unwrap().id;
    r.step(Edit::RenameDevice { sheet, device: view, tag: "-q99".into() });
    let report = r.sync();
    assert!(report.counts.texts >= 1);
    assert_eq!(r.t.devices().by_tag("Q99").map(|d| d.placements.len()), Some(dev.placements.len()), "every view follows");
}

#[test]
fn a_renamed_device_is_renamed_on_every_sheet_of_the_ewf_original() {
    renamed_device(Rig::up("rename-up"));
}

#[test]
fn a_renamed_device_is_renamed_on_every_sheet_of_the_kloxy_copy() {
    renamed_device(Rig::down("rename-down"));
}

/// Devices of the sample are turned and mirrored.
fn turned_devices<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let sheet = r.sheet(PAGE);
    let q = device_of(&r, sheet, Class::Protection);
    let motor = device_of(&r, sheet, Class::Field(FieldKind::Motor));
    r.step(Edit::Turn { sheet, ids: vec![q.id], turn: Turn::Left });
    r.step(Edit::Turn { sheet, ids: vec![motor.id], turn: Turn::MirrorX });
    r.step(Edit::Turn { sheet, ids: vec![motor.id], turn: Turn::Right });
    let report = r.sync();
    assert!(report.counts.turned >= 2, "{:?}", report.counts);
    assert_eq!(report.counts.recreated, 0);
}

#[test]
fn turned_devices_are_turned_in_the_ewf_original() {
    turned_devices(Rig::up("turn-up"));
}

#[test]
fn turned_devices_are_turned_in_the_kloxy_copy() {
    turned_devices(Rig::down("turn-down"));
}

/// A device placed on a wire cuts it: the wire is shorter, its second piece is new.
fn cut_wire<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let sheet = r.sheet(PAGE);
    let q = device_of(&r, sheet, Class::Protection);
    // where the pins of the device lie, by placing it once and taking it away again
    let at = spot(&mut r, 0.0, 0.0);
    let id = place_like(&mut r, sheet, &q, at, None, vec![]);
    let dev = Store::sheet(&r.a, sheet).unwrap().device_of(id).unwrap().clone();
    let (p, q2) = (dev.pins[0].at, dev.pins[1].at);
    r.step(Edit::Delete { sheet, ids: vec![id] });
    let len = ((q2[0] - p[0]).powi(2) + (q2[1] - p[1]).powi(2)).sqrt();
    let u = [(q2[0] - p[0]) / len * 20.0, (q2[1] - p[1]) / len * 20.0];
    r.step(Edit::AddWire { sheet, from: [p[0] - u[0], p[1] - u[1]], to: [q2[0] + u[0], q2[1] + u[1]], stroke: None });
    r.sync();
    let wires = Store::sheet(&r.a, sheet).unwrap().wires.len();
    let symbol = r.symbol(&q.symbol_name);
    r.step(Edit::Place { sheet, symbol, at, tag: None, turn: vec![], splice: Splice::default() });
    assert_eq!(Store::sheet(&r.a, sheet).unwrap().wires.len(), wires + 1, "the wire is cut in two");
    let report = r.sync();
    assert_eq!(report.counts.created, 2, "the device and the second piece: {:?}", report.counts);
}

#[test]
fn a_device_placed_on_a_wire_cuts_it_in_the_ewf_original() {
    cut_wire(Rig::up("cut-up"));
}

#[test]
fn a_device_placed_on_a_wire_cuts_it_in_the_kloxy_copy() {
    cut_wire(Rig::down("cut-down"));
}

/// A loose terminal is made a view of a strip.
fn linked_terminal<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let sheet = r.sheet(101);
    let devs = r.a.devices();
    let strip = devs.by_tag("101X1").expect("strip 101X1").id;
    let loose = devs.placements().iter().find(|p| p.page == 101 && p.role == kxmodel::Role::Part && devs.device_of(p.id).is_none()).expect("a loose terminal").id;
    let view = Store::sheet(&r.a, sheet).unwrap().devices.iter().find(|d| d.placement == Some(loose)).unwrap().id;
    r.step(Edit::Link { sheet, view, to: kxmodel::TagId::Device(strip) });
    let report = r.sync();
    assert_eq!(report.counts.linked, 1, "{:?}", report.counts);
    assert_eq!(report.touched.len(), 1);
}

#[test]
fn a_terminal_joined_to_a_strip_is_joined_in_the_ewf_original() {
    linked_terminal(Rig::up("link-up"));
}

#[test]
fn a_terminal_joined_to_a_strip_is_joined_in_the_kloxy_copy() {
    linked_terminal(Rig::down("link-down"));
}

/// Devices drawn larger and smaller read the same on the other store after the sync, also back at their plain size.
fn scaled_devices<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let sheet = r.sheet(PAGE);
    let devices: Vec<Placement> = Store::sheet(&r.a, sheet).unwrap().devices.iter().filter(|d| d.pins.len() > 1 && d.placement.is_some()).cloned().collect();
    let mut done = Vec::new();
    for (device, percent) in devices.iter().zip([150, 200, 150, 200, 150, 200, 150, 200].into_iter().cycle()) {
        if done.len() == 2 {
            break;
        }
        if r.try_step(&Edit::Scale { sheet, device: device.symbol, percent }) {
            done.push(device.clone());
        }
    }
    assert_eq!(done.len(), 2, "two devices of the sheet can be scaled");
    let report = r.sync();
    assert_eq!(report.touched.len(), 1);
    // one of them back at its plain size
    let again = Store::sheet(&r.a, sheet).unwrap().devices.iter().find(|d| d.placement == done[0].placement).unwrap().symbol;
    r.step(Edit::Scale { sheet, device: again, percent: 100 });
    r.sync();
}

#[test]
fn scaled_devices_are_scaled_in_the_ewf_original() {
    scaled_devices(Rig::up("scale-up"));
}

#[test]
fn scaled_devices_are_scaled_in_the_kloxy_copy() {
    scaled_devices(Rig::down("scale-down"));
}

/// A device is drawn with another symbol of its kind, redrawn where it stands or swapped for it.
fn redrawn_device<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>, swap: bool) {
    let sheet = r.sheet(101);
    let devs = r.a.devices();
    let mains: Vec<PlacementId> = devs.placements().iter().filter(|p| p.page == 101 && p.class != Class::Break).map(|p| p.id).collect();
    let devices: Vec<_> = Store::sheet(&r.a, sheet).unwrap().devices.iter().filter(|d| d.placement.is_some_and(|p| mains.contains(&p))).cloned().collect();
    let mut changed = false;
    'search: for device in devices {
        for name in r.symbol_names().into_iter().filter(|n| *n != device.symbol_name) {
            let symbol = r.symbol(&name);
            let edit = if swap { Edit::Swap { sheet, device: device.id, symbol } } else { Edit::Redraw { sheet, device: device.id, symbol } };
            if r.try_step(&edit) {
                changed = true;
                break 'search;
            }
        }
    }
    assert!(changed, "another symbol of the project fits a device of the sheet");
    let report = r.sync();
    assert_eq!(report.touched.len(), 1);
    assert!(report.counts.restyled + report.counts.recreated + report.counts.created >= 1, "{:?}", report.counts);
}

#[test]
fn a_redrawn_device_is_redrawn_in_the_ewf_original() {
    redrawn_device(Rig::up("redraw-up"), false);
}

#[test]
fn a_redrawn_device_is_redrawn_in_the_kloxy_copy() {
    redrawn_device(Rig::down("redraw-down"), false);
}

#[test]
fn a_swapped_device_is_swapped_in_the_ewf_original() {
    redrawn_device(Rig::up("swap-up"), true);
}

#[test]
fn a_swapped_device_is_swapped_in_the_kloxy_copy() {
    redrawn_device(Rig::down("swap-down"), true);
}
