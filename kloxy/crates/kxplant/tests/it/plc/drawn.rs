//! Drawn PLC symbols: where they are, which are loose, and tags.

use kxewf::session::Session;
use kxplant::plc::drawn::{card_of, drawn, drawn_index, full_tag, loose, on_principle, orphans, plain_tag};
use kxplant::plc::native::derive;
use kxplc::{Catalog, Placed, PlcProject, Station};
use std::collections::HashMap;

fn open(tag: &str) -> (kxtest::Projekt, Session) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    (p, s)
}

#[test]
fn tags_are_compared_without_prefix_and_shown_with_plant_and_place() {
    assert_eq!(plain_tag(" -a1.3 "), "A1.3");
    assert_eq!(plain_tag("=H01"), "H01");
    assert_eq!(full_tag("H01", "SGK", "A1.3"), "=H01+SGK-A1.3");
    assert_eq!(full_tag("", "", "A1"), "-A1");
}

#[test]
fn card_of_finds_the_slot_by_the_card_tag() {
    let cat = Catalog::bundled();
    let st = Station {
        id: 1,
        tag: "-A1".into(),
        family: "saia.pcd3".into(),
        head: "PCD3.M5540".into(),
        modules: vec![Placed { slot: 2, typ: "PCD3.E110".into(), ..Default::default() }],
        ..Default::default()
    };
    let tag = plain_tag(&st.module_tag(2));
    let proj = PlcProject { stations: vec![st] };
    assert_eq!(card_of(cat, &proj, &tag), Some((1, 2)));
    assert_eq!(card_of(cat, &proj, "A9.9"), None);
}

#[test]
fn the_sample_project_lists_its_drawn_plc_symbols_consistently() {
    let (_p, s) = open("plant-plc-drawn");
    let cat = Catalog::bundled();
    let proj = derive(&s, cat).map(|d| d.proj).unwrap_or_default();
    let all = drawn(&s);
    let idx = drawn_index(&s, &proj);
    assert_eq!(idx.by_sym.len(), all.len(), "every drawn symbol has a location");
    for d in &all {
        assert_eq!(idx.by_sym[&d.sym], d.lage);
        assert_eq!(d.txt, d.txt.to_uppercase());
    }
    let types = HashMap::new();
    for b in loose(&s, cat, &proj, &types) {
        assert!(all.iter().any(|d| d.sym == b.sym), "a loose box is a drawn symbol");
    }
    assert!(orphans(&s, cat, &proj, &types) <= all.len());
    for page in on_principle(&s) {
        assert!(s.is_principle_sheet(page));
    }
}
