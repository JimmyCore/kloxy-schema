//! The potentials are built by the model from typed facts; on the sample project they equal what the EWF symbol kinds gave
//! before the builder moved there.

use kxewf::devices::placement_id;
use kxewf::project::rec_index;
use kxewf::session::xref::master_of;
use kxewf::session::Session;
use kxmodel::graph::Dsu;
use kxmodel::PlacementId;
use std::collections::{BTreeSet, HashMap};

/// Potential per (page, page net) and the names per potential.
type Joined = (HashMap<(i64, usize), usize>, HashMap<usize, BTreeSet<String>>);

/// The joining of the page nets as it was written against the kind strings of the symbol records.
fn from_kinds(s: &Session, pages: &[i64], pot: &kxmodel::Potentials) -> Joined {
    let p = s.project().expect("a project");
    let kinds: HashMap<PlacementId, String> = p.symbols().map(|r| (placement_id(rec_index(r)), r.get_str("kind").unwrap_or_default().trim().to_string())).collect();
    let masters: HashMap<PlacementId, PlacementId> = p.symbols().filter_map(|r| Some((placement_id(rec_index(r)), placement_id(master_of(r)?)))).collect();
    let keys: Vec<(i64, usize)> = pages.iter().flat_map(|n| (0..pot.graphs[n].nets.len()).map(move |k| (*n, k))).collect();
    let index: HashMap<(i64, usize), usize> = keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
    let mut dsu = Dsu::new(keys.len());
    let mut names: HashMap<usize, BTreeSet<String>> = HashMap::new();
    for (sym, pins) in &pot.sym_pins {
        let kind = kinds.get(sym).map(|k| k.as_str()).unwrap_or("");
        if kind.contains("Kle") || (kind.contains("Kab") && pins.len() == 2) {
            for w in pins.windows(2) {
                dsu.union(index[&(w[0].0, w[0].1)], index[&(w[1].0, w[1].1)]);
            }
        }
        if kind.to_ascii_lowercase().starts_with("labb") {
            for (pg, k, name) in pins.iter().filter(|p| !p.2.is_empty()) {
                names.entry(index[&(*pg, *k)]).or_default().insert(name.clone());
            }
            if let (Some(a), Some(b)) = (pins.first(), masters.get(sym).and_then(|m| pot.sym_pins.get(m)).and_then(|o| o.first())) {
                dsu.union(index[&(a.0, a.1)], index[&(b.0, b.1)]);
            }
        }
    }
    let mut of_net = HashMap::new();
    let mut by_root: HashMap<usize, BTreeSet<String>> = HashMap::new();
    for (i, k) in keys.iter().enumerate() {
        let r = dsu.find(i);
        of_net.insert(*k, r);
        if let Some(n) = names.get(&i) {
            by_root.entry(r).or_default().extend(n.iter().cloned());
        }
    }
    (of_net, by_root)
}

#[test]
fn the_model_joins_the_page_nets_of_every_sheet_as_the_symbol_kinds_did() {
    let p = kxtest::Projekt::mehrzweckhalle("pot-builder");
    let mut s = Session::open(p.path()).unwrap();
    let pot = s.potentials().unwrap();
    let pages: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    let (of_net, names) = from_kinds(&s, &pages, &pot);
    assert_eq!(pot.of_net, of_net);
    assert_eq!(pot.names, names);
    // the sample is no trivial case: potentials that run over several sheets, and named ones
    let spans = pot.of_net.values().filter(|id| pot.pages_of(**id).len() > 1).count();
    assert!(spans > 3, "potentials over several sheets: {spans}");
    assert!(pot.names.values().any(|n| n.contains("L1")), "the supply is named: {:?}", pot.names);
    // every symbol of the project is known with what the potentials ask of it
    let known = s.devices().placements().len();
    assert_eq!(pot.facts.len(), known);
    let terminals = pot.facts.values().filter(|f| f.is_terminal()).count();
    assert_eq!(terminals, s.devices().placements().iter().filter(|p| p.class == kxmodel::Class::Terminal).count());
}
