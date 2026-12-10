//! A builder writes through `Store`, so it draws the same on an EWF project and on its kloxy copy.

use super::parity::{both, compare, spot};
use kxewf::library::{Library, SymbolFile};
use kxsdk::wiring::feeder::{self, Bands, FieldSyms};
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
