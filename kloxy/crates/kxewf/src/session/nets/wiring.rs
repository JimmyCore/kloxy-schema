//! Planning new wires: the junctions they set and the crossings they make, and the wire points of a page.

use super::*;

/// A plan of what drawing new wires does (see [`plan_wires_on`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WirePlan {
    /// junction dots that get set
    pub dots: Vec<[f64; 2]>,
    /// places where a new wire crosses another one without connecting
    pub crossings: Vec<[f64; 2]>,
}

/// Wires, junction dots and device connections of a page without the nets (one cheap pass; the basis of [`plan_wires_on`]).
pub fn wire_geometry(doc: &Doc) -> PageGraph {
    let mut g = PageGraph::default();
    collect(doc, &mut g);
    g
}

/// What drawing the wires `segs` (in this order, each as `add_wire` with `auto_dots`, else as `add_line`) does to the page
/// whose geometry is `g`: the junction dots that get set and the places where a new wire crosses another one without
/// connecting. The same rules as `auto_junctions`: the preview of the wire tool is exactly the click. The page itself is not
/// touched.
pub fn plan_wires_on(g: &PageGraph, segs: &[[f64; 4]], auto_dots: bool) -> WirePlan {
    let mut plan = WirePlan::default();
    // new wires get stand-in ids no page hands out; every set dot is remembered for the next wire
    let mut extra: Vec<Seg> = Vec::new();
    let mut dots: HashSet<Pt> = HashSet::new();
    for (k, s) in segs.iter().enumerate() {
        let (a, b) = (key([s[0], s[1]]), key([s[2], s[3]]));
        if a == b {
            continue;
        }
        for c in crossings_of(g, &extra, &dots, a, b) {
            if !plan.crossings.contains(&c) {
                plan.crossings.push(c);
            }
        }
        let i = ElementId::from_u32(u32::MAX - k as u32);
        extra.push(Seg { id: i, a, b, width: 1.0 });
        if auto_dots {
            for p in junction_points(g, &extra, &dots, &[i]) {
                dots.insert(p);
                plan.dots.push(unkey(p));
            }
        }
    }
    // a later wire of the path can end in a crossing and join the two: then it is no crossing any more
    plan.crossings.retain(|c| !dots.contains(&key(*c)));
    plan
}

/// Junction points for the wires `new` among the wires of the graph plus `extra` (sorted, without doubles); the rule
/// behind `auto_junctions`. `extra_dots`: dots set in the meantime.
pub(super) fn junction_points(g: &PageGraph, extra: &[Seg], extra_dots: &HashSet<Pt>, new: &[ElementId]) -> Vec<Pt> {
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

/// Where the segment a–b crosses wires (of the graph and `extra`) in the inside of both (no end touches the other wire) and
/// nothing connects there (no dot, no device connection).
pub(super) fn crossings_of(g: &PageGraph, extra: &[Seg], extra_dots: &HashSet<Pt>, a: Pt, b: Pt) -> Vec<[f64; 2]> {
    let o = |p: Pt, q: Pt, r: Pt| (q.0 as i128 - p.0 as i128) * (r.1 as i128 - p.1 as i128) - (q.1 as i128 - p.1 as i128) * (r.0 as i128 - p.0 as i128);
    let mut out: Vec<[f64; 2]> = Vec::new();
    let (lo, hi) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));
    for &Seg { a: c, b: d, .. } in g.segs.iter().chain(extra.iter()) {
        // bounding boxes apart: no crossing (cheap test first)
        if c == d || c.0.max(d.0) < lo.0 || c.0.min(d.0) > hi.0 || c.1.max(d.1) < lo.1 || c.1.min(d.1) > hi.1 {
            continue;
        }
        let (o1, o2, o3, o4) = (o(a, b, c), o(a, b, d), o(c, d, a), o(c, d, b));
        if o1 == 0 || o2 == 0 || o3 == 0 || o4 == 0 || (o1 > 0) == (o2 > 0) || (o3 > 0) == (o4 > 0) {
            continue;
        }
        // intersection point (parameter along a–b)
        let t = o3 as f64 / (o3 - o4) as f64;
        let p = key([(a.0 as f64 + t * (b.0 - a.0) as f64) / 10.0, (a.1 as f64 + t * (b.1 - a.1) as f64) / 10.0]);
        if g.dots.contains_key(&p) || extra_dots.contains(&p) || g.pins.contains_key(&p) {
            continue;
        }
        let q = unkey(p);
        if !out.contains(&q) {
            out.push(q);
        }
    }
    out
}

impl Session {
    /// Draws a wire and sets the junction dots it needs (see
    /// [`Session::auto_junctions`]). Returns the line and the dots added.
    pub fn add_wire(&mut self, num: i64, a: [f64; 2], b: [f64; 2], style: &crate::style::Style) -> Option<(kxmodel::ElementId, usize)> {
        let i = self.add_line(num, a, b, style)?;
        let dots = self.auto_junctions(num, &[i]);
        Some((i, dots))
    }

    /// Junction dots for the wires `new`: where an end of a new wire lies on
    /// the middle of another wire, where an existing wire ends on the middle
    /// of a new wire, and where three or more wire ends meet. Never on a
    /// device connection (those connect anyway). Returns the dots added.
    pub fn auto_junctions(&mut self, num: i64, new: &[kxmodel::ElementId]) -> usize {
        let Some(doc) = self.doc(num) else { return 0 };
        let add = junction_points(&page_graph(doc), &[], &HashSet::new(), new);
        for p in &add {
            self.add_point(num, unkey(*p));
        }
        add.len()
    }

    /// What drawing the wires `segs` one after the other would do to page `num` (see [`plan_wires_on`]); nothing is changed.
    pub fn plan_wires(&self, num: i64, segs: &[[f64; 4]], auto_dots: bool) -> WirePlan {
        match self.doc(num) {
            Some(doc) => plan_wires_on(&wire_geometry(doc), segs, auto_dots),
            None => WirePlan::default(),
        }
    }

    /// Points a wire snaps to: device connections, wire ends, junction dots.
    pub fn snap_points(&self, num: i64) -> Vec<[f64; 2]> {
        let Some(doc) = self.doc(num) else { return vec![] };
        let g = page_graph(doc);
        let mut v: Vec<Pt> = g.pins.keys().chain(g.dots.keys()).copied().collect();
        for s in &g.segs {
            v.push(s.a);
            v.push(s.b);
        }
        // pipe and duct connections of principle symbols (`sPnt`) attract the wire tool as well
        v.extend(self.port_points(num).into_iter().map(|(p, _)| key(p)));
        v.sort();
        v.dedup();
        v.into_iter().map(unkey).collect()
    }
}

impl Session {
    /// Pipe and duct connections (`sPnt`) of the symbols on a page: point and symbol id (0 = none).
    pub fn port_points(&self, num: i64) -> Vec<([f64; 2], Option<kxmodel::PlacementId>)> {
        let Some(doc) = self.doc(num) else { return vec![] };
        doc.objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.raw_kind() == "sPnt")
            .filter_map(|(i, o)| {
                let p = o.raw_nums("pt").filter(|v| v.len() >= 2)?;
                Some(([p[0], p[1]], self.sym_of_object_slots(num, i).map(crate::devices::placement_id)))
            })
            .collect()
    }

    /// Wire segments of a page (x0, y0, x1, y1), for snapping onto wires.
    pub fn wire_segments(&self, num: i64) -> Vec<[f64; 4]> {
        let Some(doc) = self.doc(num) else { return vec![] };
        doc.objects.iter().filter(|o| is_wire(o)).filter_map(|o| o.raw_nums("line").filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[2], v[3]])).collect()
    }
}

impl PageGraph {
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
}
