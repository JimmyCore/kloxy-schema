//! A plant is copied with its aggregates, their bus devices and its data points.

use super::fixture::*;
use kxproject::table::columns;
use kxproject::*;

fn row(cells: &[(&str, &str)]) -> Vec<(String, String)> {
    cells.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn text(p: &Project, kind: ObjectKind, id: ObjectId, key: &str) -> String {
    let at = columns(kind).iter().position(|c| c.key == key).unwrap();
    p.table(kind, None).into_iter().find(|r| r.id == id).unwrap().cells[at].clone()
}

#[test]
fn a_plant_is_copied_with_what_hangs_on_it_and_a_bus_device_is_not_put_on_the_bus_again() {
    let mut s = sample();
    let seg = s.p.add_rows(None, ObjectKind::BusSegment, &[row(&[("name", "Modbus 1"), ("kind", "Modbus RTU")])]).unwrap().ids[0];
    let aggs =
        s.p.add_rows(
            None,
            ObjectKind::Aggregate,
            &[row(&[("plant", "H12"), ("code", "PU"), ("number", "001"), ("name", "Pumpe"), ("params", "drive=fu")]), row(&[("plant", "H12"), ("code", "MV"), ("number", "001")])],
        )
        .unwrap();
    let dev = s.p.add_rows(None, ObjectKind::BusDevice, &[row(&[("name", "FU Pumpe"), ("segment", "Modbus 1"), ("position", "1"), ("address", "11"), ("aggregate", "H12.PU001")])]).unwrap().ids[0];
    s.p.add_rows(
        None,
        ObjectKind::DataPoint,
        &[
            row(&[("plant", "H12"), ("aggregate", "PU001"), ("function", "Schaltbefehl"), ("device", "FU Pumpe"), ("address", "reg 40001")]),
            row(&[("plant", "H12"), ("aggregate", "MV001"), ("function", "Stellbefehl")]),
        ],
    )
    .unwrap();

    let (copy, deltas) = s.p.copy_plant(s.plant, "H13", "Heizgruppe Süd").unwrap();
    assert_eq!(deltas.len(), 1 + 2 + 1 + 2, "plant, two aggregates, one bus device, two data points");
    invariants::check(&s.p).unwrap();
    let t = s.p.objects();
    assert_eq!(t.plants.get(copy).map(|p| (p.code.as_str(), p.name.as_str(), p.cabinet)), Some(("H13", "Heizgruppe Süd", Some(s.cabinet))));
    assert_eq!(t.aggregates.iter().filter(|(_, a)| a.plant == copy).count(), 2);
    let pump = t.aggregates.iter().find(|(_, a)| a.plant == copy && a.code == "PU").map(|(i, a)| (i, a.clone())).unwrap();
    assert_eq!(pump.1.params.get("drive").map(String::as_str), Some("fu"));
    assert_ne!(ObjectId::from(pump.0), aggs.ids[0]);
    // the copy of the converter hangs on the new pump and is on no bus yet
    let copied = t.bus_devices.iter().find(|(i, _)| ObjectId::from(*i) != dev).map(|(i, d)| (i, d.clone())).unwrap();
    assert_eq!((copied.1.aggregate, copied.1.segment, copied.1.address.as_str(), copied.1.position), (Some(pump.0), None, "", 0));
    assert_eq!(copied.1.name, "FU Pumpe H13");
    assert_eq!(t.bus_devices.get(Id::from_u32(dev.number())).and_then(|d| d.segment), Some(Id::from_u32(seg.number())), "the original stays where it is");
    // its data points follow the new aggregates and the new converter
    let points: Vec<&DataPoint> = t.data_points.iter().filter(|(_, d)| d.plant == copy).map(|(_, d)| d).collect();
    assert_eq!(points.len(), 2);
    assert_eq!(points.iter().filter_map(|d| d.device).collect::<Vec<_>>(), [copied.0]);
    assert_eq!(
        text(&s.p, ObjectKind::DataPoint, s.p.objects().data_points.iter().find(|(_, d)| d.plant == copy && d.function == PointFunction::Switch).map(|(i, _)| ObjectId::from(i)).unwrap(), "device"),
        "FU Pumpe H13"
    );
}

#[test]
fn a_copy_that_cannot_be_made_leaves_the_project_as_it_was() {
    let mut s = sample();
    s.p.add_rows(None, ObjectKind::Aggregate, &[row(&[("plant", "H12"), ("code", "PU"), ("number", "001")])]).unwrap();
    let before = s.p.clone();
    assert!(s.p.copy_plant(s.plant, "H12", "").is_err(), "the code exists");
    assert!(s.p.copy_plant(s.plant, " = ", "").is_err(), "the code is empty");
    assert!(s.p.copy_plant(Id::from_u32(99), "H20", "").is_err(), "no such plant");
    assert_eq!(s.p, before);
    // without a name the copy keeps the name of the original
    let (copy, _) = s.p.copy_plant(s.plant, "=H20", "").unwrap();
    assert_eq!(s.p.objects().plants.get(copy).map(|p| p.name.as_str()), Some("Heizgruppe Nord"));
}
