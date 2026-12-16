//! The engineering model beside the schematic: aggregates, stations, bus segments and devices, networks, consumers and
//! field cables are objects of the project with ids, kept valid by its rules and saved with it.

use super::fixture::*;
use kxproject::*;

/// A ventilation plant with a Modbus converter and an MP-Bus damper drive on one station.
struct Model {
    s: Sample,
    pump: Id<Aggregate>,
    station: Id<Station>,
    modbus: Id<BusSegment>,
    converter: Id<BusDevice>,
    damper: Id<BusDevice>,
    network: Id<Network>,
    consumer: Id<Consumer>,
    cable: Id<FieldCable>,
    point: Id<DataPoint>,
}

fn aggregate(i: ObjectId) -> Option<Id<Aggregate>> {
    matches!(i, ObjectId::Aggregate(_)).then(|| Id::from_u32(i.number()))
}
fn station(i: ObjectId) -> Option<Id<Station>> {
    matches!(i, ObjectId::Station(_)).then(|| Id::from_u32(i.number()))
}
fn segment(i: ObjectId) -> Option<Id<BusSegment>> {
    matches!(i, ObjectId::BusSegment(_)).then(|| Id::from_u32(i.number()))
}
fn bus_device(i: ObjectId) -> Option<Id<BusDevice>> {
    matches!(i, ObjectId::BusDevice(_)).then(|| Id::from_u32(i.number()))
}
fn network(i: ObjectId) -> Option<Id<Network>> {
    matches!(i, ObjectId::Network(_)).then(|| Id::from_u32(i.number()))
}
fn consumer(i: ObjectId) -> Option<Id<Consumer>> {
    matches!(i, ObjectId::Consumer(_)).then(|| Id::from_u32(i.number()))
}
fn field_cable(i: ObjectId) -> Option<Id<FieldCable>> {
    matches!(i, ObjectId::FieldCable(_)).then(|| Id::from_u32(i.number()))
}
fn point(i: ObjectId) -> Option<Id<DataPoint>> {
    matches!(i, ObjectId::DataPoint(_)).then(|| Id::from_u32(i.number()))
}

fn model() -> Model {
    let mut s = sample();
    let station = add(
        &mut s.p,
        Object::Station(Station {
            cabinet: Some(s.cabinet),
            tag: "-A1".into(),
            family: "saia.pcd3".into(),
            head: "PCD3.M5560".into(),
            ports: vec![Port { name: "COM1".into(), medium: PortMedium::Rs485 }, Port { name: "MP1".into(), medium: PortMedium::MpBus }],
            ..Default::default()
        }),
        self::station,
    );
    let pump = add(
        &mut s.p,
        Object::Aggregate(Aggregate {
            plant: s.plant,
            code: "PU".into(),
            number: "001".into(),
            name: "Umwälzpumpe".into(),
            aggregate_type: "pump".into(),
            params: [("drive".to_string(), "fu".to_string())].into(),
            connection: Connection::Bus,
            ..Default::default()
        }),
        aggregate,
    );
    let modbus = add(
        &mut s.p,
        Object::BusSegment(BusSegment {
            name: "RS485-1".into(),
            kind: BusKind::ModbusRtu,
            master_station: Some(station),
            port: "COM1".into(),
            terminated_first: true,
            terminated_last: true,
            ..Default::default()
        }),
        segment,
    );
    let converter = add(
        &mut s.p,
        Object::BusDevice(BusDevice { name: "FU Pumpe".into(), segment: Some(modbus), position: 1, address: "3".into(), aggregate: Some(pump), profile: "abb.acs580".into(), ..Default::default() }),
        bus_device,
    );
    let mp = add(
        &mut s.p,
        Object::BusSegment(BusSegment { name: "MP1".into(), kind: BusKind::MpBus, master_station: Some(station), port: "MP1".into(), supply_on_cable: true, ..Default::default() }),
        segment,
    );
    let damper = add(&mut s.p, Object::BusDevice(BusDevice { name: "Klappe Zuluft".into(), segment: Some(mp), position: 1, address: "1".into(), ..Default::default() }), bus_device);
    let network = add(&mut s.p, Object::Network(Network { name: "Automation".into(), subnet: "192.168.10.0/24".into(), vlan: Some(10), cabinet: Some(s.cabinet), ..Default::default() }), network);
    let consumer = add(
        &mut s.p,
        Object::Consumer(Consumer { aggregate: pump, power_kw: Some(2.2), voltage: Some(Voltage { volts: 400.0, current: Current::Ac }), start: StartKind::Converter, ..Default::default() }),
        consumer,
    );
    let cable = add(
        &mut s.p,
        Object::FieldCable(FieldCable {
            number: "W1".into(),
            cable_type: "LiYCY 3x1.5".into(),
            from: CableEnd { object: Some(s.cabinet.into()), terminal: "-X1:1".into() },
            to: CableEnd { object: Some(converter.into()), terminal: "L1".into() },
            ..Default::default()
        }),
        field_cable,
    );
    let point = add(
        &mut s.p,
        Object::DataPoint(DataPoint {
            plant: s.plant,
            aggregate: "PU001".into(),
            function: PointFunction::Switch,
            number: 1,
            io: IoKind::Bus,
            device: Some(converter),
            address: "40001".into(),
            ..Default::default()
        }),
        self::point,
    );
    Model { s, pump, station, modbus, converter, damper, network, consumer, cable, point }
}

#[test]
fn the_engineering_objects_have_ids_names_and_keys() {
    let m = model();
    let p = &m.s.p;
    assert_eq!(p.label(m.pump.into()), "Aggregat «PU001 Umwälzpumpe»");
    assert_eq!(p.label(m.station.into()), "Automationsstation «-A1»");
    assert_eq!(p.label(m.modbus.into()), "Bussegment «Modbus RTU RS485-1»");
    assert_eq!(p.label(m.converter.into()), "Busgerät «3 FU Pumpe»");
    assert_eq!(p.label(m.network.into()), "Netzwerk «Automation 192.168.10.0/24»");
    assert_eq!(p.label(m.consumer.into()), "Verbraucher «2.2 kW»");
    assert_eq!(p.label(m.cable.into()), "Feldkabel «W1 LiYCY 3x1.5»");
    assert_eq!(ObjectId::from(m.pump).code(), "aggregate:1");
    assert_eq!(ObjectId::from(m.damper).code(), "bus_device:2");
    // the aggregate of a plant, once; the station of a cabinet, once
    let mut s = m.s;
    let e = refused(&mut s.p, Edit::Add(Object::Aggregate(Aggregate { plant: s.plant, code: "PU".into(), number: "001".into(), ..Default::default() })));
    assert!(e.to_string().contains("PU001"), "{e}");
    let e = refused(&mut s.p, Edit::Add(Object::Station(Station { cabinet: Some(s.cabinet), tag: "-A1".into(), ..Default::default() })));
    assert!(e.to_string().contains("-A1"), "{e}");
    // one consumer per aggregate
    let e = refused(&mut s.p, Edit::Add(Object::Consumer(Consumer { aggregate: m.pump, ..Default::default() })));
    assert!(e.to_string().contains("Verbraucher") || e.to_string().contains("aggregat"), "{e}");
}

#[test]
fn what_is_still_used_is_not_deleted_and_the_rest_goes() {
    let mut m = model();
    for (used, by) in [
        (ObjectId::from(m.pump), "Busgerät"),
        (ObjectId::from(m.station), "Bussegment"),
        (ObjectId::from(m.modbus), "Busgerät"),
        (ObjectId::from(m.converter), "Datenpunkt"),
        (ObjectId::from(m.network), ""),
    ] {
        if by.is_empty() {
            continue;
        }
        match refused(&mut m.s.p, Edit::Remove(used)) {
            EditError::InUse { .. } => {}
            e => panic!("{used:?}: {e}"),
        }
    }
    // the cable and the consumer hold nothing: they go, then the converter is still in use by the point
    ok(&mut m.s.p, Edit::Remove(m.cable.into()));
    ok(&mut m.s.p, Edit::Remove(m.consumer.into()));
    ok(&mut m.s.p, Edit::Remove(m.point.into()));
    ok(&mut m.s.p, Edit::Remove(m.converter.into()));
    ok(&mut m.s.p, Edit::Remove(m.pump.into()));
    // an id stays taken
    let again = add(&mut m.s.p, Object::Aggregate(Aggregate { plant: m.s.plant, code: "PU".into(), number: "002".into(), ..Default::default() }), aggregate);
    assert_eq!(again.as_u32(), 2);
}

#[test]
fn the_rules_of_the_engineering_objects_refuse_what_cannot_be_right() {
    let mut m = model();
    let p = &mut m.s.p;
    let e = refused(p, Edit::Add(Object::Aggregate(Aggregate { plant: m.s.plant, code: "PU".into(), ..Default::default() })));
    assert!(e.to_string().contains("Code und eine Nummer"), "{e}");
    let e = refused(
        p,
        Edit::Add(Object::Station(Station {
            tag: "-A2".into(),
            ports: vec![Port { name: "COM1".into(), ..Default::default() }, Port { name: "COM1".into(), ..Default::default() }],
            ..Default::default()
        })),
    );
    assert!(e.to_string().contains("eigenen Namen"), "{e}");
    let gateway = add(p, Object::BusDevice(BusDevice { name: "Gateway".into(), ..Default::default() }), bus_device);
    let e = refused(p, Edit::Add(Object::BusSegment(BusSegment { name: "X".into(), master_station: Some(m.station), master_gateway: Some(gateway), ..Default::default() })));
    assert!(e.to_string().contains("Station oder ein Gateway"), "{e}");
    let e = refused(p, Edit::Add(Object::BusSegment(BusSegment { name: "Y".into(), length_m: Some(-1.0), ..Default::default() })));
    assert!(e.to_string().contains("negativ"), "{e}");
    let e = refused(p, Edit::Add(Object::BusDevice(BusDevice { position: 2, ..Default::default() })));
    assert!(e.to_string().contains("Segment"), "{e}");
    let e = refused(p, Edit::Add(Object::Network(Network { name: "V".into(), vlan: Some(5000), ..Default::default() })));
    assert!(e.to_string().contains("VLAN"), "{e}");
    let e = refused(p, Edit::Add(Object::Consumer(Consumer { aggregate: Id::from_u32(99), ..Default::default() })));
    assert!(matches!(e, EditError::Dangling { .. }), "{e}");
    let e = refused(p, Edit::Set(m.consumer.into(), Object::Consumer(Consumer { aggregate: m.pump, power_kw: Some(0.0), ..Default::default() })));
    assert!(e.to_string().contains("grösser als 0"), "{e}");
    // a wired data point is no value of a bus device
    let e = refused(
        p,
        Edit::Add(Object::DataPoint(DataPoint {
            plant: m.s.plant,
            aggregate: "PU001".into(),
            function: PointFunction::Alarm,
            number: 1,
            io: IoKind::Di,
            device: Some(m.converter),
            ..Default::default()
        })),
    );
    assert!(e.to_string().contains("Buswert"), "{e}");
    let e = refused(
        p,
        Edit::Add(Object::FieldCable(FieldCable {
            number: "W9".into(),
            from: CableEnd { object: Some(m.pump.into()), terminal: "1".into() },
            to: CableEnd { object: Some(m.pump.into()), terminal: "1".into() },
            ..Default::default()
        })),
    );
    assert!(e.to_string().contains("dasselbe"), "{e}");
}

#[test]
fn the_plant_names_its_station_and_the_cabinet_its_sections() {
    let mut m = model();
    let mut plant = m.s.p.objects().plants.get(m.s.plant).unwrap().clone();
    plant.station = Some(m.station);
    ok(&mut m.s.p, Edit::Set(m.s.plant.into(), Object::Plant(plant)));
    assert!(m.s.p.uses(m.station.into()).contains(&User::Object(m.s.plant.into())));
    let mut cabinet = m.s.p.objects().cabinets.get(m.s.cabinet).unwrap().clone();
    cabinet.sections = vec!["Einspeisung".into(), "Steuerung".into()];
    ok(&mut m.s.p, Edit::Set(m.s.cabinet.into(), Object::Cabinet(cabinet)));
    let text = m.s.p.to_text();
    let back = Project::from_text(&text).expect("the model reads back");
    assert_eq!(back, m.s.p);
    assert_eq!(back.to_text(), text, "the same model gives the same bytes");
}

#[test]
fn the_whole_engineering_model_is_saved_and_read_again_unchanged() {
    let m = model();
    let dir = std::env::temp_dir().join(format!("kx-automation-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("model.kxp");
    m.s.p.save(&file).unwrap();
    let back = Project::read(&file).unwrap();
    assert_eq!(back, m.s.p);
    assert_eq!(back.objects().aggregates.get(m.pump).unwrap().params.get("drive").map(String::as_str), Some("fu"));
    assert_eq!(back.objects().data_points.get(m.point).unwrap().device, Some(m.converter));
    std::fs::remove_dir_all(&dir).ok();
}

fn model_aggregate(id: u32, anl: &str, code: &str, num: &str, name: &str) -> kxmodel::Aggregate {
    kxmodel::Aggregate { id, anl: anl.into(), code: code.into(), num: num.into(), name: name.into(), type_id: String::new(), type_seen: 0, product_id: None, params: Default::default() }
}

#[test]
fn what_a_schematic_changes_in_its_plant_model_is_written_to_the_project_and_read_back() {
    let mut s = sample();
    // two aggregates the schematic kept itself (older file): ids that are not the project's
    let legacy = vec![model_aggregate(900, "H12", "PU", "001", "Pumpe"), model_aggregate(901, "L01", "KL", "001", "Klappe")];
    assert!(s.p.aggregates_of(None).is_empty());
    let deltas = s.p.put_aggregates(None, &[], &legacy).unwrap();
    assert!(!deltas.is_empty());
    invariants::check(&s.p).unwrap();
    let before = s.p.aggregates_of(None);
    assert_eq!(before.iter().map(|a| (a.anl.as_str(), a.tag())).collect::<Vec<_>>(), [("H12", "PU001".to_string()), ("L01", "KL001".to_string())]);
    assert!(before.iter().all(|a| a.id < 900), "the ids are the project's: {before:?}");

    // changed, removed and new, in one go
    let mut after = before.clone();
    after[0].name = "Umwälzpumpe".into();
    after[0].params.insert("drive".into(), "fu".into());
    after.remove(1);
    after.push(model_aggregate(77, "H12", "TF", "001", "Fühler"));
    let deltas = s.p.put_aggregates(None, &before, &after).unwrap();
    assert_eq!(deltas.len(), 3);
    let now = s.p.aggregates_of(None);
    assert_eq!(now.iter().map(|a| a.tag()).collect::<Vec<_>>(), ["PU001", "TF001"]);
    assert_eq!((now[0].name.as_str(), now[0].params.get("drive").map(String::as_str)), ("Umwälzpumpe", Some("fu")));
    assert_eq!(now[0].id, before[0].id, "a changed aggregate keeps its id");

    // what only the project knows stays when the schematic changes the aggregate
    let id = Id::from_u32(now[0].id);
    let mut o = s.p.objects().aggregates.get(id).unwrap().clone();
    o.connection = Connection::Bus;
    ok(&mut s.p, Edit::Set(id.into(), Object::Aggregate(o)));
    let mut again = now.clone();
    again[0].name = "Pumpe neu".into();
    s.p.put_aggregates(None, &now, &again).unwrap();
    assert_eq!(s.p.objects().aggregates.get(id).unwrap().connection, Connection::Bus);
    assert_eq!(s.p.objects().aggregates.get(id).unwrap().name, "Pumpe neu");

    // the same state writes nothing
    let state = s.p.aggregates_of(None);
    assert!(s.p.put_aggregates(None, &state, &state).unwrap().is_empty());
}

#[test]
fn a_refused_write_leaves_the_project_as_it_was() {
    let mut m = model();
    let before_project = m.s.p.clone();
    let seen = m.s.p.aggregates_of(None);
    // the pump has a bus device and a consumer: it cannot be deleted from the plant model
    let after: Vec<kxmodel::Aggregate> = seen.iter().filter(|a| a.id != m.pump.as_u32()).cloned().chain([model_aggregate(50, "H12", "TF", "001", "Fühler")]).collect();
    let e = m.s.p.put_aggregates(None, &seen, &after).expect_err("the pump is in use");
    assert!(matches!(e, EditError::InUse { .. }), "{e}");
    assert_eq!(m.s.p, before_project, "the new aggregate that went in before the refusal is gone again");
}
