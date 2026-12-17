//! A builder writes through `Store`, so it draws the same on an EWF project and on its kloxy copy.

use super::parity::{both, compare, spot, PAGE};
use kxewf::library::Library;
use kxmodel::edit::{Book, Store};
use kxsdk::api::wiring::feeder::{self, Bands, FieldSyms};
use kxsdk::api::wiring::group;
use kxsdk::api::wiring::kits::{self, KitSyms, KITS};
use std::collections::BTreeMap;

#[test]
fn a_field_feeder_gives_the_same_model_on_both_stores() {
    let (mut s, mut k, sheet, p) = both("feeder");
    let lib = Library::open(&kxsdk::api::library::electrical::create_electro_library(&p.dir().join("firma"), kxadapter::ewf::write_library).unwrap());
    let index = kxsdk::api::tools::build_sym_index(std::slice::from_ref(&lib), kxadapter::ewf::read_library_symbol);
    let device = feeder::field_devices(&index).into_iter().find(|d| d.kind.trim().starts_with("MGer_M")).expect("a motor in the company library").name.clone();
    let fp = feeder::resolve(&index, &BTreeMap::new(), &device).unwrap();
    let sym = |path: &std::path::Path| kxsdk::api::ops::symbol(&kxadapter::ewf::read_library_symbol(path).unwrap());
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
    let lib = Library::open(&kxsdk::api::library::electrical::create_electro_library(&p.dir().join("firma"), kxadapter::ewf::write_library).unwrap());
    let index = kxsdk::api::tools::build_sym_index(std::slice::from_ref(&lib), kxadapter::ewf::read_library_symbol);
    let sym = |path: &std::path::Path| kxsdk::api::ops::symbol(&kxadapter::ewf::read_library_symbol(path).unwrap());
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
    let lib = Library::open(&kxsdk::api::library::electrical::create_electro_library(&p.dir().join("firma"), kxadapter::ewf::write_library).unwrap());
    let index = kxsdk::api::tools::build_sym_index(std::slice::from_ref(&lib), kxadapter::ewf::read_library_symbol);
    let sym = |kind: &str| kxsdk::api::ops::symbol(&kxadapter::ewf::read_library_symbol(&index.iter().find(|i| i.kind.trim() == kind).unwrap_or_else(|| panic!("{kind}")).path).unwrap());
    let y = kits::BreakSyms { back: sym("lAbb_prv"), onward: sym("lAbb_nxt") };
    let bare: Vec<i64> = Book::sheets(&s).iter().map(|i| i.number).filter(|n| *n > PAGE && kits::missing_rails(&mut s, *n, &kits::default_rail_sets()[0]).len() == 5).collect();
    assert!(bare.len() >= 2, "two sheets without rails after the sample sheet: {bare:?}");
    // the second one makes the first go on to it
    for page in &bare[..2] {
        let missing = kits::missing_rails(&mut s, *page, &kits::default_rail_sets()[0]);
        assert_eq!(format!("{missing:?}"), format!("{:?}", kits::missing_rails(&mut k, *page, &kits::default_rail_sets()[0])), "the same rails are missing on sheet {page}");
        kits::put_rails(&mut s, *page, &missing, &y).unwrap();
        kits::put_rails(&mut k, *page, &missing, &y).unwrap();
        for info in Book::sheets(&s) {
            let id = s.open_sheet(info.number).unwrap();
            compare(&s, &k, id, &format!("rails on sheet {page}, sheet {}", info.number));
        }
        assert!(kits::missing_rails(&mut k, *page, &kits::default_rail_sets()[0]).is_empty(), "the rails are there");
    }
    let onward = |b: &[kxmodel::breaks::BreakPoint]| b.iter().filter(|p| p.page == bare[0] && p.onward && ["L1", "L2", "L3", "N", "PE"].contains(&p.potential.as_str())).count();
    assert_eq!(onward(&Book::break_points(&k)), 5, "the first sheet goes on to the second: {:?}", Book::break_points(&k));
}

/// Library symbols of the company library, as the group builder asks for them.
struct Company {
    index: Vec<kxsdk::api::tools::SymInfo>,
}

impl Company {
    fn sym(path: &std::path::Path) -> kxmodel::edit::Symbol {
        kxsdk::api::ops::symbol(&kxadapter::ewf::read_library_symbol(path).unwrap())
    }
    fn named(&self, name: &str, kind: &str) -> Result<kxmodel::edit::Symbol, String> {
        let i = self.index.iter().find(|i| i.name.trim() == name && i.kind.trim() == kind).ok_or_else(|| format!("{name} ({kind}) fehlt"))?;
        Ok(Self::sym(&i.path))
    }
    fn paths(&self, device: &str) -> Result<feeder::FieldPaths, String> {
        feeder::resolve(&self.index, &BTreeMap::new(), device)
    }
}

impl group::Symbols for Company {
    fn kit(&mut self, k: usize, g: &kits::KitGeometry) -> Result<KitSyms, String> {
        let motor = feeder::field_devices(&self.index).into_iter().find(|d| d.kind.trim().starts_with("MGer_M")).map(|d| d.name.clone()).ok_or("kein Motor")?;
        let fp = self.paths(&motor)?;
        Ok(KitSyms {
            protect: self.named(g.protect.0, g.protect.1)?,
            load: self.named(g.load.0, g.load.1)?,
            term_first: Self::sym(&fp.term_first),
            term_next: Self::sym(&fp.term_next),
            term_pe: fp.term_pe.as_deref().map(Self::sym),
            term_n: fp.term_n.as_deref().map(Self::sym),
            cable: KITS[k].cable.then(|| (Self::sym(&fp.cab_first), Self::sym(&fp.cab_next))),
        })
    }
    fn feeder(&mut self, device: &str) -> Result<(Vec<(String, kxsdk::api::geom::P)>, FieldSyms), String> {
        let fp = self.paths(device)?;
        let syms = FieldSyms {
            device: Self::sym(&fp.device),
            term_first: Self::sym(&fp.term_first),
            term_next: Self::sym(&fp.term_next),
            term_pe: fp.term_pe.as_deref().map(Self::sym),
            term_n: fp.term_n.as_deref().map(Self::sym),
            cab_first: Self::sym(&fp.cab_first),
            cab_next: Self::sym(&fp.cab_next),
        };
        Ok((fp.pins.clone(), syms))
    }
    fn breaks(&mut self) -> Result<kits::BreakSyms, String> {
        let kind = |k: &str| self.index.iter().find(|i| i.kind.trim() == k).map(|i| Self::sym(&i.path)).ok_or_else(|| format!("{k} fehlt"));
        Ok(kits::BreakSyms { back: kind("lAbb_prv")?, onward: kind("lAbb_nxt")? })
    }
}

#[test]
fn a_group_of_typicals_in_one_call_gives_the_same_model_on_both_stores() {
    let (mut s, mut k, sheet, p) = both("group");
    let lib = Library::open(&kxsdk::api::library::electrical::create_electro_library(&p.dir().join("firma"), kxadapter::ewf::write_library).unwrap());
    let index = kxsdk::api::tools::build_sym_index(std::slice::from_ref(&lib), kxadapter::ewf::read_library_symbol);
    let motor = feeder::field_devices(&index).into_iter().find(|d| d.kind.trim().starts_with("MGer_M")).expect("a motor").name.clone();
    let heating = KITS.iter().position(|k| k.name == "Heizung 3~").unwrap();
    let list = vec![
        group::Typical { name: "Heizung".into(), parts: vec![group::Part::Kit(heating)] },
        group::Typical { name: "Pumpe".into(), parts: vec![group::Part::Feeder(motor.clone())] },
        group::Typical { name: "Heizung mit Pumpe".into(), parts: vec![group::Part::Kit(heating), group::Part::Feeder(motor)] },
        group::Typical { name: "Zu viel".into(), parts: vec![group::Part::Feeder("x".into()); 40] },
    ];
    let page = PAGE;
    let o = spot(&s, 0.0, 0.0);
    let layout = group::Layout { line: o[1], bands: Bands::default(), protect: None, x: (o[0] / 2.0 / 10.0).round() * 10.0, right: o[0] + 600.0 };
    let mut c = Company { index };
    let a = group::build_group(&mut s, page, &layout, &list, &mut c).unwrap();
    let b = group::build_group(&mut k, page, &layout, &list, &mut c).unwrap();
    assert_eq!(a, b, "what the group reports");
    assert!(a.errors.is_empty(), "{:?}", a.errors);
    let names: Vec<&str> = a.placed.iter().map(|p| p.0.as_str()).collect();
    assert_eq!(names, ["Heizung", "Pumpe", "Heizung mit Pumpe"], "{a:?}");
    assert_eq!(a.no_room, ["Zu viel"]);
    // a package reports its terminals and cable, a feeder its device
    assert!(a.placed[0].1[0].cable_tag.starts_with("-W"), "{:?}", a.placed[0]);
    assert!(a.placed[1].1[0].device_tag.starts_with("-M"), "{:?}", a.placed[1]);
    assert_eq!(a.placed[2].1.len(), 2);
    compare(&s, &k, sheet, "a group of typicals");
}

#[test]
fn pipes_arrows_and_codes_of_a_principle_diagram_give_the_same_model_on_both_stores() {
    use kxsdk::api::principle::arrows::{place_arrow, place_label, route_pipe};
    use kxsdk::api::principle::media::{style, MEDIA};
    use kxsdk::api::wiring::linemode::LineMode;
    let (mut s, mut k, sheet, _p) = both("pipes");
    let hv = &MEDIA[0];
    let from = spot(&s, 0.0, 0.0);
    let to = [from[0] + 120.0, from[1] - 60.0];
    let st = style(hv);
    let a = route_pipe(&mut s, PAGE, from, to, &st, LineMode::Ortho, &[], 10.0);
    let b = route_pipe(&mut k, PAGE, from, to, &st, LineMode::Ortho, &[], 10.0);
    assert_eq!(a.len(), b.len(), "the same legs");
    assert!(!a.is_empty(), "a pipe was drawn");
    // an arrow and the short code on the first leg
    let (p, q) = (from, [to[0], from[1]]);
    let mid = [from[0] + 50.0, from[1]];
    let arrow = (place_arrow(&mut s, PAGE, hv, p, q, mid, true).is_some(), place_arrow(&mut k, PAGE, hv, p, q, mid, true).is_some());
    assert_eq!(arrow, (true, true));
    let code = (place_label(&mut s, PAGE, hv, p, q, mid).is_some(), place_label(&mut k, PAGE, hv, p, q, mid).is_some());
    assert_eq!(code, (true, true));
    compare(&s, &k, sheet, "pipe, arrow and code");
}
