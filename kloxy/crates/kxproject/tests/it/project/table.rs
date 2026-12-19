//! The tables of the engineering objects: rows as text, cells set many at once, rows added many at once, and the rule
//! that a refused cell leaves the project as it was.

use super::fixture::*;
use kxproject::table::{self, columns, Cell, ColumnType};
use kxproject::*;

fn row(cells: &[(&str, &str)]) -> Vec<(String, String)> {
    cells.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn cell(s: &Project, kind: ObjectKind, id: ObjectId, key: &str) -> String {
    let at = columns(kind).iter().position(|c| c.key == key).expect("the column");
    s.table(kind, None).into_iter().find(|r| r.id == id).expect("the row").cells[at].clone()
}

#[test]
fn the_columns_come_from_the_catalog_and_say_what_a_cell_holds() {
    let plant = columns(ObjectKind::Plant);
    let keys: Vec<&str> = plant.iter().map(|c| c.key).collect();
    assert!(keys.contains(&"code") && keys.contains(&"progress") && keys.contains(&"cabinet") && keys.contains(&"station"));
    assert!(!keys.contains(&"schematic") && !keys.contains(&"serves"), "no schematic, no lists: {keys:?}");
    assert!(matches!(plant.iter().find(|c| c.key == "progress").unwrap().ty, ColumnType::Choice(_)));
    assert_eq!(plant.iter().find(|c| c.key == "cabinet").unwrap().ty, ColumnType::Link(ObjectKind::Cabinet));
    assert!(!plant.iter().find(|c| c.key == "status").unwrap().writable, "what follows from other data is read-only");
    let device = columns(ObjectKind::BusDevice);
    assert_eq!(device.iter().find(|c| c.key == "segment").unwrap().ty, ColumnType::Link(ObjectKind::BusSegment));
}

#[test]
fn rows_are_added_many_at_once_with_links_by_short_name_and_the_next_number() {
    let mut s = sample();
    let added =
        s.p.add_rows(
            None,
            ObjectKind::Plant,
            &[row(&[("code", "=L01"), ("name", "Lüftung Halle"), ("progress", "In Ausführung"), ("cabinet", "SGK Heizung")]), row(&[("code", "H13"), ("name", "Heizgruppe Süd")])],
        )
        .unwrap();
    assert_eq!(added.ids.len(), 2);
    invariants::check(&s.p).unwrap();
    assert_eq!(cell(&s.p, ObjectKind::Plant, added.ids[0], "code"), "L01");
    assert_eq!(cell(&s.p, ObjectKind::Plant, added.ids[0], "progress"), "In Ausführung");
    assert_eq!(cell(&s.p, ObjectKind::Plant, added.ids[0], "cabinet"), "SGK Heizung");

    // aggregates and their data points on the plant just made: the plant by code
    let aggs =
        s.p.add_rows(
            None,
            ObjectKind::Aggregate,
            &[
                row(&[("plant", "L01"), ("code", "VE"), ("number", "001"), ("name", "Zuluftventilator"), ("connection", "Über Bus"), ("params", "drive=fu; voltage_v=400")]),
                row(&[("plant", "L01"), ("code", "KL"), ("number", "001"), ("name", "Aussenluftklappe")]),
            ],
        )
        .unwrap();
    assert_eq!(cell(&s.p, ObjectKind::Aggregate, aggs.ids[0], "connection"), "Über Bus");
    assert_eq!(cell(&s.p, ObjectKind::Aggregate, aggs.ids[0], "params"), "drive=fu; voltage_v=400");
    let points =
        s.p.add_rows(
            None,
            ObjectKind::DataPoint,
            &[
                row(&[("plant", "L01"), ("aggregate", "VE001"), ("function", "Schaltbefehl"), ("text", "Ein/Aus")]),
                row(&[("plant", "L01"), ("aggregate", "VE001"), ("function", "S"), ("text", "Stufe 2")]),
                row(&[("plant", "L01"), ("aggregate", "VE001"), ("function", "Messwert"), ("signal", "0-10V")]),
            ],
        )
        .unwrap();
    let numbers: Vec<String> = points.ids.iter().map(|i| cell(&s.p, ObjectKind::DataPoint, *i, "code")).collect();
    assert_eq!(numbers, ["S01", "S02", "X01"], "the next free number per aggregate and function");
    assert_eq!(cell(&s.p, ObjectKind::DataPoint, points.ids[0], "plant"), "L01");
}

#[test]
fn a_row_that_cannot_be_added_leaves_the_project_as_it_was_and_names_the_row() {
    let mut s = sample();
    let before = s.p.clone();
    let e = s.p.add_rows(None, ObjectKind::Aggregate, &[row(&[("plant", "H12"), ("code", "PU"), ("number", "001")]), row(&[("plant", "Z99"), ("code", "PU"), ("number", "002")])]).unwrap_err();
    assert!(e.starts_with("Zeile 2:") && e.contains("Z99"), "{e}");
    assert_eq!(s.p, before);
    let e = s.p.add_rows(None, ObjectKind::DataPoint, &[row(&[("aggregate", "PU001")])]).unwrap_err();
    assert!(e.contains("Anlage"), "{e}");
    let e = s.p.add_rows(None, ObjectKind::Plant, &[row(&[("code", "H12")])]).unwrap_err();
    assert!(e.starts_with("Zeile 1:"), "the plant code exists already: {e}");
    assert_eq!(s.p, before);
    assert!(s.p.add_rows(None, ObjectKind::Offer, &[]).is_err(), "no table for offers");
}

#[test]
fn many_cells_are_set_in_one_go_or_not_at_all() {
    let mut s = sample();
    let added =
        s.p.add_rows(
            None,
            ObjectKind::BusSegment,
            &[row(&[("name", "Modbus 1"), ("kind", "Modbus RTU"), ("terminated_first", "ja"), ("length_m", "120,5")]), row(&[("name", "MP 1"), ("kind", "MP-Bus")])],
        )
        .unwrap();
    let (modbus, mp) = (added.ids[0], added.ids[1]);
    assert_eq!(cell(&s.p, ObjectKind::BusSegment, modbus, "length_m"), "120.5");
    assert_eq!(cell(&s.p, ObjectKind::BusSegment, modbus, "terminated_first"), "Ja");
    let devices =
        s.p.add_rows(
            None,
            ObjectKind::BusDevice,
            &[row(&[("name", "FU Zuluft"), ("segment", "Modbus 1"), ("position", "1"), ("address", "11")]), row(&[("name", "Klappe AU"), ("segment", "MP 1"), ("position", "1"), ("address", "1")])],
        )
        .unwrap();
    assert_eq!(cell(&s.p, ObjectKind::BusDevice, devices.ids[0], "segment"), "Modbus 1");

    // many cells, one undo: two devices move to the other segment and get new addresses
    let cells = vec![
        Cell { object: devices.ids[0], key: "address".into(), text: "12".into() },
        Cell { object: devices.ids[1], key: "address".into(), text: "2".into() },
        Cell { object: devices.ids[1], key: "segment".into(), text: "Modbus 1".into() },
        Cell { object: devices.ids[1], key: "position".into(), text: "2".into() },
    ];
    let deltas = s.p.set_cells(None, &cells).unwrap();
    assert_eq!(deltas.len(), 4, "one change per cell");
    invariants::check(&s.p).unwrap();
    assert_eq!(cell(&s.p, ObjectKind::BusDevice, devices.ids[1], "segment"), "Modbus 1");
    assert_eq!(cell(&s.p, ObjectKind::BusDevice, devices.ids[0], "address"), "12");
    // the same values again change nothing
    assert!(s.p.set_cells(None, &cells).unwrap().is_empty());

    // one bad cell refuses all of them and says which object
    let before = s.p.clone();
    let bad = vec![Cell { object: devices.ids[0], key: "address".into(), text: "13".into() }, Cell { object: devices.ids[0], key: "segment".into(), text: "Gibt es nicht".into() }];
    let e = s.p.set_cells(None, &bad).unwrap_err();
    assert!(e.contains("FU Zuluft") && e.contains("Gibt es nicht"), "{e}");
    assert_eq!(s.p, before);
    let e = s.p.set_cells(None, &[Cell { object: mp, key: "length_m".into(), text: "viel".into() }]).unwrap_err();
    assert!(e.contains("keine Zahl"), "{e}");
    let e = s.p.set_cells(None, &[Cell { object: mp, key: "name".into(), text: "Modbus 1".into() }]).unwrap_err();
    assert!(e.contains("Modbus 1"), "the name of a segment is unique: {e}");
    assert_eq!(s.p, before);
}

#[test]
fn what_a_table_shows_belongs_to_the_schematic_it_is_for() {
    let mut s = sample();
    let other = add(&mut s.p, Object::Schematic(Schematic { name: "Lüftung".into(), ..Default::default() }), |i| match i {
        ObjectId::Schematic(x) => Some(x),
        _ => None,
    });
    s.p.add_rows(Some(other), ObjectKind::Plant, &[row(&[("code", "L01")])]).unwrap();
    s.p.add_rows(Some(other), ObjectKind::Aggregate, &[row(&[("plant", "L01"), ("code", "VE"), ("number", "001")])]).unwrap();
    let third = add(&mut s.p, Object::Schematic(Schematic { name: "Heizung".into(), ..Default::default() }), |i| match i {
        ObjectId::Schematic(x) => Some(x),
        _ => None,
    });
    let codes = |schematic| s.p.table(ObjectKind::Plant, schematic).iter().map(|r| r.cells[0].clone()).collect::<Vec<_>>();
    // H12 has no schematic and shows everywhere; L01 belongs to its schematic
    assert_eq!(codes(Some(other)), ["H12", "L01"]);
    assert_eq!(codes(Some(third)), ["H12"]);
    let local = s.p.table(ObjectKind::Plant, Some(other))[1].id;
    let aggregate = s.p.table(ObjectKind::Aggregate, Some(other))[0].id;
    let fields = [(local, "code"), (aggregate, "plant"), (s.plant.into(), "code"), (local, "missing"), (local, "code")];
    let value = |text: &str| Some(text.to_string());
    assert_eq!(s.p.table_cells(Some(other), &fields), [value("L01"), value("L01"), value("H12"), None, value("L01")]);
    assert_eq!(s.p.table_cells(Some(third), &fields), [None, None, value("H12"), None, None]);
    assert_eq!((s.p.table(ObjectKind::Aggregate, Some(other)).len(), s.p.table(ObjectKind::Aggregate, Some(third)).len()), (1, 0));
}

#[test]
fn rows_are_taken_over_by_id_or_by_key_and_the_rest_is_added() {
    let mut s = sample();
    let input = |id: Option<ObjectId>, cells: &[(&str, &str)]| table::Input { id, cells: row(cells) };
    let first = s.p.upsert_rows(None, ObjectKind::Aggregate, &[input(None, &[("plant", "H12"), ("code", "PU"), ("number", "001"), ("name", "Pumpe")])]).unwrap();
    assert_eq!((first.added.len(), first.changed, first.same), (1, 0, 0));
    let pump = first.added[0];

    // by key (plant and tag): the name changes; an unchanged row counts as the same; a new tag is added
    let second =
        s.p.upsert_rows(
            None,
            ObjectKind::Aggregate,
            &[
                input(None, &[("plant", "H12"), ("code", "PU"), ("number", "001"), ("name", "Umwälzpumpe")]),
                input(None, &[("plant", "H12"), ("code", "PU"), ("number", "001"), ("name", "Umwälzpumpe")]),
                input(None, &[("plant", "H12"), ("code", "PU"), ("number", "002"), ("name", "Ladepumpe")]),
            ],
        )
        .unwrap();
    assert_eq!((second.added.len(), second.changed, second.same), (1, 1, 1));
    assert_eq!(cell(&s.p, ObjectKind::Aggregate, pump, "name"), "Umwälzpumpe");

    // by id: a row that names its object needs no plant, and a changed key moves the object
    let third = s.p.upsert_rows(None, ObjectKind::Aggregate, &[input(Some(pump), &[("number", "009")])]).unwrap();
    assert_eq!((third.added.len(), third.changed), (0, 1));
    assert_eq!(cell(&s.p, ObjectKind::Aggregate, pump, "tag"), "PU009");
    invariants::check(&s.p).unwrap();

    // all or none: the second row has no plant
    let before = s.p.clone();
    let e = s.p.upsert_rows(None, ObjectKind::Aggregate, &[input(None, &[("plant", "H12"), ("code", "VE"), ("number", "001")]), input(None, &[("code", "VE"), ("number", "002")])]).unwrap_err();
    assert!(e.starts_with("Zeile 2:"), "{e}");
    assert_eq!(s.p, before);
}
