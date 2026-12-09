//! Nets once per state: without a change the same potentials and the same channel report; after a change only the
//! changed sheet rebuilds its net, and the result equals a fresh count. On the sample project Mehrzweckhalle Nord.

use kxewf::session::nets::Potentials;
use kxewf::session::{default_line_style, Session};
use kxmodel::{Origin, SheetKind};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The potentials as a comparable value: per potential its page nets (page, wires, dots, pins) and names.
fn shape(pot: &Potentials) -> BTreeSet<String> {
    let mut by: std::collections::BTreeMap<usize, Vec<String>> = Default::default();
    for ((page, k), id) in &pot.of_net {
        let net = &pot.graphs[page].nets[*k];
        let sorted = |v: &[kxmodel::ElementId]| v.iter().copied().collect::<BTreeSet<_>>();
        let pins: BTreeSet<(kxmodel::ElementId, &str)> = net.pins.iter().map(|p| (p.obj, p.name.as_str())).collect();
        by.entry(*id).or_default().push(format!("{page}:{:?}{:?}{pins:?}", sorted(&net.wires), sorted(&net.dots)));
    }
    by.into_iter()
        .map(|(id, mut nets)| {
            nets.sort();
            format!("{nets:?} {}", pot.name(id))
        })
        .collect()
}

/// Two pins on page `page` that lie on different potentials: (object, place) per pin.
fn two_pins(pot: &Potentials, page: i64) -> Option<[(kxmodel::ElementId, [f64; 2]); 2]> {
    let g = pot.graphs.get(&page)?;
    let mut found: Vec<(kxmodel::ElementId, [f64; 2])> = Vec::new();
    let mut seen = BTreeSet::new();
    for (k, net) in g.nets.iter().enumerate() {
        let Some(p) = net.pins.first() else { continue };
        if seen.insert(pot.of_net[&(page, k)]) {
            found.push((p.obj, p.pt));
        }
        if found.len() == 2 {
            return Some([found[0], found[1]]);
        }
    }
    None
}

#[test]
fn without_a_change_the_nets_and_the_channel_report_are_the_same() {
    let p = kxtest::Projekt::mehrzweckhalle("nets-same");
    let mut s = Session::open(p.path()).unwrap();
    let a = s.potentials().unwrap();
    let b = s.potentials().unwrap();
    assert!(Arc::ptr_eq(&a, &b), "without a change the same potentials");
    let c1 = s.channel_report().unwrap();
    let c2 = s.channel_report().unwrap();
    assert!(Arc::ptr_eq(&c1, &c2), "without a change the same channel report");
    // access to change the project file: a new state, the page nets stay
    s.project_mut();
    let d = s.potentials().unwrap();
    assert!(!Arc::ptr_eq(&a, &d));
    assert!(a.graphs.iter().all(|(n, g)| Arc::ptr_eq(g, &d.graphs[n])), "no page changed, no page net rebuilt");
    assert!(!Arc::ptr_eq(&c1, &s.channel_report().unwrap()), "the channel report follows the potentials");
}

#[test]
fn a_change_rebuilds_only_its_page_and_matches_a_fresh_count() {
    let p = kxtest::Projekt::mehrzweckhalle("nets-change");
    let mut s = Session::open(p.path()).unwrap();
    let before = s.potentials().unwrap();
    let (page, [(pa, at_a), (pb, at_b)]) = before.graphs.keys().copied().filter_map(|p| two_pins(&before, p).map(|x| (p, x))).min_by_key(|(p, _)| *p).expect("a page with two potentials");
    assert_ne!(before.of_object(page, pa), before.of_object(page, pb));
    let snap = s.snapshot();

    // a wire connects the two pins
    let style = default_line_style();
    s.add_line(page, at_a, at_b, &style).unwrap();
    let after = s.potentials().unwrap();
    assert_eq!(after.of_object(page, pa), after.of_object(page, pb), "the new wire connects");
    for (n, g) in &before.graphs {
        assert_eq!(Arc::ptr_eq(g, &after.graphs[n]), *n != page, "only page {page} rebuilds its net (page {n})");
    }

    // the same counted fresh: a second session with the same change
    let mut fresh = Session::open(p.path()).unwrap();
    fresh.ensure_loaded(page).unwrap();
    fresh.add_line(page, at_a, at_b, &style).unwrap();
    assert_eq!(shape(&after), shape(&fresh.potentials().unwrap()));
    assert_eq!(s.check_connections().unwrap(), fresh.check_connections().unwrap());
    assert_eq!(s.channel_report().unwrap().findings.len(), fresh.channel_report().unwrap().findings.len());

    // undo: the old state of the page gives the old potentials again
    s.restore(snap);
    let back = s.potentials().unwrap();
    assert_ne!(back.of_object(page, pa), back.of_object(page, pb));
    assert_eq!(shape(&back), shape(&before));
}

#[test]
fn a_page_marked_as_principle_diagram_has_no_nets() {
    let p = kxtest::Projekt::mehrzweckhalle("nets-principle");
    let mut s = Session::open(p.path()).unwrap();
    let pot = s.potentials().unwrap();
    let page = *pot.graphs.iter().find(|(_, g)| !g.nets.is_empty()).expect("a page with nets").0;
    s.sheet_kind_override.insert(page, SheetKind::Principle);
    let k = s.sheet_kind(page);
    assert_eq!((k.value, k.origin), (SheetKind::Principle, Origin::Set), "the choice counts as set");
    assert!(s.potentials().unwrap().graphs[&page].nets.is_empty(), "principle diagram: no wires");
    s.sheet_kind_override.remove(&page);
    assert_eq!(s.sheet_kind(page).origin, Origin::Estimated, "without a choice the kind is estimated again");
    let again = s.potentials().unwrap();
    assert_eq!(shape(&again), shape(&pot));
}
