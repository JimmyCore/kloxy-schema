use super::*;
use kxmodel::{Class, Device, DeviceId, Devices, PlacementId, PlacementInfo, Role, TagId};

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
        vec![],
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
        vec![],
        vec![view(10, Some(1), Class::Equipment, Role::Main, None, 102, &["L", "N", "11"]), view(20, Some(1), Class::Equipment, Role::Linked, Some(10), 105, &["11", "14"])],
    );
    assert_eq!(findings(&d), vec![DeviceFinding::ShownTwice { device: DeviceId::from_i64(1), name: "11".into(), views: vec![p(10), p(20)] }]);
}

#[test]
fn further_terminals_of_a_strip_count_for_the_strip_and_a_part_without_main_is_loose() {
    let d = Devices::new(
        vec![dev(1, "X1", Class::Terminal)],
        vec![],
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
        vec![],
        vec![view(1, Some(1), Class::Field(kxmodel::FieldKind::Sensor), Role::Main, None, 104, &["", ""]), view(2, None, Class::Break, Role::LinkedPart, None, 104, &["L1"])],
    );
    assert!(connections(&d, DeviceId::from_i64(1)).is_empty());
    assert!(findings(&d).is_empty(), "a page reference without main is no loose device view");
}

#[test]
fn two_devices_with_one_tag_in_one_plant_and_place_are_a_finding_but_other_plants_and_references_are_not() {
    let in_plant = |id: i64, tag: &str, plant: &str| Device { plant: plant.into(), ..dev(id, tag, Class::Coil) };
    let d = Devices::new(
        vec![in_plant(1, "K1", "L01"), in_plant(2, "-k1", "L01"), in_plant(3, "K1", "L02"), in_plant(4, "K2", "L01"), in_plant(5, "K2", "L01")],
        vec![],
        vec![
            view(10, Some(1), Class::Coil, Role::Main, None, 101, &["A1", "A2"]),
            view(20, Some(2), Class::Coil, Role::Main, None, 102, &["A1", "A2"]),
            view(30, Some(3), Class::Coil, Role::Main, None, 103, &["A1", "A2"]),
            view(40, Some(4), Class::Coil, Role::Main, None, 104, &["A1", "A2"]),
            // the second K2 is the reference to a wire that goes on elsewhere: it carries the tag of its source
            view(50, Some(5), Class::Break, Role::Linked, None, 105, &["L1"]),
        ],
    );
    assert_eq!(
        findings(&d),
        vec![DeviceFinding::TagTwice { tag: "-K1=L01".into(), tagged: vec![TagId::Device(DeviceId::from_i64(1)), TagId::Device(DeviceId::from_i64(2))], views: vec![p(10), p(20)] }]
    );
}

#[test]
fn a_cable_with_the_tag_of_a_device_is_a_tag_twice() {
    let cable = kxmodel::Cable { id: kxmodel::CableId::from_i64(7), tag: "W1".into(), plant: String::new(), place: String::new(), attrs: Default::default(), cores: vec![], placements: vec![] };
    let d = Devices::new(vec![dev(1, "W1", Class::Equipment)], vec![cable], vec![view(10, Some(1), Class::Equipment, Role::Main, None, 101, &[])]);
    assert!(matches!(findings(&d).as_slice(), [DeviceFinding::TagTwice { tagged, .. }] if tagged.len() == 2));
}

#[test]
fn a_contact_whose_coil_is_not_in_the_project_is_a_finding() {
    let d = Devices::new(
        vec![dev(1, "K1", Class::Coil)],
        vec![],
        vec![
            view(10, Some(1), Class::Coil, Role::Main, None, 101, &["A1", "A2"]),
            view(11, Some(1), Class::Coil, Role::Part, Some(10), 102, &["13", "14"]),
            view(12, None, Class::Coil, Role::Part, None, 102, &["23", "24"]),
            view(13, None, Class::Switch, Role::Part, Some(99), 103, &["31", "32"]),
        ],
    );
    let no_coil: Vec<PlacementId> = findings(&d).into_iter().filter_map(|f| if let DeviceFinding::ContactNoCoil { view } = f { Some(view) } else { None }).collect();
    assert_eq!(no_coil, vec![p(12), p(13)], "a contact on its coil is fine; one without a master and one with a master that is gone are not");
}

fn channel(id: i64, class: Class, role: Role, master: Option<i64>, card: Option<i64>, address: &str) -> PlacementInfo {
    let channel = (!address.is_empty()).then(|| kxmodel::ChannelAttrs { address: Some(kxmodel::Known::stored(address.to_string())), ..Default::default() });
    PlacementInfo { card: card.map(PlacementId::from_i64), channel, ..view(id, None, class, role, master, 103, &["E0"]) }
}

#[test]
fn a_channel_taken_by_two_boxes_or_by_two_rows_of_one_address_is_a_finding() {
    let d = Devices::new(
        vec![],
        vec![],
        vec![
            view(1, None, Class::PlcModule, Role::Main, None, 103, &[]),
            channel(2, Class::PlcModule, Role::LinkedPart, None, Some(1), "AS1.Slot3.DI00"),
            channel(3, Class::PlcModule, Role::LinkedPart, None, Some(1), "AS1.Slot3.DI01"),
            channel(4, Class::PlcModule, Role::LinkedPart, None, Some(1), "as1.slot3.di01"),
            channel(5, Class::PlcChannel, Role::Linked, Some(2), None, "AS1.Slot3.DI00"),
            channel(6, Class::PlcChannel, Role::Linked, Some(2), None, "AS1.Slot3.DI00"),
            channel(7, Class::PlcChannel, Role::Linked, Some(3), None, "AS1.Slot3.DI01"),
        ],
    );
    assert_eq!(
        findings(&d).into_iter().filter(|f| matches!(f, DeviceFinding::ChannelTwice { .. })).collect::<Vec<_>>(),
        vec![
            DeviceFinding::ChannelTwice { address: "AS1.Slot3.DI00".into(), views: vec![p(2), p(5), p(6)] },
            DeviceFinding::ChannelTwice { address: "AS1.Slot3.DI01".into(), views: vec![p(3), p(4)] },
        ]
    );
}

#[test]
fn a_pin_name_twice_on_one_symbol_is_shown_twice_but_not_on_terminals_and_cores() {
    let d = Devices::new(
        vec![dev(1, "Q1", Class::Protection), dev(2, "X1", Class::Terminal)],
        vec![],
        vec![view(10, Some(1), Class::Protection, Role::Main, None, 101, &["1", "2", "2", " "]), view(20, Some(2), Class::Terminal, Role::Main, None, 101, &["1", "1"])],
    );
    assert_eq!(findings(&d), vec![DeviceFinding::ShownTwice { device: DeviceId::from_i64(1), name: "2".into(), views: vec![p(10), p(10)] }]);
}

#[test]
fn a_tag_typed_at_the_view_carrying_the_device_renames_it() {
    let d = heat_pump();
    assert!(tag_renames_device(&d, p(10)), "the supply carries -WP1");
    assert!(!tag_renames_device(&d, p(20)), "a view of the main symbol is given to another device");
    let single = Devices::new(vec![dev(1, "K1", Class::Coil)], vec![], vec![view(1, Some(1), Class::Coil, Role::Main, None, 102, &["A1", "A2"])]);
    assert!(!tag_renames_device(&single, p(1)), "a device with one view is simply retagged");
    assert!(!tag_renames_device(&single, p(9)));
}

#[test]
fn a_loose_terminal_is_offered_the_strip_on_its_sheet_first() {
    let d = Devices::new(
        vec![dev(1, "X1", Class::Terminal), dev(2, "X2", Class::Terminal), dev(3, "K1", Class::Coil)],
        vec![],
        vec![
            view(1, Some(1), Class::Terminal, Role::Main, None, 103, &["1"]),
            view(2, Some(2), Class::Terminal, Role::Main, None, 101, &["1"]),
            view(3, Some(3), Class::Coil, Role::Main, None, 101, &["A1", "A2"]),
            view(9, None, Class::Terminal, Role::Part, None, 101, &["2"]),
            view(10, None, Class::Switch, Role::Linked, None, 101, &["13", "14"]),
        ],
    );
    let ids = |v: Vec<TagId>| {
        v.into_iter()
            .map(|d| match d {
                TagId::Device(d) => d.as_i64(),
                TagId::Cable(c) => panic!("no cable in this register: {c}"),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(link_candidates(&d, p(9))), vec![2, 1], "only strips, the one on the same sheet first");
    assert_eq!(ids(link_candidates(&d, p(10)))[0], 3, "a contact goes to a coil first");
    assert!(link_candidates(&d, p(1)).is_empty(), "a main symbol is not linked");
}
