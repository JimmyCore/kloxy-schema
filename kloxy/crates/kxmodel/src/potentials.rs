//! Potentials of a project: the page nets of all sheets joined across terminals, cable cores and interruption points.
//!
//! A store builds one [`PageGraph`] per sheet and tells what each placement is ([`PlacementFacts`]); the potentials
//! follow from both, the same for every format.

use crate::graph::{Dsu, PageGraph};
use crate::{Class, ElementId, Family, Placement, PlacementId, Role, Sheet};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// What the potentials need to know of a placement.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlacementFacts {
    pub class: Class,
    pub role: Role,
    /// the symbol family (`Kon_K`: a coil, `Ger_M`: a motor)
    pub family: Family,
    /// the main symbol of a part symbol (contact → coil), the counterpart a reference points to
    pub master: Option<PlacementId>,
    /// library name of the symbol ("Schliesser", "Öffner", "Schütz -11" …)
    pub name: String,
}

impl PlacementFacts {
    /// The facts of every placement of a sheet that is known to the project.
    pub fn of_sheet(sheet: &Sheet) -> impl Iterator<Item = (PlacementId, PlacementFacts)> + '_ {
        sheet.devices.iter().chain(&sheet.locked_devices).filter_map(PlacementFacts::of_placement)
    }

    fn of_placement(p: &Placement) -> Option<(PlacementId, PlacementFacts)> {
        Some((p.placement?, PlacementFacts { class: p.class, role: p.role, family: p.family.clone(), master: p.master, name: p.symbol_name.trim().to_string() }))
    }

    pub fn is_terminal(&self) -> bool {
        self.class == Class::Terminal
    }

    /// A cable or one of its cores.
    pub fn is_core(&self) -> bool {
        self.class == Class::Cable
    }

    /// An interruption point: a reference to a wire that goes on elsewhere (not the main symbol of a channel box).
    pub fn is_break(&self) -> bool {
        self.class.is_reference() && matches!(self.role, Role::Linked | Role::LinkedPart)
    }

    /// An I/O box of a PLC: a channel row of a card overview or an input or output reference.
    pub fn is_channel(&self) -> bool {
        matches!(self.role, Role::Linked | Role::LinkedPart) && matches!(self.class, Class::PlcModule | Class::PlcChannel)
    }

    /// Does the potential go through this symbol: a terminal, or a cable core with two connections?
    pub fn conducts_through(&self, pins: usize) -> bool {
        self.is_terminal() || (self.is_core() && pins == 2)
    }
}

/// Potentials of the whole project: page nets joined across objects and pages.
#[derive(Clone, Debug, Default)]
pub struct Potentials {
    /// page nets per page (shared with a cache; a principle schematic has an empty one)
    pub graphs: HashMap<i64, Arc<PageGraph>>,
    /// potential id per (page, page net)
    pub of_net: HashMap<(i64, usize), usize>,
    /// names per potential (connection names of interruption points, e.g. "L1")
    pub names: HashMap<usize, BTreeSet<String>>,
    /// connections of every symbol: placement -> [(page, page net, connection name)]
    pub sym_pins: HashMap<PlacementId, Vec<(i64, usize, String)>>,
    /// what every placement of the project is
    pub facts: HashMap<PlacementId, PlacementFacts>,
}

impl Potentials {
    /// Joins the page nets of `pages` (in page order) into potentials. A net continues through the symbols that conduct
    /// ([`PlacementFacts::conducts_through`]) and through an interruption point and the first connection of its master.
    pub fn build(pages: &[(i64, Arc<PageGraph>)], facts: HashMap<PlacementId, PlacementFacts>) -> Potentials {
        let graphs: HashMap<i64, Arc<PageGraph>> = pages.iter().map(|(n, g)| (*n, g.clone())).collect();
        let keys: Vec<(i64, usize)> = pages.iter().flat_map(|(n, g)| (0..g.nets.len()).map(move |k| (*n, k))).collect();
        let index: HashMap<(i64, usize), usize> = keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
        let mut dsu = Dsu::new(keys.len());
        let mut sym_pins: HashMap<PlacementId, Vec<(i64, usize, String)>> = HashMap::new();
        for (n, g) in pages {
            for (k, net) in g.nets.iter().enumerate() {
                for p in &net.pins {
                    sym_pins.entry(p.sym).or_default().push((*n, k, p.name.clone()));
                }
            }
        }
        let mut names: HashMap<usize, BTreeSet<String>> = HashMap::new();
        for (sym, pins) in &sym_pins {
            let Some(f) = facts.get(sym) else { continue };
            if f.conducts_through(pins.len()) {
                for w in pins.windows(2) {
                    dsu.union(index[&(w[0].0, w[0].1)], index[&(w[1].0, w[1].1)]);
                }
            }
            if f.is_break() {
                for (pg, k, name) in pins {
                    if !name.is_empty() {
                        names.entry(index[&(*pg, *k)]).or_default().insert(name.clone());
                    }
                }
                if let Some(other) = f.master.and_then(|m| sym_pins.get(&m)) {
                    if let (Some(a), Some(b)) = (pins.first(), other.first()) {
                        dsu.union(index[&(a.0, a.1)], index[&(b.0, b.1)]);
                    }
                }
            }
        }
        let mut of_net = HashMap::new();
        let mut root_names: HashMap<usize, BTreeSet<String>> = HashMap::new();
        for (i, k) in keys.iter().enumerate() {
            let r = dsu.find(i);
            of_net.insert(*k, r);
            if let Some(ns) = names.get(&i) {
                root_names.entry(r).or_default().extend(ns.iter().cloned());
            }
        }
        Potentials { graphs, of_net, names: root_names, sym_pins, facts }
    }

    /// Potential of object `obj` (wire, dot or connection) on page `page`.
    pub fn of_object(&self, page: i64, obj: ElementId) -> Option<usize> {
        let n = *self.graphs.get(&page)?.net_of_obj.get(&obj)?;
        self.of_net.get(&(page, n)).copied()
    }

    /// Wires and dots of potential `pot` on page `page`.
    pub fn objects_on(&self, pot: usize, page: i64) -> Vec<ElementId> {
        let Some(g) = self.graphs.get(&page) else { return vec![] };
        let mut v = Vec::new();
        for (n, net) in g.nets.iter().enumerate() {
            if self.of_net.get(&(page, n)) == Some(&pot) {
                v.extend(net.wires.iter().copied());
                v.extend(net.dots.iter().copied());
            }
        }
        // fixed order (the nets of a page come from a HashMap)
        v.sort_unstable();
        v
    }

    /// A single physical continuation between two specific wired sections.
    /// Matching potential labels alone do not identify a counterpart.
    pub fn continuation(&self, from: (i64, usize), to: (i64, usize)) -> Option<(PlacementId, PlacementId)> {
        if from.0 == to.0 {
            return None;
        }
        let left = self.graphs.get(&from.0)?.nets.get(from.1)?;
        let right = self.graphs.get(&to.0)?.nets.get(to.1)?;
        if left.wires.is_empty() || right.wires.is_empty() {
            return None;
        }
        let mut matches = left.pins.iter().filter_map(|pin| {
            let a = self.fact(pin.sym)?;
            let other = a.master?;
            let b = self.fact(other)?;
            if !a.is_break() || !b.is_break() || b.master != Some(pin.sym) {
                return None;
            }
            let [(_, _, name)] = self.sym_pins.get(&pin.sym)?.as_slice() else { return None };
            let [(page, net, peer)] = self.sym_pins.get(&other)?.as_slice() else { return None };
            ((*page, *net) == to && !name.trim().is_empty() && name == peer).then_some((pin.sym, other))
        });
        let pair = matches.next()?;
        matches.next().is_none().then_some(pair)
    }

    /// Pages that potential `pot` touches.
    pub fn pages_of(&self, pot: usize) -> BTreeSet<i64> {
        self.of_net.iter().filter(|(_, p)| **p == pot).map(|((pg, _), _)| *pg).collect()
    }

    /// Display name: "L1", "L1 / X1:3" … or empty.
    pub fn name(&self, pot: usize) -> String {
        self.names.get(&pot).map(|s| s.iter().cloned().collect::<Vec<_>>().join(" / ")).unwrap_or_default()
    }

    /// What placement `sym` is, when the project knows it.
    pub fn fact(&self, sym: PlacementId) -> Option<&PlacementFacts> {
        self.facts.get(&sym)
    }

    /// Library name of the symbol of `sym`, empty when none.
    pub fn name_of(&self, sym: PlacementId) -> &str {
        self.facts.get(&sym).map_or("", |f| f.name.as_str())
    }

    /// Root of the master chain (contact → block → coil).
    pub fn root_of(&self, sym: PlacementId) -> PlacementId {
        let mut s = sym;
        for _ in 0..6 {
            match self.facts.get(&s).and_then(|f| f.master) {
                Some(m) if m != s && self.facts.contains_key(&m) => s = m,
                _ => break,
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{GraphInput, PinRef, WirePiece};

    fn id(n: i64) -> PlacementId {
        PlacementId::from_i64(n)
    }

    fn pin(obj: u32, sym: i64, name: &str, pt: [f64; 2]) -> PinRef {
        PinRef { obj: ElementId::from_u32(obj), sym: id(sym), name: name.into(), pt, side: false }
    }

    /// A graph of one wire from pin `a` to pin `b`.
    fn wire(a: PinRef, b: PinRef, wire_id: u32) -> Arc<PageGraph> {
        let piece = WirePiece { id: ElementId::from_u32(wire_id), a: a.pt, b: b.pt, width: 1.0 };
        Arc::new(PageGraph::build(GraphInput { wires: vec![piece], pins: vec![a, b], ..Default::default() }))
    }

    fn fact(class: Class, role: Role, master: Option<i64>) -> PlacementFacts {
        PlacementFacts { class, role, master: master.map(id), ..Default::default() }
    }

    #[test]
    fn continuation_requires_two_wired_sections_and_reciprocal_references() {
        let left = wire(pin(1, 1, "A1", [0., 0.]), pin(2, 2, "R01", [0., 50.]), 10);
        let right = wire(pin(3, 3, "R01", [0., 0.]), pin(4, 4, "A2", [0., 50.]), 11);
        for peer in [None, Some(2), Some(4)] {
            let facts = HashMap::from([(id(2), fact(Class::Break, Role::Linked, Some(3))), (id(3), fact(Class::Break, Role::Linked, peer))]);
            let p = Potentials::build(&[(1, left.clone()), (2, right.clone())], facts);
            assert_eq!(p.continuation((1, 0), (2, 0)), (peer == Some(2)).then_some((id(2), id(3))));
            assert_eq!(p.continuation((2, 0), (1, 0)), (peer == Some(2)).then_some((id(3), id(2))));
        }
    }

    #[test]
    fn a_terminal_joins_the_nets_it_sits_on_and_an_interruption_point_joins_its_counterpart() {
        // sheet 1: coil 1 -- terminal 2 pin 1; sheet 2: terminal 2 pin 2 -- break 3 (master 4); sheet 3: break 4 -- motor 5
        let p1 = wire(pin(1, 1, "A1", [0.0, 0.0]), pin(2, 2, "1", [0.0, 50.0]), 10);
        let p2 = wire(pin(3, 2, "2", [0.0, 0.0]), pin(4, 3, "L1", [0.0, 50.0]), 11);
        let p3 = wire(pin(5, 4, "L1", [0.0, 0.0]), pin(6, 5, "U", [0.0, 50.0]), 12);
        let facts = HashMap::from([
            (id(1), fact(Class::Coil, Role::Main, None)),
            (id(2), fact(Class::Terminal, Role::Main, None)),
            (id(3), fact(Class::Break, Role::Linked, Some(4))),
            (id(4), fact(Class::Break, Role::Linked, None)),
            (id(5), fact(Class::Field(crate::FieldKind::Motor), Role::Main, None)),
        ]);
        let pot = Potentials::build(&[(1, p1), (2, p2), (3, p3)], facts);
        let of = |page: i64| pot.of_net[&(page, 0)];
        assert_eq!(of(1), of(2), "the terminal joins the wire before and behind it");
        assert_eq!(of(2), of(3), "the break joins the net of its counterpart");
        assert_eq!(pot.name(of(1)), "L1");
        assert_eq!(pot.pages_of(of(1)), BTreeSet::from([1, 2, 3]));
        assert_eq!(pot.root_of(id(3)), id(4));
        assert_eq!(pot.root_of(id(1)), id(1));
    }

    #[test]
    fn a_cable_conducts_only_with_two_connections() {
        let two = fact(Class::Cable, Role::Part, None);
        assert!(two.conducts_through(2) && !two.conducts_through(3));
        assert!(!fact(Class::Coil, Role::Main, None).conducts_through(2));
        assert!(fact(Class::Break, Role::LinkedPart, None).is_break());
        assert!(!fact(Class::Break, Role::Main, None).is_break());
        assert!(fact(Class::PlcChannel, Role::Linked, None).is_channel());
    }
}
