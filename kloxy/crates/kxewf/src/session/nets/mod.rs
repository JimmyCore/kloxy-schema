//! Net analysis ("Potentiale") and connection check ("Verbindungen prüfen").
//!
//! Connection rules (the same as EWF's, see `terminals.rs`):
//! * wires are `Obj Line`; wire ends meeting each other connect;
//! * a device connection (`sAns pt`) on a wire always connects (also in the
//!   middle of a wire);
//! * a wire end on the middle of another wire connects only where a
//!   junction dot (`Obj Point`) is drawn.
//!
//! Across objects and pages a potential continues through terminals
//! (`…Kle…`), two-pole cable cores (`…Kab…`) and interruption points
//! (`lAbb_*`, joined with their counterpart).
//!
//! **Once per state**: `Session::potentials` keeps the page nets per page and page state and the
//! potentials per project state. After a change only the changed page rebuilds its net; whoever asks afterwards
//! (follow-up, navigator, findings, I/O list) gets the same potentials.

use super::xref::master_of;
use super::Session;
use crate::doc::Doc;
use crate::project::rec_index;
use kxmodel::ElementId;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

mod check;
mod conductors;
mod potentials;
mod wiring;

pub use check::{Finding, Severity};
pub use conductors::conductors;
pub(crate) use potentials::NetCache;
pub use potentials::Potentials;
pub use wiring::{plan_wires_on, wire_geometry, WirePlan};

type Pt = (i64, i64);

fn key(p: [f64; 2]) -> Pt {
    ((p[0] * 10.0).round() as i64, (p[1] * 10.0).round() as i64)
}

fn unkey(p: Pt) -> [f64; 2] {
    [p.0 as f64 / 10.0, p.1 as f64 / 10.0]
}

/// p strictly between a and b on an axis parallel segment.
fn on_segment(p: Pt, a: Pt, b: Pt) -> bool {
    if a.0 == b.0 && p.0 == a.0 {
        return p.1 > a.1.min(b.1) && p.1 < a.1.max(b.1);
    }
    if a.1 == b.1 && p.1 == a.1 {
        return p.0 > a.0.min(b.0) && p.0 < a.0.max(b.0);
    }
    // diagonal wires: exact collinearity inside the bounding box
    let cross = (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    cross == 0 && p.0 > a.0.min(b.0) && p.0 < a.0.max(b.0) && p.1 > a.1.min(b.1) - 1 && p.1 < a.1.max(b.1) + 1
}

/// p lies at most `tol` (in key units, 0.1 pt) beside the segment a–b, also at its ends.
fn near_segment(p: Pt, a: Pt, b: Pt, tol: f64) -> bool {
    let (px, py, ax, ay, bx, by) = (p.0 as f64, p.1 as f64, a.0 as f64, a.1 as f64, b.0 as f64, b.1 as f64);
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (qx, qy) = (ax + t * dx - px, ay + t * dy - py);
    qx * qx + qy * qy <= tol * tol
}

struct Dsu(Vec<usize>);

impl Dsu {
    fn new(n: usize) -> Dsu {
        Dsu((0..n).collect())
    }
    fn find(&mut self, x: usize) -> usize {
        let mut r = x;
        while self.0[r] != r {
            r = self.0[r];
        }
        let mut c = x;
        while self.0[c] != r {
            let n = self.0[c];
            self.0[c] = r;
            c = n;
        }
        r
    }
    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.0[a.max(b)] = a.min(b);
        }
    }
    fn push(&mut self) -> usize {
        self.0.push(self.0.len());
        self.0.len() - 1
    }
}

/// A device connection on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct PinRef {
    /// the connection (`sAns`, or the `sPnt` of a terminal's second side)
    pub obj: ElementId,
    pub sym: kxmodel::PlacementId,
    pub name: String,
    pub pt: [f64; 2],
    /// the second side of a terminal (it may stay free)
    pub side: bool,
}

/// Wires, dots and device connections of one page that belong together.
#[derive(Clone, Debug, Default)]
pub struct PageNet {
    pub wires: Vec<ElementId>,
    pub dots: Vec<ElementId>,
    pub pins: Vec<PinRef>,
}

/// A wire of a page with its ends (0.1 pt precision).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seg {
    id: ElementId,
    a: Pt,
    b: Pt,
    /// line width in pt
    width: f64,
}

/// Nets of one page.
#[derive(Clone, Debug, Default)]
pub struct PageGraph {
    pub nets: Vec<PageNet>,
    pub net_of_obj: HashMap<ElementId, usize>,
    /// raw geometry for the checks
    segs: Vec<Seg>,
    dots: HashMap<Pt, ElementId>,
    pins: HashMap<Pt, Vec<PinRef>>,
    /// pass-through points (`sPnt` of a symbol that is not a terminal): a wire ends here without being open
    ports: HashMap<Pt, ElementId>,
    /// two pass-through points on one axis each: the wire continues behind the symbol (or its label)
    links: Vec<(Pt, Pt)>,
}

impl PageGraph {
    /// Number of wires that end at `p` (0.1 pt precision, like the nets).
    pub fn wire_ends_at(&self, p: [f64; 2]) -> usize {
        let k = key(p);
        self.segs.iter().filter(|s| s.a != s.b && (s.a == k || s.b == k)).count()
    }

    /// Number of wires that run through `p` (not at their ends).
    pub fn wires_through(&self, p: [f64; 2]) -> usize {
        let k = key(p);
        self.segs.iter().filter(|s| on_segment(k, s.a, s.b)).count()
    }

    /// A junction dot lies at `p`.
    pub fn has_dot(&self, p: [f64; 2]) -> bool {
        self.dots.contains_key(&key(p))
    }

    /// Number of device connections at `p`.
    pub fn pins_at(&self, p: [f64; 2]) -> usize {
        self.pins.get(&key(p)).map_or(0, |v| v.len())
    }
}

/// Wires are lines of at least 1 pt (solid, dashed or dash-dotted like PE);
/// short-dashed lines (`5_3`, mechanical links) and thin drawing lines are not.
/// Checked on the sample: every line that touches a connection is ≥ 1 pt and
/// not `5_3`.
pub fn is_wire(o: &crate::doc::Obj) -> bool {
    o.raw_kind() == "Line" && o.style.lsize() >= 0.99 && o.style.lkind().trim() != "5_3"
}

/// Builds the nets of a page.
pub fn page_graph(doc: &Doc) -> PageGraph {
    let mut g = PageGraph::default();
    collect(doc, &mut g);
    build_nets(&mut g);
    g
}

/// Wires, junction dots and device connections of a page (the raw geometry of a graph).
fn collect(doc: &Doc, g: &mut PageGraph) {
    let mut pnt = false;
    let ids: Vec<ElementId> = doc.ids().into_iter().map(ElementId::from_u32).collect();
    for (i, o) in doc.objects.iter().enumerate() {
        match o.raw_kind().as_str() {
            "sPnt" => pnt = true,
            "sAns" => {
                let (Some(s), Some(p)) = (o.raw_int("sym").filter(|s| *s > 0), o.raw_nums("pt").filter(|v| v.len() >= 2)) else { continue };
                let pt = [p[0], p[1]];
                g.pins.entry(key(pt)).or_default().push(PinRef { obj: ids[i], sym: crate::devices::placement_id(s), name: o.text().unwrap_or_default().trim().to_string(), pt, side: false });
            }
            "Line" if is_wire(o) => {
                if let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4) {
                    g.segs.push(Seg { id: ids[i], a: key([v[0], v[1]]), b: key([v[2], v[3]]), width: o.style.lsize() });
                }
            }
            "Point" => {
                if let Some(v) = o.raw_nums("pt").filter(|v| v.len() >= 2) {
                    g.dots.insert(key([v[0], v[1]]), ids[i]);
                }
            }
            _ => {}
        }
    }
    // `sPnt` in a symbol of the circuit diagram (measured on a real user schematic, compared with EWF output):
    // * terminal with one pin: `sPnt` is its second side (same name, same symbol number), wires end on both;
    // * else pass-through: the wire is interrupted at the symbol or label and continues behind it; two points
    //   on one axis belong together.
    if !pnt {
        return;
    }
    for (s, e) in doc.all_groups() {
        let objs = &doc.objects[s..=e];
        let pnts: Vec<(usize, [f64; 2])> =
            objs.iter().enumerate().filter(|(_, o)| o.raw_kind() == "sPnt").filter_map(|(i, o)| o.raw_nums("pt").filter(|v| v.len() >= 2).map(|p| (s + i, [p[0], p[1]]))).collect();
        if pnts.is_empty() {
            continue;
        }
        let terminal = objs.iter().any(|o| o.raw_kind() == "Symb" && o.raw_get("kind").is_some_and(|k| k.contains("Kle")));
        let mut ans = objs.iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| Some((o.raw_int("sym").filter(|s| *s > 0)?, o.text().unwrap_or_default().trim().to_string())));
        if let (true, Some((sym, name)), None) = (terminal, ans.next(), ans.next()) {
            for (i, pt) in pnts {
                g.pins.entry(key(pt)).or_default().push(PinRef { obj: ids[i], sym: crate::devices::placement_id(sym), name: name.clone(), pt, side: true });
            }
            continue;
        }
        let keys: Vec<Pt> = pnts.iter().map(|(_, p)| key(*p)).collect();
        for (k, (i, _)) in keys.iter().zip(&pnts) {
            g.ports.entry(*k).or_insert(ids[*i]);
        }
        let mut used = vec![false; keys.len()];
        for a in 0..keys.len() {
            if used[a] {
                continue;
            }
            let near = (0..keys.len())
                .filter(|b| *b != a && !used[*b] && (keys[*b].0 == keys[a].0 || keys[*b].1 == keys[a].1))
                .min_by_key(|b| (keys[*b].0 - keys[a].0).abs() + (keys[*b].1 - keys[a].1).abs());
            if let Some(b) = near {
                used[a] = true;
                used[b] = true;
                g.links.push((keys[a], keys[b]));
            }
        }
    }
}

/// The nets of a graph with raw geometry.
fn build_nets(g: &mut PageGraph) {
    // point ids
    let mut ids: HashMap<Pt, usize> = HashMap::new();
    let mut dsu = Dsu::new(0);
    let mut id = |p: Pt, dsu: &mut Dsu| *ids.entry(p).or_insert_with(|| dsu.push());
    let cut: Vec<Pt> = g.pins.keys().chain(g.dots.keys()).copied().collect();
    for &Seg { a, b, .. } in &g.segs {
        let ia = id(a, &mut dsu);
        let ib = id(b, &mut dsu);
        dsu.union(ia, ib);
        for &p in &cut {
            if on_segment(p, a, b) {
                let ip = id(p, &mut dsu);
                dsu.union(ia, ip);
            }
        }
    }
    // pass-through behind a symbol: both points are one wire
    for &(a, b) in &g.links {
        let ia = id(a, &mut dsu);
        let ib = id(b, &mut dsu);
        dsu.union(ia, ib);
    }
    for p in g.pins.keys().chain(g.dots.keys()) {
        id(*p, &mut dsu);
    }
    let mut net_of_root: HashMap<usize, usize> = HashMap::new();
    let mut net = |p: Pt, dsu: &mut Dsu, nets: &mut Vec<PageNet>| {
        let r = dsu.find(ids[&p]);
        *net_of_root.entry(r).or_insert_with(|| {
            nets.push(PageNet::default());
            nets.len() - 1
        })
    };
    for &Seg { id: i, a, .. } in &g.segs {
        let n = net(a, &mut dsu, &mut g.nets);
        g.nets[n].wires.push(i);
        g.net_of_obj.insert(i, n);
    }
    // in a fixed order (the model carries the nets and is compared)
    let mut dots: Vec<(Pt, ElementId)> = g.dots.iter().map(|(p, i)| (*p, *i)).collect();
    dots.sort();
    for (p, i) in dots {
        let n = net(p, &mut dsu, &mut g.nets);
        g.nets[n].dots.push(i);
        g.net_of_obj.insert(i, n);
    }
    let mut pin_keys: Vec<Pt> = g.pins.keys().copied().collect();
    pin_keys.sort();
    for p in pin_keys {
        let n = net(p, &mut dsu, &mut g.nets);
        for pin in g.pins[&p].clone() {
            g.net_of_obj.insert(pin.obj, n);
            g.nets[n].pins.push(pin);
        }
    }
}
