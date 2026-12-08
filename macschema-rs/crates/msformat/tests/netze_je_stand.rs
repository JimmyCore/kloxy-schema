//! Netze einmal je Stand (Tempo-Plan P4, `docs/tempo-plan.md`): ohne Änderung dieselben Potentiale und derselbe
//! Kanalbericht, nach einer Änderung baut nur das geänderte Blatt sein Netz neu, und das Ergebnis ist dasselbe wie frisch
//! gerechnet. Am Beispielprojekt Mehrzweckhalle Nord.

mod common;
use common::copy_dir;
use msformat::session::nets::Potentials;
use msformat::session::{default_line_style, Session};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn project(tag: &str) -> Option<PathBuf> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    if !src.exists() {
        return None;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/netze-{tag}-{}", std::process::id())).join("Mehrzweckhalle_Nord.ewf");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src, &dir);
    Some(dir)
}

/// Die Potentiale als Vergleichswert: je Potential seine Blattnetze (Blatt, Leitungen, Punkte, Anschlüsse) und Namen.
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

/// Zwei Anschlüsse auf Blatt `page`, die auf verschiedenen Potentialen liegen: (Objekt, Ort) je Anschluss.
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
    let Some(dir) = project("gleich") else { return };
    let mut s = Session::open(&dir).unwrap();
    let a = s.potentials().unwrap();
    let b = s.potentials().unwrap();
    assert!(Arc::ptr_eq(&a, &b), "ohne Änderung dieselben Potentiale");
    let c1 = s.channel_report().unwrap();
    let c2 = s.channel_report().unwrap();
    assert!(Arc::ptr_eq(&c1, &c2), "ohne Änderung derselbe Kanalbericht");
    // Zugriff zum Ändern der Projektdatei: neuer Stand, die Blattnetze bleiben
    s.project_mut();
    let d = s.potentials().unwrap();
    assert!(!Arc::ptr_eq(&a, &d));
    assert!(a.graphs.iter().all(|(n, g)| Arc::ptr_eq(g, &d.graphs[n])), "kein Blatt geändert, kein Blattnetz neu");
    assert!(!Arc::ptr_eq(&c1, &s.channel_report().unwrap()), "der Kanalbericht folgt den Potentialen");
}

#[test]
fn a_change_rebuilds_only_its_page_and_matches_a_fresh_count() {
    let Some(dir) = project("aenderung") else { return };
    let mut s = Session::open(&dir).unwrap();
    let before = s.potentials().unwrap();
    let (page, [(pa, at_a), (pb, at_b)]) = before.graphs.keys().copied().filter_map(|p| two_pins(&before, p).map(|x| (p, x))).min_by_key(|(p, _)| *p).expect("ein Blatt mit zwei Potentialen");
    assert_ne!(before.of_object(page, pa), before.of_object(page, pb));
    let snap = s.snapshot();

    // eine Leitung verbindet die beiden Anschlüsse
    let style = default_line_style();
    s.add_line(page, at_a, at_b, &style).unwrap();
    let after = s.potentials().unwrap();
    assert_eq!(after.of_object(page, pa), after.of_object(page, pb), "die neue Leitung verbindet");
    for (n, g) in &before.graphs {
        assert_eq!(Arc::ptr_eq(g, &after.graphs[n]), *n != page, "nur Blatt {page} baut sein Netz neu (Blatt {n})");
    }

    // dasselbe frisch gerechnet: eine zweite Sitzung mit derselben Änderung
    let mut fresh = Session::open(&dir).unwrap();
    fresh.ensure_loaded(page).unwrap();
    fresh.add_line(page, at_a, at_b, &style).unwrap();
    assert_eq!(shape(&after), shape(&fresh.potentials().unwrap()));
    assert_eq!(s.check_connections().unwrap(), fresh.check_connections().unwrap());
    assert_eq!(s.channel_report().unwrap().findings.len(), fresh.channel_report().unwrap().findings.len());

    // Rückgängig: der alte Stand des Blatts gibt wieder die alten Potentiale
    s.restore(snap);
    let back = s.potentials().unwrap();
    assert_ne!(back.of_object(page, pa), back.of_object(page, pb));
    assert_eq!(shape(&back), shape(&before));
}

#[test]
fn a_page_marked_as_principle_diagram_has_no_nets() {
    let Some(dir) = project("prinzip") else { return };
    let mut s = Session::open(&dir).unwrap();
    let pot = s.potentials().unwrap();
    let page = *pot.graphs.iter().find(|(_, g)| !g.nets.is_empty()).expect("ein Blatt mit Netzen").0;
    s.sheet_kind_override.insert(page, true);
    assert!(s.potentials().unwrap().graphs[&page].nets.is_empty(), "Prinzipschema: keine Leitungen");
    s.sheet_kind_override.remove(&page);
    let again = s.potentials().unwrap();
    assert_eq!(shape(&again), shape(&pot));
}
