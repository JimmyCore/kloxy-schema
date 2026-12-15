//! The cable list and the offer read the cables of the register, drawn or not.

use kxdocs::articles::ArtPaths;
use kxdocs::lists::{self as li, Sources};
use kxdocs::offers::{self, Schematics};
use kxmodel::{Cable, CableAttrs, CableEnd, CableId, Device, DeviceId, Devices, Known};
use kxproject::{Count, Counted, Project};
use std::sync::Arc;

#[test]
fn a_cable_without_a_drawing_is_a_row_of_the_cable_list_and_counts_in_the_offer() {
    let strip = Device { id: DeviceId::from_i64(1), tag: "X1".into(), class: kxmodel::Class::Terminal, plant: "L01".into(), place: "UV1".into(), placements: vec![] };
    let attrs = CableAttrs {
        article: Some(Known::set("NYM-J 5x2,5".into())),
        from: Some(Known::set(CableEnd::Device(strip.id))),
        to: Some(Known::set(CableEnd::Place("Dach".into()))),
        length_m: Some(Known::set(42.0)),
        ..CableAttrs::default()
    };
    let cable = Cable { id: CableId::from_i64(2), tag: "W9".into(), plant: "L01".into(), place: "UV1".into(), attrs, cores: vec![], placements: vec![] };
    let devs = Devices::new(vec![strip], vec![cable], vec![]);

    let t = kxtest::Temp::new("kxdocs-cable-rows");
    let paths = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let src = Sources { plant: None, articles: &paths, project: None, channels: None, schematic: None };
    let list = li::run(li::shipped_def("kabel").unwrap(), &li::cable_records(&devs, &kxmodel::ProjectIndex::default(), src));
    let col = |h: &str| list.headers.iter().position(|x| x == h).unwrap_or_else(|| panic!("column {h}"));
    assert_eq!(list.rows.len(), 1, "{:?}", list.rows);
    let row = &list.rows[0];
    assert_eq!(
        [&row[col("Kennzeichen")], &row[col("Artikel")], &row[col("Von")], &row[col("Nach")], &row[col("Länge")], &row[col("Teile")]].map(String::as_str),
        ["-W9", "NYM-J 5x2,5", "X1", "Dach", "42", "0"]
    );
    assert!(list.rows.iter().all(|r| r[col("Kennzeichen")] != "-X1"), "a terminal strip is no cable");

    let mut over = Schematics { devices: vec![Arc::new(devs)], session: None };
    let n = offers::count(&mut over, src, &Project::new(), &Count { what: Counted::Cables, plant: None, article: String::new() }).unwrap();
    assert_eq!(n, 1.0);
}

#[test]
fn a_cable_shows_the_cores_cross_section_and_shield_of_its_type() {
    let attrs = CableAttrs { article: Some(Known::set("NYM-J 5x2,5".into())), ..CableAttrs::default() };
    let cable = Cable { id: CableId::from_i64(1), tag: "W1".into(), plant: String::new(), place: String::new(), attrs, cores: vec![], placements: vec![] };
    let devs = Devices::new(vec![], vec![cable], vec![]);
    let t = kxtest::Temp::new("kxdocs-cable-type");
    let paths = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let src = Sources { plant: None, articles: &paths, project: None, channels: None, schematic: None };

    let list = li::run(li::shipped_def("kabel").unwrap(), &li::cable_records(&devs, &kxmodel::ProjectIndex::default(), src));
    let col = |h: &str| list.headers.iter().position(|x| x == h).unwrap_or_else(|| panic!("column {h}"));
    let row = &list.rows[0];
    assert_eq!([&row[col("Adern")], &row[col("Querschnitt")], &row[col("Geschirmt")]].map(String::as_str), ["5", "2.5", "nein"]);

    // the cores of the type are rows of the core list although none is drawn
    let cores = li::run(li::shipped_def("adern").unwrap(), &li::core_records(&[], &li::typed_cables(&devs, src), &[]));
    let col = |h: &str| cores.headers.iter().position(|x| x == h).unwrap();
    assert_eq!(cores.rows.iter().map(|r| r[col("Farbe")].as_str()).collect::<Vec<_>>(), ["grün-gelb", "blau", "braun", "schwarz", "grau"]);
    assert!(cores.rows.iter().all(|r| r[col("Kabel")] == "-W1" && r[col("Querschnitt")] == "2.5"));
}
