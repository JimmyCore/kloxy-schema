//! Snap candidates of a page: connections, wire ends, junctions and wire pieces in a bucket grid, built once per
//! page and revision from the model. Pure geometry; the snap rules (magnet, track) are in the parent module.

use kxewf::draw::P;
use kxmodel::Grid;

/// Precision in page units with which a point lies "on a wire".
const ON_EPS: f64 = 0.06;
/// At most this many wires are checked in pairs by the intersection snap.
const MAX_CROSS_SEGS: usize = 24;
/// edge length of a bucket in page units
const CELL: f64 = 40.0;

/// A snap candidate in the order of the objects.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SnapPt {
    pub p: P,
    /// connection (`sAns`), switchable with the setting "an Anschlüssen fangen"
    pub pin: bool,
}

/// All snap candidates and wire pieces of a page.
#[derive(Default, Debug)]
pub(crate) struct SnapIndex {
    pub pts: Vec<SnapPt>,
    /// object number for every candidate in `pts`
    pub pt_obj: Vec<kxmodel::ElementId>,
    pub(super) grid: Grid,
    pub segs: Vec<[f64; 4]>,
    /// object number for every wire piece in `segs`
    pub seg_obj: Vec<kxmodel::ElementId>,
    pub(super) seg_grid: Grid,
    /// connections and open wire ends sorted by height (y, x) and by position (x, y): targets of the guide lines
    /// "same height, same line"
    pub pins_by_y: Vec<P>,
    pub pins_by_x: Vec<P>,
}

impl SnapIndex {
    /// Builds the index from the objects of the page, without cache (tests; in the program `Workspace::snap_index`).
    #[cfg(test)]
    pub fn build(doc: &kxewf::doc::Doc) -> SnapIndex {
        SnapIndex::build_from(&kxewf::model::sheet(doc))
    }

    /// The index from the model of a page: connections of the devices, ends and pieces of the lines, junctions, in
    /// the order of the objects (at the same distance the earlier wins, as before).
    pub fn build_from(m: &kxmodel::Sheet) -> SnapIndex {
        enum Src {
            Pt(P, bool),
            Seg(P, P),
        }
        let mut src: Vec<(kxmodel::ElementId, Src)> = m.pins().map(|(_, p)| (p.id, Src::Pt(p.at, true))).collect();
        src.extend(m.lines().into_iter().map(|(o, a, b)| (o, Src::Seg(a, b))));
        src.extend(m.junctions.iter().map(|j| (j.id, Src::Pt(j.at, false))));
        src.sort_by_key(|s| (m.pos_of(s.0), s.0));
        let mut ix = SnapIndex::default();
        for (oi, s) in src {
            match s {
                Src::Seg(a, b) => {
                    ix.pts.push(SnapPt { p: a, pin: false });
                    ix.pts.push(SnapPt { p: b, pin: false });
                    ix.pt_obj.extend([oi, oi]);
                    ix.segs.push([a[0], a[1], b[0], b[1]]);
                    ix.seg_obj.push(oi);
                }
                Src::Pt(p, pin) => {
                    ix.pts.push(SnapPt { p, pin });
                    ix.pt_obj.push(oi);
                }
            }
        }
        ix.index();
        // targets of the guide lines: connections and open wire ends (an end where nothing else lies: one connects there)
        let mut align: Vec<P> = Vec::new();
        for (i, c) in ix.pts.iter().enumerate() {
            if !(c.p[0].is_finite() && c.p[1].is_finite()) {
                continue;
            }
            let open_end = !c.pin && ix.lines_at(c.p) == 1 && ix.within(c.p, 0.01).iter().all(|j| *j as usize == i || !same_pt(ix.pts[*j as usize].p, c.p));
            if c.pin || open_end {
                align.push(c.p);
            }
        }
        ix.pins_by_y = align.iter().map(|p| [p[1], p[0]]).collect();
        ix.pins_by_x = align;
        ix.pins_by_y.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        ix.pins_by_x.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        ix
    }

    /// The grids for `pts` and `segs` (new, from the lists). Wire pieces with their outline plus `ON_EPS`.
    pub(super) fn index(&mut self) {
        self.grid = Grid::from_rects(CELL, self.pts.iter().map(|c| [c.p[0], c.p[1], c.p[0], c.p[1]]));
        self.seg_grid = Grid::from_rects(CELL, self.segs.iter().map(|s| [s[0].min(s[2]) - ON_EPS, s[1].min(s[3]) - ON_EPS, s[0].max(s[2]) + ON_EPS, s[1].max(s[3]) + ON_EPS]));
    }

    /// Candidates within `reach` around `raw`, sorted by object order.
    pub(crate) fn within(&self, raw: P, reach: f64) -> Vec<u32> {
        if !(reach.is_finite() && raw[0].is_finite() && raw[1].is_finite()) {
            return vec![];
        }
        // square instead of circle: a superset, the callers check the exact distance
        let inside = |i: &u32| {
            let p = self.pts[*i as usize].p;
            (p[0] - raw[0]).abs() <= reach && (p[1] - raw[1]).abs() <= reach
        };
        self.grid.near(raw, reach).into_iter().filter(inside).collect()
    }

    /// Nearest connection or wire end in reach. At the same distance the earlier candidate wins, a
    /// connection beats a non-connection at the same distance (like the earlier search over all objects).
    #[cfg(test)]
    pub fn nearest(&self, raw: P, reach: f64, pin_snap: bool) -> Option<(P, bool)> {
        self.nearest_skip(raw, reach, pin_snap, None, &[])
    }

    /// Like `nearest`, without the point `skip` (the start point of the running wire is no target) and without the points of object
    /// `skip_obj` (the wire whose end is being dragged).
    pub fn nearest_skip(&self, raw: P, reach: f64, pin_snap: bool, skip: Option<P>, skip_obj: &[kxmodel::ElementId]) -> Option<(P, bool)> {
        let mut best: Option<(f64, P, bool)> = None;
        for i in self.within(raw, reach) {
            let c = self.pts[i as usize];
            if (c.pin && !pin_snap) || skip.is_some_and(|s| same_pt(s, c.p)) || self.pt_obj.get(i as usize).is_some_and(|o| skip_obj.contains(o)) {
                continue;
            }
            let d = ((c.p[0] - raw[0]).powi(2) + (c.p[1] - raw[1]).powi(2)).sqrt();
            if d <= reach && best.map(|b| d < b.0 || (c.pin && !b.2 && d <= b.0 + 1e-9)).unwrap_or(true) {
                best = Some((d, c.p, c.pin));
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Is any candidate (also a switched-off connection) in reach?
    pub fn any_within(&self, raw: P, reach: f64) -> bool {
        self.within(raw, reach).into_iter().any(|i| {
            let p = self.pts[i as usize].p;
            ((p[0] - raw[0]).powi(2) + (p[1] - raw[1]).powi(2)).sqrt() <= reach
        })
    }

    /// Wire pieces in buckets near `raw` (superset, sorted by number, without duplicates).
    pub(crate) fn segs_near(&self, raw: P, reach: f64) -> Vec<u32> {
        if !(reach.is_finite() && raw[0].is_finite() && raw[1].is_finite()) {
            return vec![];
        }
        let mut out = self.seg_grid.near(raw, reach);
        out.retain(|i| self.segs.get(*i as usize).is_some_and(|s| s.iter().all(|v| v.is_finite())));
        out
    }

    /// Snap onto a wire: the point of the nearest wire in `reach`, for axis-parallel wires with the position along
    /// the wire on the grid (`grid` = step and zero point; `None`: free along the wire). At the same distance
    /// the earlier wire wins.
    pub fn on_line(&self, raw: P, reach: f64, grid: Option<(f64, [f64; 2])>, skip_obj: &[kxmodel::ElementId]) -> Option<P> {
        let mut best: Option<(f64, usize, P)> = None;
        for i in self.segs_near(raw, reach) {
            if skip_obj.contains(&self.seg_obj[i as usize]) {
                continue;
            }
            let q = closest_on(self.segs[i as usize], raw);
            let d = ((q[0] - raw[0]).powi(2) + (q[1] - raw[1]).powi(2)).sqrt();
            if d <= reach && best.map(|b| d < b.0).unwrap_or(true) {
                best = Some((d, i as usize, q));
            }
        }
        best.map(|(_, i, q)| snap_along(self.segs[i], q, grid))
    }

    /// Intersection of two wires within `reach` around `raw` (the nearest; on a tie the one with the earlier wires).
    pub fn cross_near(&self, raw: P, reach: f64, skip_obj: &[kxmodel::ElementId]) -> Option<P> {
        let ids: Vec<u32> = self
            .segs_near(raw, reach)
            .into_iter()
            .filter(|i| !skip_obj.contains(&self.seg_obj[*i as usize]))
            .filter(|i| ((closest_on(self.segs[*i as usize], raw)[0] - raw[0]).powi(2) + (closest_on(self.segs[*i as usize], raw)[1] - raw[1]).powi(2)).sqrt() <= reach)
            .take(MAX_CROSS_SEGS)
            .collect();
        let mut best: Option<(f64, P)> = None;
        for (k, &i) in ids.iter().enumerate() {
            for &j in &ids[k + 1..] {
                let Some(x) = intersect(self.segs[i as usize], self.segs[j as usize]) else { continue };
                let d = ((x[0] - raw[0]).powi(2) + (x[1] - raw[1]).powi(2)).sqrt();
                if d <= reach && best.map(|b| d < b.0).unwrap_or(true) {
                    best = Some((d, x));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Number of wires `p` lies on (inside or at the ends, distance at most `ON_EPS`).
    pub fn lines_at(&self, p: P) -> usize {
        self.seg_grid.query([p[0], p[1], p[0], p[1]]).into_iter().filter(|i| on_segment(self.segs[*i as usize], p)).count()
    }
}

/// Same place (to a millionth of a page unit).
pub(super) fn same_pt(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

fn on_segment(s: [f64; 4], p: P) -> bool {
    let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-9 {
        return false;
    }
    let t = (((p[0] - s[0]) * dx + (p[1] - s[1]) * dy) / l2).clamp(0.0, 1.0);
    ((s[0] + t * dx - p[0]).powi(2) + (s[1] + t * dy - p[1]).powi(2)).sqrt() < ON_EPS
}

/// Nearest point of segment `s` to `p`.
fn closest_on(s: [f64; 4], p: P) -> P {
    let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-12 {
        return [s[0], s[1]];
    }
    let t = (((p[0] - s[0]) * dx + (p[1] - s[1]) * dy) / l2).clamp(0.0, 1.0);
    [s[0] + t * dx, s[1] + t * dy]
}

/// Point on wire `s` near `q`: for horizontal and vertical wires along the wire on the grid (inside
/// the wire), the other coordinate stays that of the wire; slanted wires keep `q`.
fn snap_along(s: [f64; 4], q: P, grid: Option<(f64, [f64; 2])>) -> P {
    let on = |v: f64, lo: f64, hi: f64, g: f64, zero: f64| (zero + ((v - zero) / g).round() * g).clamp(lo.min(hi), lo.max(hi));
    match grid {
        Some((g, zero)) if g > 0.0 => {
            if (s[1] - s[3]).abs() < 1e-6 {
                [on(q[0], s[0], s[2], g, zero[0]), s[1]]
            } else if (s[0] - s[2]).abs() < 1e-6 {
                [s[0], on(q[1], s[1], s[3], g, zero[1])]
            } else {
                q
            }
        }
        _ => q,
    }
}

/// Intersection of two segments (only if they cross; parallel and non-touching ones give `None`).
fn intersect(a: [f64; 4], b: [f64; 4]) -> Option<P> {
    let (r, s) = ([a[2] - a[0], a[3] - a[1]], [b[2] - b[0], b[3] - b[1]]);
    let den = r[0] * s[1] - r[1] * s[0];
    if den.abs() < 1e-9 {
        return None;
    }
    let (qp0, qp1) = (b[0] - a[0], b[1] - a[1]);
    let t = (qp0 * s[1] - qp1 * s[0]) / den;
    let u = (qp0 * r[1] - qp1 * r[0]) / den;
    let (et, eu) = (ON_EPS / r[0].hypot(r[1]).max(1e-9), ON_EPS / s[0].hypot(s[1]).max(1e-9));
    if !(-et..=1.0 + et).contains(&t) || !(-eu..=1.0 + eu).contains(&u) {
        return None;
    }
    let t = t.clamp(0.0, 1.0);
    Some([a[0] + t * r[0], a[1] + t * r[1]])
}
