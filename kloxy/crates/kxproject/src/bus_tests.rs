//! Buses: the limits of a bus kind are findings, and addresses are given by rule.

use super::*;
use crate::{Port, Station};
use kxcatalog::Catalog;
use kxcatalog::{DeviceProfile, Meta};

fn add(p: &mut Project, o: Object) -> ObjectId {
    p.apply(&Edit::Add(o)).unwrap().new.unwrap()
}

/// A station with the ports of a ventilation plant, and its three segments.
fn plant() -> (Project, Id<BusSegment>, Id<BusSegment>, Id<BusSegment>) {
    let mut p = Project::new();
    let ports = vec![Port { name: "COM1".into(), medium: PortMedium::Rs485 }, Port { name: "MP1".into(), medium: PortMedium::MpBus }, Port { name: "MB1".into(), medium: PortMedium::MBus }];
    let ObjectId::Station(st) = add(&mut p, Object::Station(Station { tag: "-A1".into(), ports, ..Station::default() })) else { panic!() };
    let seg = |p: &mut Project, name: &str, kind: BusKind, port: &str, terminated: bool| {
        let ObjectId::BusSegment(s) = add(
            p,
            Object::BusSegment(BusSegment { name: name.into(), kind, master_station: Some(st), port: port.into(), terminated_first: terminated, terminated_last: terminated, ..BusSegment::default() }),
        ) else {
            panic!()
        };
        s
    };
    let modbus = seg(&mut p, "Modbus Lüftung", BusKind::ModbusRtu, "COM1", true);
    let mp = seg(&mut p, "MP-Bus Klappen", BusKind::MpBus, "MP1", false);
    let mbus = seg(&mut p, "M-Bus Zähler", BusKind::MBus, "MB1", false);
    (p, modbus, mp, mbus)
}

fn device(p: &mut Project, segment: Id<BusSegment>, name: &str, address: &str, position: u32) -> ObjectId {
    add(p, Object::BusDevice(BusDevice { name: name.into(), segment: Some(segment), address: address.into(), position, ..BusDevice::default() }))
}

fn catalog() -> Catalog {
    let mut c = Catalog::open(std::path::Path::new("no such catalog folder"));
    c.profiles = vec![
        DeviceProfile { meta: Meta::new("prof.damper"), name: "Klappe".into(), bus: "mp-bus".into(), values: vec![], supply_ma: 60, note: String::new() },
        DeviceProfile { meta: Meta::new("prof.fu"), name: "FU".into(), bus: "m-bus".into(), values: vec![], supply_ma: 0, note: String::new() },
    ];
    c
}

fn problems(p: &Project, rules: &BusRules) -> Vec<(BusProblem, String)> {
    p.bus_check(&catalog(), rules).into_iter().map(|f| (f.problem, p.label(f.object))).collect()
}

#[test]
fn a_clean_ventilation_plant_has_no_findings() {
    let (mut p, modbus, mp, mbus) = plant();
    device(&mut p, modbus, "FU Zuluft", "1", 1);
    device(&mut p, modbus, "FU Abluft", "2", 2);
    for n in 1..=8 {
        device(&mut p, mp, &format!("Klappe {n}"), &n.to_string(), n);
    }
    device(&mut p, mbus, "Wärmezähler", "5", 1);
    assert_eq!(problems(&p, &BusRules::default()), vec![]);
}

#[test]
fn a_ninth_mp_bus_device_a_duplicate_modbus_address_and_a_missing_termination_are_findings() {
    let (mut p, modbus, mp, _) = plant();
    device(&mut p, modbus, "FU Zuluft", "1", 1);
    device(&mut p, modbus, "FU Abluft", "1", 2);
    for n in 1..=9 {
        device(&mut p, mp, &format!("Klappe {n}"), &n.min(8).to_string(), n);
    }
    let mut seg = p.objects().bus_segments.get(modbus).unwrap().clone();
    seg.terminated_last = false;
    p.apply(&Edit::Set(ObjectId::BusSegment(modbus), Object::BusSegment(seg))).unwrap();

    let found: Vec<BusProblem> = problems(&p, &BusRules::default()).into_iter().map(|f| f.0).collect();
    assert!(found.contains(&BusProblem::TooManyDevices), "{found:?}");
    assert!(found.contains(&BusProblem::DuplicateAddress), "{found:?}");
    assert!(found.contains(&BusProblem::NotTerminated), "{found:?}");
    // the ninth device and the eighth have address 8: that is a duplicate as well
    assert_eq!(found.iter().filter(|f| **f == BusProblem::DuplicateAddress).count(), 2);
}

#[test]
fn addresses_are_checked_by_the_form_of_the_kind() {
    let r = BusRules::default();
    assert!(address_ok(BusKind::ModbusRtu, "247", &r.of(BusKind::ModbusRtu)).is_ok());
    assert!(address_ok(BusKind::ModbusRtu, "248", &r.of(BusKind::ModbusRtu)).unwrap_err().contains("zwischen 1 und 247"));
    assert!(address_ok(BusKind::ModbusRtu, "x", &r.of(BusKind::ModbusRtu)).is_err());
    assert!(address_ok(BusKind::Knx, "1.1.5", &r.of(BusKind::Knx)).is_ok());
    assert!(address_ok(BusKind::Knx, "16.1.5", &r.of(BusKind::Knx)).is_err());
    assert!(address_ok(BusKind::Knx, "1.5", &r.of(BusKind::Knx)).is_err());
    assert!(address_ok(BusKind::ModbusTcp, "192.168.10.20", &r.of(BusKind::ModbusTcp)).is_ok());
    assert!(address_ok(BusKind::ModbusTcp, "192.168.10.300", &r.of(BusKind::ModbusTcp)).is_err());
    assert_eq!(in_subnet("192.168.10.20", "192.168.10.0/24"), Some(true));
    assert_eq!(in_subnet("192.168.11.20", "192.168.10.0/24"), Some(false));
}

#[test]
fn length_supply_master_port_and_profile_are_checked() {
    let (mut p, modbus, mp, _) = plant();
    let mut seg = p.objects().bus_segments.get(mp).unwrap().clone();
    seg.length_m = Some(900.0);
    p.apply(&Edit::Set(ObjectId::BusSegment(mp), Object::BusSegment(seg))).unwrap();
    // a segment on a port the station does not have
    let mut other = p.objects().bus_segments.get(modbus).unwrap().clone();
    other.port = "COM9".into();
    p.apply(&Edit::Set(ObjectId::BusSegment(modbus), Object::BusSegment(other))).unwrap();
    let d = device(&mut p, mp, "Klappe", "1", 1);
    let ObjectId::BusDevice(did) = d else { panic!() };
    let mut dev = p.objects().bus_devices.get(did).unwrap().clone();
    dev.profile = "prof.fu".into();
    p.apply(&Edit::Set(d, Object::BusDevice(dev))).unwrap();

    // two dampers of 60 mA on a supply of 100 mA
    for name in ["Klappe 2", "Klappe 3"] {
        let d = device(&mut p, mp, name, "2", 2);
        let ObjectId::BusDevice(did) = d else { panic!() };
        let mut dev = p.objects().bus_devices.get(did).unwrap().clone();
        dev.profile = "prof.damper".into();
        p.apply(&Edit::Set(d, Object::BusDevice(dev))).unwrap();
    }
    let mut rules = BusRules::default();
    rules.0.get_mut("mp-bus").unwrap().supply_ma = 100;
    let found: Vec<BusProblem> = problems(&p, &rules).into_iter().map(|f| f.0).collect();
    assert!(found.contains(&BusProblem::SupplyOverloaded), "{found:?}");
    assert!(found.contains(&BusProblem::TooLong), "{found:?}");
    assert!(found.contains(&BusProblem::NoPort), "{found:?}");
    assert!(found.contains(&BusProblem::WrongProfile), "{found:?}");
}

#[test]
fn addresses_and_places_are_given_by_rule_and_what_is_set_stays() {
    let (mut p, modbus, ..) = plant();
    let a = device(&mut p, modbus, "FU 1", "", 0);
    let b = device(&mut p, modbus, "FU 2", "1", 1);
    let c = device(&mut p, modbus, "FU 3", "", 0);
    let deltas = p.bus_assign(modbus, &BusRules::default()).unwrap();
    assert_eq!(deltas.len(), 2, "only the two without address are changed");
    let get = |o: ObjectId| {
        let ObjectId::BusDevice(i) = o else { panic!() };
        let d = p.objects().bus_devices.get(i).unwrap();
        (d.address.clone(), d.position)
    };
    assert_eq!(get(b), ("1".to_string(), 1), "what the planner set stays");
    assert_eq!(get(a), ("2".to_string(), 2));
    assert_eq!(get(c), ("3".to_string(), 3));
    assert!(p.bus_assign(modbus, &BusRules::default()).unwrap().is_empty(), "the second run changes nothing");
    assert!(p.bus_check(&catalog(), &BusRules::default()).iter().all(|f| f.problem != BusProblem::NoAddress));
}

#[test]
fn the_bus_is_full_when_no_address_is_left() {
    let (mut p, _, mp, _) = plant();
    for n in 1..=8 {
        device(&mut p, mp, &format!("Klappe {n}"), &n.to_string(), n);
    }
    device(&mut p, mp, "Klappe 9", "", 0);
    assert!(p.bus_assign(mp, &BusRules::default()).unwrap_err().contains("keine Adresse mehr frei"));
}

#[test]
fn the_address_and_value_lists_follow_the_line_and_the_profile() {
    let (mut p, modbus, mp, _) = plant();
    device(&mut p, modbus, "FU Abluft", "2", 2);
    device(&mut p, modbus, "FU Zuluft", "1", 1);
    device(&mut p, mp, "Klappe", "1", 1);
    let free = add(&mut p, Object::BusDevice(BusDevice { name: "Lose".into(), ..BusDevice::default() }));
    assert!(matches!(free, ObjectId::BusDevice(_)));

    let rows = p.address_list();
    let names: Vec<(&str, &str)> = rows.iter().map(|r| (r.segment.as_str(), r.device.as_str())).collect();
    assert_eq!(names, [("MP-Bus Klappen", "Klappe"), ("Modbus Lüftung", "FU Zuluft"), ("Modbus Lüftung", "FU Abluft"), ("", "Lose")]);
    assert_eq!(rows[1].kind, "Modbus RTU");

    let mut cat = Catalog::open(std::path::Path::new("no such catalog folder"));
    let value = |key: &str, register: &str| kxcatalog::ProfileValue {
        key: key.into(),
        function: kxcatalog::Function::R,
        text: key.into(),
        address: register.into(),
        data_type: "uint16".into(),
        scale: String::new(),
    };
    cat.profiles = vec![DeviceProfile {
        meta: Meta::new("prof.fu"),
        name: "FU".into(),
        bus: "modbus-rtu".into(),
        values: vec![value("speed", "30002"), value("run", "30001")],
        supply_ma: 0,
        note: String::new(),
    }];
    let ObjectId::BusDevice(first) = p.objects().bus_devices.iter().find(|(_, d)| d.name == "FU Zuluft").map(|(i, _)| ObjectId::BusDevice(i)).unwrap() else { panic!() };
    let mut d = p.objects().bus_devices.get(first).unwrap().clone();
    d.profile = "prof.fu".into();
    p.apply(&Edit::Set(ObjectId::BusDevice(first), Object::BusDevice(d))).unwrap();
    let values = p.value_list(&cat, Some(BusKind::ModbusRtu));
    assert_eq!(values.iter().map(|v| (v.address.as_str(), v.register.as_str())).collect::<Vec<_>>(), [("1", "30001"), ("1", "30002")], "by device address, then register");
    assert!(p.value_list(&cat, Some(BusKind::MpBus)).is_empty());
}
