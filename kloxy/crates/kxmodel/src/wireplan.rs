//! Planning new wires on a page, whatever its format: the junctions they set and the crossings they make. The preview of
//! the wire tool and drawing follow the same rule.

use crate::graph::{junction_points, key, unkey, PageGraph, Pt, Seg};
use crate::ElementId;
use std::collections::HashSet;

/// A plan of what drawing new wires does (see [`plan_wires_on`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WirePlan {
    /// junction dots that get set
    pub dots: Vec<[f64; 2]>,
    /// places where a new wire crosses another one without connecting
    pub crossings: Vec<[f64; 2]>,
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

/// Where the segment a–b crosses wires (of the graph and `extra`) in the inside of both (no end touches the other wire) and
/// nothing connects there (no dot, no device connection).
fn crossings_of(g: &PageGraph, extra: &[Seg], extra_dots: &HashSet<Pt>, a: Pt, b: Pt) -> Vec<[f64; 2]> {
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
