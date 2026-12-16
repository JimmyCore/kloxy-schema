//! The typical "Heizgruppe gemischt" on a real sheet (copy of the sample project).

use super::*;
use crate::principle::graph;
use crate::principle::ports::PortTable;
use kxcatalog::Author;
use kxewf::session::Session;

/// The pipe network of a page of an EWF session.
fn graph_of(s: &Session, page: i64, media: &crate::principle::media::MediaTable, ports: &PortTable, find: &dyn Fn(&str) -> Option<kxmodel::symbol::SymbolDefinition>) -> graph::PGraph {
    match s.model(page) {
        Some(m) => graph::build_from(page, &m, &s.devices(), &s.appearances(page), media, ports, find),
        None => graph::PGraph { page, ..Default::default() },
    }
}

fn catalog(name: &str) -> (std::path::PathBuf, Catalog) {
    let d = std::env::temp_dir().join(format!("sgpt_typ_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Catalog::init_with_seed(&d, &Author("test".into())).unwrap();
    (d.clone(), Catalog::open(&d))
}

#[test]
fn the_typical_is_data_that_fits_together() {
    // every part uses a company symbol with the ports the pipes ask for
    for t in all() {
        for p in &t.parts {
            assert!(company_symbol(p.symbol).is_some(), "{}", p.symbol);
        }
        for pipe in &t.pipes {
            for end in [pipe.from, pipe.to] {
                if let End::Port(key, k) = end {
                    let part = t.parts.iter().find(|p| p.key == key).unwrap_or_else(|| panic!("no part {key}"));
                    assert!(ports_of(part.symbol).len() > k, "{} has no port {k}", part.symbol);
                }
            }
            assert!(MediaTable::default().media.iter().any(|m| m.name == pipe.medium), "{}", pipe.medium);
        }
    }
}

#[test]
fn the_heating_group_is_placed_and_the_network_makes_sense() {
    let (_scratch, dir) = crate::testutil::sample("typical");
    let (cdir, cat) = catalog("heat");
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(102).unwrap();
    let mut doc = s.doc(102).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(90, doc, "Prinzip Heizgruppe").unwrap();
    let mut plant = PlantModel::default();
    let table = MediaTable::default();
    let t = heating_group_mixed();

    // an empty plant name is refused and changes nothing
    assert!(place(&mut s, 90, [100.0, 300.0], &t, " ", &mut plant, &cat, &table, &default_template()).is_err());
    assert!(plant.aggregates.is_empty());

    let placed = place(&mut s, 90, [100.0, 300.0], &t, "L01", &mut plant, &cat, &table, &default_template()).unwrap();
    // the aggregates: valve and pump, numbered in the plant, with text groups and marks
    assert_eq!(placed.aggregates, vec!["L01.RV01".to_string(), "L01.PU01".to_string()]);
    assert_eq!(plant.aggregates.len(), 2);
    assert_eq!(plant.princ_labels.len(), 2);
    assert!(plant.aggregates.iter().all(|a| !a.type_id.is_empty()), "the catalog types are linked: {:?}", plant.aggregates);
    assert!(!plant.dp_marks.is_empty(), "data point marks for the aggregates with data points");
    assert_eq!(placed.pipes, t.pipes.len());
    assert!(placed.objects.len() > 40, "{:?}", placed.objects);

    // a second group in the same plant gets the next numbers
    let again = place(&mut s, 90, [100.0, 100.0], &t, "L01", &mut plant, &cat, &table, &default_template()).unwrap();
    assert_eq!(again.aggregates, vec!["L01.RV02".to_string(), "L01.PU02".to_string()]);

    // the sheet is a principle sheet by its title; the network: two media, both ports of the pump
    // connected, flow arrows that agree, no pipe ends in the air
    let g = graph_of(&s, 90, &table, &PortTable::default(), &|_| None);
    let flow: Vec<&graph::PNet> = g.nets.iter().filter(|n| n.media.iter().any(|m| m == "Heizung Vorlauf")).collect();
    let back: Vec<&graph::PNet> = g.nets.iter().filter(|n| n.media.iter().any(|m| m == "Heizung Rücklauf")).collect();
    assert!(!flow.is_empty() && !back.is_empty(), "{:?}", g.nets.iter().map(|n| &n.media).collect::<Vec<_>>());
    assert!(g.nets.iter().all(|n| n.media.len() == 1), "no mixed media in a section: {:?}", g.nets.iter().map(|n| &n.media).collect::<Vec<_>>());
    assert!(g.free_ports.is_empty(), "every connection has a pipe: {:?}", g.free_ports);
    assert!(
        g.nets.iter().all(|n| n.open_ends.iter().all(|e| {
            // the free ends of the typical are its connections to the rest of the plant
            e[0] < 130.0 || e[0] > 540.0
        })),
        "{:?}",
        g.nets.iter().map(|n| &n.open_ends).collect::<Vec<_>>()
    );
    assert!(!g.findings.iter().any(|f| f.severity == kxmodel::connections::Severity::Error), "{:?}", g.findings);
    assert!(!g.findings.iter().any(|f| f.text.contains("gegeneinander") || f.text.contains("Fliesspfeil")), "{:?}", g.findings);
    assert!(!g.arrows.is_empty());
    // the return network has the tee: the bypass and both return pipes are one section
    assert!(back.iter().any(|n| n.lines.len() == 3 && n.ports.len() == 3), "{:?}", back.iter().map(|n| (n.lines.len(), n.ports.len())).collect::<Vec<_>>());
    // the model agrees with the drawing
    assert!(graph::check_model(&g, &plant).is_empty(), "{:?}", graph::check_model(&g, &plant));
    let _ = std::fs::remove_dir_all(cdir);
}

#[test]
fn every_typical_makes_a_clean_network() {
    let (_scratch, dir) = crate::testutil::sample("typical_all");
    let (cdir, cat) = catalog("all");
    let table = MediaTable::default();
    for (k, t) in all().into_iter().enumerate() {
        let mut s = Session::open(&dir).unwrap();
        s.ensure_loaded(102).unwrap();
        let mut doc = s.doc(102).unwrap().clone();
        doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
        let page = 91 + k as i64;
        s.add_page_doc(page, doc, &format!("Prinzip {}", t.name)).unwrap();
        let mut plant = PlantModel::default();
        let placed = place(&mut s, page, [100.0, 300.0], &t, "L01", &mut plant, &cat, &table, &default_template()).unwrap_or_else(|e| panic!("{}: {e}", t.name));
        let aggregates = t.parts.iter().filter(|p| p.aggregate.is_some()).count();
        assert_eq!(placed.aggregates.len(), aggregates, "{}", t.name);
        assert_eq!(plant.princ_labels.len(), aggregates, "{}", t.name);
        let g = graph_of(&s, page, &table, &PortTable::default(), &|_| None);
        let texts: Vec<String> = g.findings.iter().map(|f| format!("{:?} {}", f.severity, f.text)).collect();
        assert!(!g.findings.iter().any(|f| f.severity == kxmodel::connections::Severity::Error), "{}: {texts:?}", t.name);
        assert!(!g.findings.iter().any(|f| f.text.contains("gegeneinander") || f.text.contains("Fliesspfeil") || f.text.contains("Rohr ohne Medium")), "{}: {texts:?}", t.name);
        assert!(g.nets.iter().all(|n| n.media.len() == 1), "{}: one medium per section: {:?}", t.name, g.nets.iter().map(|n| &n.media).collect::<Vec<_>>());
        // every connection point has a pipe, except the discharge of a safety valve
        assert!(g.free_ports.iter().all(|p| p.label.contains("Sicherheit")), "{}: {:?}", t.name, g.free_ports.iter().map(|p| (&p.label, &p.name)).collect::<Vec<_>>());
        assert!(graph::check_model(&g, &plant).is_empty(), "{}: {:?}", t.name, graph::check_model(&g, &plant));
        assert!(!g.arrows.is_empty(), "{}", t.name);
        // the flow arrows lie on pipes
        assert!(g.arrows.iter().all(|a| a.line.is_some()), "{}", t.name);
    }
    let _ = std::fs::remove_dir_all(cdir);
}
