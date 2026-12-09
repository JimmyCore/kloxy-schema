use super::*;
use kxmodel::{Class, Device, DeviceId, Devices, PlacementId, PlacementInfo, Role};

fn dev(id: i64, tag: &str, class: Class) -> Device {
    Device { id: DeviceId::from_i64(id), tag: tag.into(), class, plant: String::new(), place: String::new(), placements: vec![] }
}

fn view(id: i64, device: Option<i64>, class: Class, role: Role, master: Option<i64>, page: i64, pins: &[&str]) -> PlacementInfo {
    PlacementInfo {
        id: PlacementId::from_i64(id),
        device: device.map(DeviceId::from_i64),
        page,
        location: format!("{page}.1"),
        class,
        role,
        letter: String::new(),
        symbol: String::new(),
        name: String::new(),
        article: String::new(),
        pins: pins.iter().map(|s| s.to_string()).collect(),
        master: master.map(PlacementId::from_i64),
        partner: None,
        slots: vec![],
        texts: vec![],
        card: None,
        terminal: None,
        cable: None,
        channel: None,
    }
}

fn p(n: i64) -> PlacementId {
    PlacementId::from_i64(n)
}

/// Heat pump: supply on sheet 102 (main symbol), fault contact 11/14 on sheet 105 as a view of its own.
fn heat_pump() -> Devices {
    Devices::new(
        vec![dev(1, "WP1", Class::Equipment)],
        vec![view(10, Some(1), Class::Equipment, Role::Main, None, 102, &["L", "N", "PE"]), view(20, Some(1), Class::Equipment, Role::Linked, Some(10), 105, &["11", "14"])],
    )
}

#[test]
fn a_device_shown_in_parts_on_two_sheets_has_all_their_connections() {
    let d = heat_pump();
    let names: Vec<(String, Vec<PlacementId>)> = connections(&d, DeviceId::from_i64(1)).into_iter().map(|s| (s.name, s.views)).collect();
    assert_eq!(names, vec![("L".into(), vec![p(10)]), ("N".into(), vec![p(10)]), ("PE".into(), vec![p(10)]), ("11".into(), vec![p(20)]), ("14".into(), vec![p(20)])]);
    assert!(findings(&d).is_empty(), "{:?}", findings(&d));
}

#[test]
fn a_connection_drawn_on_two_views_is_a_finding() {
    let d = Devices::new(
        vec![dev(1, "WP1", Class::Equipment)],
        vec![view(10, Some(1), Class::Equipment, Role::Main, None, 102, &["L", "N", "11"]), view(20, Some(1), Class::Equipment, Role::Linked, Some(10), 105, &["11", "14"])],
    );
    assert_eq!(findings(&d), vec![DeviceFinding::ShownTwice { device: DeviceId::from_i64(1), name: "11".into(), views: vec![p(10), p(20)] }]);
}

#[test]
fn further_terminals_of_a_strip_count_for_the_strip_and_a_part_without_main_is_loose() {
    let d = Devices::new(
        vec![dev(1, "X1", Class::Terminal)],
        vec![
            view(1, Some(1), Class::Terminal, Role::Main, None, 101, &["1"]),
            view(2, None, Class::Terminal, Role::Part, Some(1), 101, &["2"]),
            view(3, None, Class::Terminal, Role::Part, Some(1), 103, &["1"]),
            view(4, None, Class::Terminal, Role::Part, None, 101, &["3"]),
        ],
    );
    let names: Vec<String> = connections(&d, DeviceId::from_i64(1)).into_iter().map(|s| s.name).collect();
    assert_eq!(names, vec!["1", "2"]);
    assert_eq!(findings(&d), vec![DeviceFinding::ShownTwice { device: DeviceId::from_i64(1), name: "1".into(), views: vec![p(1), p(3)] }, DeviceFinding::Loose { view: p(4) }]);
}

#[test]
fn page_references_and_unnamed_pins_are_no_connections() {
    let d = Devices::new(
        vec![dev(1, "R2", Class::Field(kxmodel::FieldKind::Sensor))],
        vec![view(1, Some(1), Class::Field(kxmodel::FieldKind::Sensor), Role::Main, None, 104, &["", ""]), view(2, None, Class::Break, Role::LinkedPart, None, 104, &["L1"])],
    );
    assert!(connections(&d, DeviceId::from_i64(1)).is_empty());
    assert!(findings(&d).is_empty(), "a page reference without main is no loose device view");
}

#[test]
fn sample_project_strips_and_their_loose_terminals() {
    let (_b, s) = crate::testutil::open_sample("devices-sample");
    let devs = s.devices();
    let x2 = devs.by_tag("102X2").expect("strip 102X2 in the sample");
    let names: Vec<String> = connections(&devs, x2.id).into_iter().map(|s| s.name).collect();
    assert_eq!(names, (1..=12).map(|n| n.to_string()).collect::<Vec<_>>(), "all terminals of 102X2 belong to the strip");
    let loose: Vec<i64> = findings(&devs)
        .into_iter()
        .map(|f| match f {
            DeviceFinding::Loose { view } => view.as_i64(),
            other => panic!("unexpected finding on the sample project: {other:?}"),
        })
        .collect();
    // the strip 101X1 of the feed was written without the reference of its further terminals to the first
    assert_eq!(loose, vec![2, 3, 4, 5]);
}
