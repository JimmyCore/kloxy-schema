//! Which cards a station takes.

use kxplant::plc::plug::{station_errors, takes, PLUG_CHECKS};
use kxplc::{Catalog, PlcProject, Station};

fn pcd3(id: u32, tag: &str) -> Station {
    Station { id, tag: tag.into(), family: "saia.pcd3".into(), head: "PCD3.M5540".into(), ..Default::default() }
}

fn project(stations: Vec<Station>) -> PlcProject {
    PlcProject { stations }
}

#[test]
fn an_empty_station_has_no_plug_errors() {
    assert!(station_errors(Catalog::bundled(), &project(vec![pcd3(1, "-A1")]), 1, &PLUG_CHECKS).is_empty());
}

#[test]
fn takes_accepts_the_family_and_the_io_it_takes_over() {
    let cat = Catalog::bundled();
    let m3 = cat.get("PCD3.E110").unwrap();
    assert!(takes(&pcd3(1, "-A1"), m3));
    let pcd1 = Station { family: "saia.pcd1".into(), ..pcd3(1, "-A1") };
    assert!(!takes(&pcd1, m3));
    let m2 = cat.get("PCD2.W340").unwrap();
    assert!(takes(&pcd1, m2), "PCD1 takes PCD2 modules");
}
