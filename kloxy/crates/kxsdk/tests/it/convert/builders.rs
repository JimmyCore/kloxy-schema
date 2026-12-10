//! A builder writes through `Store`, so it draws the same on an EWF project and on its kloxy copy.

use super::parity::{both, compare, spot, PAGE};
use kxewf::library::{Library, SymbolFile};
use kxmodel::edit::{Book, Store};
use kxsdk::wiring::feeder::{self, Bands, FieldSyms};
use kxsdk::wiring::kits::{self, KitSyms, KITS};
use std::collections::BTreeMap;

#[test]
fn a_field_feeder_gives_the_same_model_on_both_stores() {
    let (mut s, mut k, sheet, p) = both("feeder");
    let lib = Library::open(&kxsdk::library::electrical::create_electro_library(&p.dir().join("firma")).unwrap());
    let index = kxsdk::tools::build_sym_index(std::slice::from_ref(&lib));
    let device = feeder::field_devices(&index).into_iter().find(|d| d.kind.trim().starts_with("MGer_M")).expect("a motor in the company library").name.clone();
    let fp = feeder::resolve(&index, &BTreeMap::new(), &device).unwrap();
    let sym = |path: &std::path::Path| kxsdk::ops::symbol(&SymbolFile::load(path).unwrap());
    let syms = FieldSyms {
        device: sym(&fp.device),
        term_first: sym(&fp.term_first),
        term_next: sym(&fp.term_next),
        term_pe: fp.term_pe.as_deref().map(sym),
        term_n: fp.term_n.as_deref().map(sym),
        cab_first: sym(&fp.cab_first),
        cab_next: sym(&fp.cab_next),
    };
    let minx = fp.pins.iter().map(|p| p.1[0]).fold(f64::MAX, f64::min);
    // the second feeder continues the strip of the first, the third starts its own
    let mut last: Option<i64> = None;
    for (dx, new_strip) in [(0.0, false), (120.0, false), (240.0, true)] {
        let o = spot(&s, dx, 0.0);
        let pl = feeder::plan(&fp.pins, o[0] - minx, o[1], &Bands::default()).unwrap();
        let names: Vec<String> = pl.xs.iter().map(|x| fp.pins.iter().find(|q| (pl.device[0] + q.1[0] - x).abs() < 0.01).map(|q| q.0.trim().to_string()).unwrap_or_default()).collect();
        let a = feeder::place(&mut s, sheet, &pl, &names, &syms, true, new_strip);
        let b = feeder::place(&mut k, sheet, &pl, &names, &syms, true, new_strip);
        assert_eq!(a, b, "what the feeder reports (new strip: {new_strip})");
        assert!(a.device_tag.starts_with("-M") && a.cable_tag.starts_with("-W") && a.terminals.len() == pl.terms.len(), "{a:?}");
        let numbers: Vec<i64> = a.terminals.iter().filter_map(|t| t.parse().ok()).collect();
        match (new_strip, last) {
            (true, _) => assert_eq!(numbers.first(), Some(&1), "an own strip starts at 1: {a:?}"),
            (false, Some(l)) => assert_eq!(numbers.first(), Some(&(l + 1)), "the strip goes on: {a:?}"),
            (false, None) => {}
        }
        last = numbers.last().copied();
        compare(&s, &k, sheet, &format!("a field feeder (new strip: {new_strip})"));
    }
}

#[test]
fn kits_under_the_rails_give_the_same_model_on_both_stores() {
    let (mut s, mut k, sheet, p) = both("kits");
    let lib = Library::open(&kxsdk::library::electrical::create_electro_library(&p.dir().join("firma")).unwrap());
    let index = kxsdk::tools::build_sym_index(std::slice::from_ref(&lib));
    let sym = |path: &std::path::Path| kxsdk::ops::symbol(&SymbolFile::load(path).unwrap());
    let named = |name: &str, kind: &str| sym(&index.iter().find(|i| i.name.trim() == name && i.kind.trim() == kind).unwrap_or_else(|| panic!("{name} ({kind}) in the company library")).path);
    // terminals and cable cores of the company standard, as the field feeder takes them
    let motor = feeder::field_devices(&index).into_iter().find(|d| d.kind.trim().starts_with("MGer_M")).expect("a motor").name.clone();
    let fp = feeder::resolve(&index, &BTreeMap::new(), &motor).unwrap();

    // both stores read the same rails, and put new ones at the same place
    let rails = kits::rails_of(&Store::sheet(&s, sheet).unwrap());
    assert!(rails.iter().any(|r| r.name == "L1"), "the sheet has rails: {rails:?}");
    let names = |r: &[kits::Rail]| r.iter().map(|r| (r.name.clone(), r.y, r.x0, r.x1)).collect::<Vec<_>>();
    assert_eq!(names(&rails), names(&kits::rails_of(&Store::sheet(&k, sheet).unwrap())));
    for page in [PAGE, PAGE + 1] {
        assert_eq!(kits::rail_geometry(&mut s, page), kits::rail_geometry(&mut k, page), "where new rails go on sheet {page}");
    }

    let mut x = (spot(&s, 0.0, 0.0)[0] / 2.0 / 10.0).round() * 10.0;
    for (n, kit) in KITS.iter().enumerate() {
        let g = kits::kit_geometry(n, &rails, x).unwrap_or_else(|e| panic!("{e}"));
        let y = KitSyms {
            protect: named(g.protect.0, g.protect.1),
            load: named(g.load.0, g.load.1),
            term_first: sym(&fp.term_first),
            term_next: sym(&fp.term_next),
            term_pe: fp.term_pe.as_deref().map(sym),
            term_n: fp.term_n.as_deref().map(sym),
            cable: kit.cable.then(|| (sym(&fp.cab_first), sym(&fp.cab_next))),
        };
        let a = kits::place_kit(&mut s, sheet, &g, &y);
        let b = kits::place_kit(&mut k, sheet, &g, &y);
        assert_eq!(a, b, "what {} reports", kit.name);
        assert_eq!(a.terminals.len(), g.terms.len(), "{}: one terminal per conductor: {a:?}", kit.name);
        assert_eq!(a.cable_tag.is_empty(), !kit.cable, "{}: a cable only to the field: {a:?}", kit.name);
        compare(&s, &k, sheet, kit.name);
        x += 20.0 * (g.terms.len() + 2) as f64;
    }
}

#[test]
fn new_rails_and_their_break_points_give_the_same_project_on_both_stores() {
    let (mut s, mut k, _, p) = both("rails");
    k.load_all().unwrap();
    let lib = Library::open(&kxsdk::library::electrical::create_electro_library(&p.dir().join("firma")).unwrap());
    let index = kxsdk::tools::build_sym_index(std::slice::from_ref(&lib));
    let sym = |kind: &str| kxsdk::ops::symbol(&SymbolFile::load(&index.iter().find(|i| i.kind.trim() == kind).unwrap_or_else(|| panic!("{kind}")).path).unwrap());
    let y = kits::BreakSyms { back: sym("lAbb_prv"), onward: sym("lAbb_nxt") };
    let bare: Vec<i64> = Book::sheets(&s).iter().map(|i| i.number).filter(|n| *n > PAGE && kits::missing_rails(&mut s, *n, 0).len() == 5).collect();
    assert!(bare.len() >= 2, "two sheets without rails after the sample sheet: {bare:?}");
    // the second one makes the first go on to it
    for page in &bare[..2] {
        let missing = kits::missing_rails(&mut s, *page, 0);
        assert_eq!(format!("{missing:?}"), format!("{:?}", kits::missing_rails(&mut k, *page, 0)), "the same rails are missing on sheet {page}");
        kits::put_rails(&mut s, *page, &missing, &y).unwrap();
        kits::put_rails(&mut k, *page, &missing, &y).unwrap();
        for info in Book::sheets(&s) {
            let id = s.open_sheet(info.number).unwrap();
            compare(&s, &k, id, &format!("rails on sheet {page}, sheet {}", info.number));
        }
        assert!(kits::missing_rails(&mut k, *page, 0).is_empty(), "the rails are there");
    }
    let onward = |b: &[kxmodel::breaks::BreakPoint]| b.iter().filter(|p| p.page == bare[0] && p.onward && ["L1", "L2", "L3", "N", "PE"].contains(&p.potential.as_str())).count();
    assert_eq!(onward(&Book::break_points(&k)), 5, "the first sheet goes on to the second: {:?}", Book::break_points(&k));
}
