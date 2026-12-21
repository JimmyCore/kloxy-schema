//! Nets of a sheet from its geometry: which wires, junctions and device pins belong together.
//!
//! A store fills a [`GraphInput`] (wire pieces, junction dots, pins, pass-through points) and builds a [`PageGraph`]
//! from it; the graph holds the nets and the raw geometry the checks and the wire tools need. [`conductors`] turns a
//! graph into the conductors and nets of a [`crate::Sheet`].
//!
//! Connection rules:
//! * wire ends that meet connect;
//! * a pin on a wire always connects, also in the middle of the wire;
//! * a wire end on the middle of another wire connects only where a junction dot is drawn;
//! * the two pass-through points of a symbol that belong together join the wires behind each other.
//!
//! Points are compared with 0.1 pt precision ([`key`]).

use crate::{Conductor, ElementId, End, Net, PlacementId, P};
use std::collections::{HashMap, HashSet, VecDeque};

/// A point in key units (0.1 pt): equal keys are the same point.
pub type Pt = (i64, i64);

/// Largest key value (2^29, some 50 million pt: far beyond any sheet). A point from a crafted file lies inside, so
/// that products of key differences cannot overflow.
const KEY_LIMIT: f64 = 536_870_912.0;

/// The key of a point (rounded to 0.1 pt, held to `±KEY_LIMIT`; not a number is 0).
pub fn key(p: P) -> Pt {
    let k = |v: f64| (v * 10.0).round().clamp(-KEY_LIMIT, KEY_LIMIT) as i64;
    (k(p[0]), k(p[1]))
}

/// The point of a key.
pub fn unkey(p: Pt) -> P {
    [p.0 as f64 / 10.0, p.1 as f64 / 10.0]
}

/// `p` strictly between `a` and `b` on the segment (exact for axis parallel segments, collinear inside the box otherwise).
pub fn on_segment(p: Pt, a: Pt, b: Pt) -> bool {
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

/// `p` lies at most `tol` (in key units, 0.1 pt) beside the segment `a`–`b`, also at its ends.
pub fn near_segment(p: Pt, a: Pt, b: Pt, tol: f64) -> bool {
    let (px, py, ax, ay, bx, by) = (p.0 as f64, p.1 as f64, a.0 as f64, a.1 as f64, b.0 as f64, b.1 as f64);
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (qx, qy) = (ax + t * dx - px, ay + t * dy - py);
    qx * qx + qy * qy <= tol * tol
}

/// Union-find over indices; the smaller index stays the root.
pub struct Dsu(Vec<usize>);

impl Dsu {
    pub fn new(n: usize) -> Dsu {
        Dsu((0..n).collect())
    }

    /// The root of `x`.
    pub fn find(&mut self, x: usize) -> usize {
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

    /// Joins the sets of `a` and `b`.
    pub fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.0[a.max(b)] = a.min(b);
        }
    }

    /// Adds a new element in a set of its own and returns its index.
    pub fn push(&mut self) -> usize {
        self.0.push(self.0.len());
        self.0.len() - 1
    }
}

/// A device connection (pin) on a sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct PinRef {
    /// the pin (for a terminal also its second side)
    pub obj: ElementId,
    pub sym: PlacementId,
    pub name: String,
    pub pt: P,
    /// the second side of a terminal (it may stay free)
    pub side: bool,
}

/// Wires, dots and pins of one sheet that belong together.
#[derive(Clone, Debug, Default)]
pub struct PageNet {
    pub wires: Vec<ElementId>,
    pub dots: Vec<ElementId>,
    pub pins: Vec<PinRef>,
}

/// A wire piece of a sheet with its ends (0.1 pt precision).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seg {
    pub id: ElementId,
    pub a: Pt,
    pub b: Pt,
    /// line width in pt
    pub width: f64,
}

/// A wire piece as a store knows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WirePiece {
    pub id: ElementId,
    pub a: P,
    pub b: P,
    /// line width in pt
    pub width: f64,
}

/// What a store reads from its sheet: the raw geometry of a graph.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GraphInput {
    /// wire pieces, in drawing order (the order of nets and conductors follows it)
    pub wires: Vec<WirePiece>,
    /// junction dots; a later dot at the same point replaces an earlier one
    pub dots: Vec<(P, ElementId)>,
    /// pins, in order
    pub pins: Vec<PinRef>,
    /// pass-through points: a wire ends here without being open; the first one at a point counts
    pub ports: Vec<(P, ElementId)>,
    /// pairs of pass-through points where the wire continues behind the symbol (see [`pair_ports`])
    pub links: Vec<(P, P)>,
}

/// Pairs the pass-through points of one symbol: each point joins the nearest unpaired one on the same axis (same x or
/// same y); a point without a partner stays single.
pub fn pair_ports(points: &[P]) -> Vec<(P, P)> {
    let keys: Vec<Pt> = points.iter().map(|p| key(*p)).collect();
    let mut used = vec![false; keys.len()];
    let mut out = Vec::new();
    for a in 0..keys.len() {
        if used[a] {
            continue;
        }
        let near =
            (0..keys.len()).filter(|b| *b != a && !used[*b] && (keys[*b].0 == keys[a].0 || keys[*b].1 == keys[a].1)).min_by_key(|b| (keys[*b].0 - keys[a].0).abs() + (keys[*b].1 - keys[a].1).abs());
        if let Some(b) = near {
            used[a] = true;
            used[b] = true;
            out.push((points[a], points[b]));
        }
    }
    out
}

/// Nets of one sheet.
#[derive(Clone, Debug, Default)]
pub struct PageGraph {
    pub nets: Vec<PageNet>,
    pub net_of_obj: HashMap<ElementId, usize>,
    /// raw geometry for the checks
    pub segs: Vec<Seg>,
    pub dots: HashMap<Pt, ElementId>,
    pub pins: HashMap<Pt, Vec<PinRef>>,
    /// pass-through points: a wire ends here without being open
    pub ports: HashMap<Pt, ElementId>,
    /// two pass-through points on one axis each: the wire continues behind the symbol (or its label)
    pub links: Vec<(Pt, Pt)>,
}

impl PageGraph {
    /// The raw geometry of `input` without nets (one cheap pass; enough for the wire tools).
    pub fn geometry(input: GraphInput) -> PageGraph {
        let mut g = PageGraph::default();
        for w in input.wires {
            g.segs.push(Seg { id: w.id, a: key(w.a), b: key(w.b), width: w.width });
        }
        for (p, id) in input.dots {
            g.dots.insert(key(p), id);
        }
        for pin in input.pins {
            g.pins.entry(key(pin.pt)).or_default().push(pin);
        }
        for (p, id) in input.ports {
            g.ports.entry(key(p)).or_insert(id);
        }
        g.links = input.links.into_iter().map(|(a, b)| (key(a), key(b))).collect();
        g
    }

    /// The graph of `input` with its nets.
    pub fn build(input: GraphInput) -> PageGraph {
        let mut g = PageGraph::geometry(input);
        g.build_nets();
        g
    }

    /// Number of wires that end at `p` (0.1 pt precision, like the nets).
    pub fn wire_ends_at(&self, p: P) -> usize {
        let k = key(p);
        self.segs.iter().filter(|s| s.a != s.b && (s.a == k || s.b == k)).count()
    }

    /// Number of wires that run through `p` (not at their ends).
    pub fn wires_through(&self, p: P) -> usize {
        let k = key(p);
        self.segs.iter().filter(|s| on_segment(k, s.a, s.b)).count()
    }

    /// A junction dot lies at `p`.
    pub fn has_dot(&self, p: P) -> bool {
        self.dots.contains_key(&key(p))
    }

    /// Number of pins at `p`.
    pub fn pins_at(&self, p: P) -> usize {
        self.pins.get(&key(p)).map_or(0, |v| v.len())
    }

    /// Wire segments (x0, y0, x1, y1) of net `k`.
    pub fn net_segments(&self, k: usize) -> Vec<[f64; 4]> {
        let Some(net) = self.nets.get(k) else { return vec![] };
        self.segs
            .iter()
            .filter(|s| net.wires.contains(&s.id))
            .map(|s| {
                let (a, b) = (unkey(s.a), unkey(s.b));
                [a[0], a[1], b[0], b[1]]
            })
            .collect()
    }

    /// Joins the raw geometry into nets (`nets`, `net_of_obj`).
    pub fn build_nets(&mut self) {
        let g = self;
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
}

/// Junction points for the wires `new` among the wires of the graph plus `extra` (sorted, without doubles); the rule
/// behind `auto_junctions`. `extra_dots`: dots set in the meantime.
pub fn junction_points(g: &PageGraph, extra: &[Seg], extra_dots: &HashSet<Pt>, new: &[ElementId]) -> Vec<Pt> {
    let all = || g.segs.iter().chain(extra.iter());
    // wire ends at a point (counted only for the few ends of the new wires, no map of the whole page)
    let ends_at = |p: Pt| all().filter(|s| s.a != s.b && (s.a == p || s.b == p)).count();
    let free = |p: &Pt| !g.dots.contains_key(p) && !extra_dots.contains(p) && !g.pins.contains_key(p);
    let mut add: Vec<Pt> = Vec::new();
    for &Seg { id: i, a, b, .. } in all().filter(|s| new.contains(&s.id)) {
        if a == b {
            continue;
        }
        for e in [a, b] {
            let t = all().any(|s| s.id != i && on_segment(e, s.a, s.b));
            if free(&e) && (t || ends_at(e) >= 3) {
                add.push(e);
            }
        }
        for &Seg { id: j, a: c, b: d, .. } in all() {
            if j == i {
                continue;
            }
            for e in [c, d] {
                if free(&e) && on_segment(e, a, b) {
                    add.push(e);
                }
            }
        }
    }
    add.sort();
    add.dedup();
    add
}

/// Conductors and nets of a sheet from its graph: the pieces of a conductor meet at smooth bends (exactly two ends, no
/// pin, no junction, no pass-through point, no wire running through there); at every other point a conductor ends, and
/// what is there is its end. Nets and their parts are those of the graph.
pub fn conductors(g: &PageGraph) -> (Vec<Conductor>, Vec<Net>, HashMap<ElementId, usize>) {
    let mut ends: HashMap<Pt, Vec<(usize, bool)>> = HashMap::new();
    for (k, s) in g.segs.iter().enumerate() {
        if s.a != s.b {
            ends.entry(s.a).or_default().push((k, false));
            ends.entry(s.b).or_default().push((k, true));
        }
    }
    let through = |p: Pt| g.segs.iter().find(|s| on_segment(p, s.a, s.b)).map(|s| s.id);
    let bend = |p: Pt| ends.get(&p).is_some_and(|v| v.len() == 2) && !g.pins.contains_key(&p) && !g.dots.contains_key(&p) && !g.ports.contains_key(&p) && through(p).is_none();
    let link = |p: Pt| {
        g.links
            .iter()
            .find_map(|(a, b)| {
                if *a == p {
                    Some(*b)
                } else if *b == p {
                    Some(*a)
                } else {
                    None
                }
            })
            .and_then(|q| g.ports.get(&q).copied())
    };
    let end_at = |p: Pt| {
        if let Some(pin) = g.pins.get(&p).and_then(|v| v.first()) {
            End::Pin(pin.obj)
        } else if let Some(d) = g.dots.get(&p) {
            End::Junction(*d)
        } else if let Some(port) = g.ports.get(&p) {
            End::Through { port: *port, to: link(p) }
        } else if ends.get(&p).is_some_and(|v| v.len() >= 2) {
            End::Joint
        } else if let Some(w) = through(p) {
            End::OnWire(w)
        } else {
            End::Free
        }
    };
    let mut seen = vec![false; g.segs.len()];
    let mut out: Vec<Conductor> = Vec::new();
    for k in 0..g.segs.len() {
        if seen[k] {
            continue;
        }
        seen[k] = true;
        let s = g.segs[k];
        // from the piece onward to both sides across smooth bends
        let mut wires = VecDeque::from([s.id]);
        let mut path = VecDeque::from([s.a, s.b]);
        for forward in [true, false] {
            loop {
                let p = if forward { *path.back().unwrap() } else { *path.front().unwrap() };
                if s.a == s.b || !bend(p) {
                    break;
                }
                let Some(&(n, at_b)) = ends[&p].iter().find(|(n, _)| !seen[*n]) else { break };
                seen[n] = true;
                let t = g.segs[n];
                let far = if at_b { t.a } else { t.b };
                if forward {
                    wires.push_back(t.id);
                    path.push_back(far);
                } else {
                    wires.push_front(t.id);
                    path.push_front(far);
                }
            }
        }
        let path: Vec<Pt> = path.into();
        let wires: Vec<ElementId> = wires.into();
        // what connects in the middle of a piece
        let mut taps: Vec<End> = Vec::new();
        for w in path.windows(2) {
            for (p, v) in &g.pins {
                if on_segment(*p, w[0], w[1]) {
                    taps.extend(v.iter().map(|x| End::Pin(x.obj)));
                }
            }
            for (p, d) in &g.dots {
                if on_segment(*p, w[0], w[1]) {
                    taps.push(End::Junction(*d));
                }
            }
        }
        taps.sort_by_key(|t| match t {
            End::Pin(x) | End::Junction(x) => *x,
            _ => ElementId::default(),
        });
        let (first, last) = (path[0], path[path.len() - 1]);
        let net = g.net_of_obj.get(&s.id).copied().unwrap_or(0);
        out.push(Conductor { id: wires[0], wires, path: path.iter().map(|p| unkey(*p)).collect(), a: end_at(first), b: end_at(last), taps, net, attrs: Default::default() });
    }
    let mut nets: Vec<Net> = g
        .nets
        .iter()
        .map(|n| {
            let mut pins: Vec<ElementId> = n.pins.iter().map(|p| p.obj).collect();
            pins.sort();
            pins.dedup();
            Net { conductors: Vec::new(), wires: n.wires.clone(), junctions: n.dots.clone(), pins, potential: None }
        })
        .collect();
    for (i, c) in out.iter().enumerate() {
        if let Some(n) = nets.get_mut(c.net) {
            n.conductors.push(i);
        }
    }
    (out, nets, g.net_of_obj.clone())
}

/// Is `p` strictly inside the axis-parallel piece `a`-`b`?
fn strictly_inside(p: P, a: P, b: P) -> bool {
    const EPS: f64 = 0.01;
    if (a[0] - b[0]).abs() < EPS && (p[0] - a[0]).abs() < EPS {
        let (lo, hi) = (a[1].min(b[1]), a[1].max(b[1]));
        return p[1] > lo + EPS && p[1] < hi - EPS;
    }
    if (a[1] - b[1]).abs() < EPS && (p[1] - a[1]).abs() < EPS {
        let (lo, hi) = (a[0].min(b[0]), a[0].max(b[0]));
        return p[0] > lo + EPS && p[0] < hi - EPS;
    }
    false
}

/// Line pieces to join when a device in a wire goes: two pieces (`lines`, in drawing order) that end on two different
/// removed pins, all four points on one axis, the pins between the far ends. The first of a pair gets both far ends,
/// the second goes. Gives (first, second, new ends) by place in `lines`.
pub fn gap_joins(lines: &[(P, P)], removed_pins: &[P]) -> Vec<(usize, usize, (P, P))> {
    if removed_pins.len() < 2 {
        return Vec::new();
    }
    const EPS: f64 = 0.01;
    // pieces ending on a removed pin: (place, far end, pin)
    let ends: Vec<(usize, P, P)> = lines
        .iter()
        .enumerate()
        .filter_map(
            |(i, (a, b))| {
                if let Some(p) = removed_pins.iter().find(|p| crate::same(**p, *a)) {
                    Some((i, *b, *p))
                } else {
                    removed_pins.iter().find(|p| crate::same(**p, *b)).map(|p| (i, *a, *p))
                }
            },
        )
        .collect();
    let mut joins = Vec::new();
    let mut used = HashSet::new();
    for (x, (i, fi, pi)) in ends.iter().enumerate() {
        for (j, fj, pj) in ends.iter().skip(x + 1) {
            if used.contains(i) || used.contains(j) || crate::same(*pi, *pj) {
                continue;
            }
            let vertical = [fi, pi, pj, fj].iter().all(|p| (p[0] - fi[0]).abs() < EPS);
            let horizontal = [fi, pi, pj, fj].iter().all(|p| (p[1] - fi[1]).abs() < EPS);
            if (vertical || horizontal) && strictly_inside(*pi, *fi, *fj) && strictly_inside(*pj, *fi, *fj) {
                joins.push((*i, *j, (*fi, *fj)));
                used.insert(*i);
                used.insert(*j);
            }
        }
    }
    joins
}

/// A wire that a device cuts: the wire `idx` as it is now (`whole`) and the two parts that remain when the piece between
/// the outermost pins on it is removed.
#[derive(Clone, Debug, PartialEq)]
pub struct WireSplit {
    pub idx: usize,
    pub whole: [f64; 4],
    pub first: [f64; 4],
    pub second: [f64; 4],
}

/// Which of `wires` (a key and the line) a device with pins `pins` cuts: a wire is cut when at least two pins lie strictly
/// inside it on its axis; the piece between the pins nearest to its ends goes. Placing a device and its preview follow
/// this one rule; [`gap_joins`] closes the gap again when the device goes.
pub fn plan_break_wires(wires: impl IntoIterator<Item = (usize, [f64; 4])>, pins: &[P]) -> Vec<WireSplit> {
    let mut out = Vec::new();
    if pins.len() < 2 {
        return out;
    }
    for (i, v) in wires {
        let (a, b) = ([v[0], v[1]], [v[2], v[3]]);
        let on: Vec<P> = pins.iter().copied().filter(|p| strictly_inside(*p, a, b)).collect();
        if on.len() < 2 {
            continue;
        }
        let d = |p: P, q: P| (p[0] - q[0]).abs() + (p[1] - q[1]).abs();
        let nearest = |end: P| on.iter().copied().min_by(|x, y| d(*x, end).total_cmp(&d(*y, end)));
        let (Some(pa), Some(pb)) = (nearest(a), nearest(b)) else { continue };
        if crate::same(pa, pb) {
            continue;
        }
        out.push(WireSplit { idx: i, whole: v, first: [a[0], a[1], pa[0], pa[1]], second: [pb[0], pb[1], b[0], b[1]] });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_cuts_a_wire_where_two_of_its_pins_lie_inside_it() {
        let pins = [[50.0, 10.0], [50.0, 30.0], [80.0, 20.0]];
        let wires = [(0, [50.0, 0.0, 50.0, 40.0]), (1, [0.0, 20.0, 100.0, 20.0]), (2, [50.0, 10.0, 50.0, 30.0])];
        let cuts = plan_break_wires(wires, &pins);
        assert_eq!(cuts, vec![WireSplit { idx: 0, whole: [50.0, 0.0, 50.0, 40.0], first: [50.0, 0.0, 50.0, 10.0], second: [50.0, 30.0, 50.0, 40.0] }]);
        assert!(plan_break_wires([(0, [50.0, 0.0, 50.0, 40.0])], &pins[..1]).is_empty(), "one pin cuts nothing");
    }

    #[test]
    fn a_gap_left_by_a_device_closes_only_on_one_axis() {
        // a device with pins at y 40 and 60 sat in a vertical wire; a third piece leaves sideways
        let lines = [([0.0, 0.0], [0.0, 40.0]), ([0.0, 100.0], [0.0, 60.0]), ([0.0, 60.0], [30.0, 60.0])];
        let joins = gap_joins(&lines, &[[0.0, 40.0], [0.0, 60.0]]);
        assert_eq!(joins, vec![(0, 1, ([0.0, 0.0], [0.0, 100.0]))]);
        assert!(gap_joins(&lines, &[[0.0, 40.0]]).is_empty(), "one pin closes nothing");
    }

    fn id(n: u32) -> ElementId {
        ElementId::from_u32(n)
    }

    fn wire(n: u32, a: P, b: P) -> WirePiece {
        WirePiece { id: id(n), a, b, width: 0.5 }
    }

    fn pin(n: u32, sym: i64, name: &str, pt: P) -> PinRef {
        PinRef { obj: id(n), sym: PlacementId::from_i64(sym), name: name.into(), pt, side: false }
    }

    fn net_of(g: &PageGraph, n: u32) -> usize {
        g.net_of_obj[&id(n)]
    }

    #[test]
    fn ends_that_meet_connect() {
        let g = PageGraph::build(GraphInput { wires: vec![wire(1, [0.0, 0.0], [10.0, 0.0]), wire(2, [10.0, 0.0], [10.0, 10.0]), wire(3, [50.0, 0.0], [60.0, 0.0])], ..Default::default() });
        assert_eq!(g.nets.len(), 2);
        assert_eq!(net_of(&g, 1), net_of(&g, 2));
        assert_ne!(net_of(&g, 1), net_of(&g, 3));
        assert_eq!(g.nets[net_of(&g, 1)].wires, vec![id(1), id(2)]);
    }

    #[test]
    fn a_pin_in_the_middle_of_a_wire_connects() {
        let g = PageGraph::build(GraphInput { wires: vec![wire(1, [0.0, 0.0], [20.0, 0.0])], pins: vec![pin(5, 1, "1", [10.0, 0.0])], ..Default::default() });
        assert_eq!(g.nets.len(), 1);
        assert_eq!(g.nets[0].pins.len(), 1);
        assert_eq!(net_of(&g, 5), net_of(&g, 1));
    }

    #[test]
    fn a_wire_end_on_another_wire_connects_only_with_a_dot() {
        let wires = vec![wire(1, [0.0, 0.0], [20.0, 0.0]), wire(2, [10.0, 0.0], [10.0, 10.0])];
        let apart = PageGraph::build(GraphInput { wires: wires.clone(), ..Default::default() });
        assert_eq!(apart.nets.len(), 2);
        assert_ne!(net_of(&apart, 1), net_of(&apart, 2));
        let joined = PageGraph::build(GraphInput { wires, dots: vec![([10.0, 0.0], id(9))], ..Default::default() });
        assert_eq!(joined.nets.len(), 1);
        assert_eq!(net_of(&joined, 1), net_of(&joined, 2));
        assert_eq!(joined.nets[0].dots, vec![id(9)]);
        assert_eq!(net_of(&joined, 9), net_of(&joined, 1));
    }

    #[test]
    fn linked_pass_through_points_join_two_wires() {
        let ports = vec![([10.0, 0.0], id(20)), ([30.0, 0.0], id(21))];
        let links = pair_ports(&[[10.0, 0.0], [30.0, 0.0]]);
        assert_eq!(links, vec![([10.0, 0.0], [30.0, 0.0])]);
        let wires = vec![wire(1, [0.0, 0.0], [10.0, 0.0]), wire(2, [30.0, 0.0], [40.0, 0.0])];
        let apart = PageGraph::build(GraphInput { wires: wires.clone(), ports: ports.clone(), ..Default::default() });
        assert_ne!(net_of(&apart, 1), net_of(&apart, 2));
        let joined = PageGraph::build(GraphInput { wires, ports, links, ..Default::default() });
        assert_eq!(net_of(&joined, 1), net_of(&joined, 2));
    }

    #[test]
    fn ports_pair_with_the_nearest_on_one_axis() {
        // the third point has no partner on its axis once the first two are paired
        let pairs = pair_ports(&[[0.0, 0.0], [50.0, 0.0], [10.0, 0.0], [99.0, 99.0]]);
        assert_eq!(pairs, vec![([0.0, 0.0], [10.0, 0.0])]);
    }

    #[test]
    fn conductors_run_across_smooth_bends_and_end_at_pins() {
        let g = PageGraph::build(GraphInput {
            wires: vec![wire(1, [0.0, 0.0], [10.0, 0.0]), wire(2, [10.0, 0.0], [10.0, 10.0]), wire(3, [10.0, 10.0], [30.0, 10.0])],
            pins: vec![pin(5, 1, "1", [0.0, 0.0]), pin(6, 2, "2", [30.0, 10.0])],
            ..Default::default()
        });
        let (cs, nets, index) = conductors(&g);
        assert_eq!(cs.len(), 1);
        let c = &cs[0];
        assert_eq!(c.wires, vec![id(1), id(2), id(3)]);
        assert_eq!(c.path, vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [30.0, 10.0]]);
        assert_eq!((c.a, c.b), (End::Pin(id(5)), End::Pin(id(6))));
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].conductors, vec![0]);
        assert_eq!(nets[0].pins, vec![id(5), id(6)]);
        assert_eq!(index[&id(2)], 0);
    }

    #[test]
    fn a_junction_ends_conductors_and_taps_a_wire() {
        // a rail with a branch: the rail is cut at nothing, the branch ends on the junction
        let g = PageGraph::build(GraphInput { wires: vec![wire(1, [0.0, 0.0], [20.0, 0.0]), wire(2, [10.0, 0.0], [10.0, 10.0])], dots: vec![([10.0, 0.0], id(9))], ..Default::default() });
        let (cs, nets, _) = conductors(&g);
        assert_eq!(cs.len(), 2);
        assert_eq!(cs[0].a, End::Free);
        assert_eq!(cs[0].taps, vec![End::Junction(id(9))]);
        assert_eq!((cs[1].a, cs[1].b), (End::Junction(id(9)), End::Free));
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].junctions, vec![id(9)]);
    }

    #[test]
    fn a_joint_and_a_branch_without_a_dot_are_told_apart() {
        // three ends meet: butt joint; an end in the middle of another wire without a dot: on the wire
        let g = PageGraph::build(GraphInput {
            wires: vec![
                wire(1, [0.0, 0.0], [10.0, 0.0]),
                wire(2, [10.0, 0.0], [10.0, 10.0]),
                wire(3, [10.0, 0.0], [10.0, -10.0]),
                wire(4, [40.0, 0.0], [60.0, 0.0]),
                wire(5, [50.0, 0.0], [50.0, 10.0]),
            ],
            ..Default::default()
        });
        let (cs, _, _) = conductors(&g);
        assert_eq!(cs[0].b, End::Joint);
        assert_eq!(cs[1].a, End::Joint);
        let branch = cs.iter().find(|c| c.id == id(5)).unwrap();
        assert_eq!(branch.a, End::OnWire(id(4)));
    }

    #[test]
    fn a_pass_through_point_is_an_end_with_its_counterpart() {
        let g = PageGraph::build(GraphInput {
            wires: vec![wire(1, [0.0, 0.0], [10.0, 0.0]), wire(2, [30.0, 0.0], [40.0, 0.0])],
            ports: vec![([10.0, 0.0], id(20)), ([30.0, 0.0], id(21))],
            links: vec![([10.0, 0.0], [30.0, 0.0])],
            ..Default::default()
        });
        let (cs, _, _) = conductors(&g);
        assert_eq!(cs[0].b, End::Through { port: id(20), to: Some(id(21)) });
        assert_eq!(cs[1].a, End::Through { port: id(21), to: Some(id(20)) });
    }

    #[test]
    fn the_queries_count_what_lies_at_a_point() {
        let g = PageGraph::build(GraphInput {
            wires: vec![wire(1, [0.0, 0.0], [20.0, 0.0]), wire(2, [10.0, 0.0], [10.0, 10.0]), wire(3, [20.0, 0.0], [20.0, 10.0])],
            dots: vec![([10.0, 0.0], id(9))],
            pins: vec![pin(5, 1, "1", [20.0, 10.0]), pin(6, 1, "2", [20.0, 10.0])],
            ..Default::default()
        });
        assert_eq!(g.wire_ends_at([10.0, 0.0]), 1);
        assert_eq!(g.wire_ends_at([20.0, 0.0]), 2);
        assert_eq!(g.wire_ends_at([5.0, 0.0]), 0);
        assert_eq!(g.wires_through([10.0, 0.0]), 1);
        assert_eq!(g.wires_through([0.0, 0.0]), 0);
        assert!(g.has_dot([10.0, 0.0]));
        assert!(!g.has_dot([20.0, 0.0]));
        assert_eq!(g.pins_at([20.0, 10.0]), 2);
        assert_eq!(g.pins_at([0.0, 0.0]), 0);
        // net_segments of the one net holds all three wires
        assert_eq!(g.nets.len(), 1);
        assert_eq!(g.net_segments(0).len(), 3);
        assert!(g.net_segments(5).is_empty());
    }

    #[test]
    fn geometry_has_no_nets() {
        let g = PageGraph::geometry(GraphInput { wires: vec![wire(1, [0.0, 0.0], [10.0, 0.0])], ..Default::default() });
        assert!(g.nets.is_empty());
        assert_eq!(g.segs.len(), 1);
    }

    #[test]
    fn segment_tests() {
        assert!(on_segment((5, 0), (0, 0), (10, 0)));
        assert!(!on_segment((0, 0), (0, 0), (10, 0)));
        assert!(on_segment((5, 5), (0, 0), (10, 10)));
        assert!(near_segment((5, 3), (0, 0), (10, 0), 3.0));
        assert!(!near_segment((5, 4), (0, 0), (10, 0), 3.0));
        assert_eq!(unkey(key([1.26, -3.04])), [1.3, -3.0]);
    }

    #[test]
    fn dsu_keeps_the_smaller_root() {
        let mut d = Dsu::new(3);
        d.union(2, 1);
        assert_eq!(d.find(2), 1);
        let n = d.push();
        d.union(n, 2);
        assert_eq!(d.find(n), 1);
        assert_eq!(d.find(0), 0);
    }
}
