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
    let cable = Cable { id: CableId::from_i64(2), tag: "W9".into(), plant: "L01".into(), place: "UV1".into(), attrs, placements: vec![] };
    let devs = Devices::new(vec![strip], vec![cable], vec![]);

    let t = kxtest::Temp::new("kxdocs-cable-rows");
    let paths = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let src = Sources { plant: None, articles: &paths, project: None };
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
