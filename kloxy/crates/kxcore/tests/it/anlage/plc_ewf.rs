//! The PLC in EWF's own representation: addresses, writing changes into the drawing, rows with their card and card
//! references.

use kxewf::session::Session;
use kxplant::plc::ewf::{address, apply, sync_slot_refs, with_rows};
use kxplant::plc::native::Derived;
use kxplc::{Catalog, PlcProject, Station};

fn open(tag: &str) -> (kxtest::Projekt, Session) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    (p, s)
}

#[test]
fn addresses_count_within_the_class_of_the_card() {
    let m = Catalog::bundled().get("PCD3.W340").expect("PCD3.W340 in the catalog");
    let class = m.channels[0].kind.main_class();
    let same: Vec<_> = m.channels.iter().filter(|c| c.kind.serves(class)).collect();
    assert!(same.len() >= 2);
    let first = address(1, 5, m, same[0]);
    assert_eq!(first, format!("AS1.Slot05.{}00", class.code()));
    assert!(address(1, 5, m, same[1]).ends_with("01"));
}

#[test]
fn a_station_comes_with_its_cpu_in_the_drawing() {
    let (_p, mut s) = open("plc-ewf-apply");
    let after = PlcProject { stations: vec![Station { id: 1, tag: "-A1".into(), family: "saia.pcd3".into(), head: "PCD3.M5540".into(), ..Default::default() }] };
    let e = apply(&mut s, Catalog::bundled(), &Derived::default(), &after).unwrap_err();
    assert!(e.contains("CPU"), "{e}");
    assert_eq!(apply(&mut s, Catalog::bundled(), &Derived::default(), &PlcProject::default()), Ok(0), "nothing to draw");
}

#[test]
fn without_card_pages_nothing_moves_along_and_nothing_is_placed() {
    let (_p, mut s) = open("plc-ewf-rows");
    let page = s.page_nums()[0];
    let sel: Vec<_> = s.model(page).map(|m| m.devices.iter().take(2).map(|d| d.symbol).collect()).unwrap_or_default();
    assert_eq!(with_rows(&s.model(page).expect("sheet"), &s.devices(), sel.clone()), sel);
    assert_eq!(sync_slot_refs(&mut s, Catalog::bundled(), &Derived::default(), None), 0);
}
