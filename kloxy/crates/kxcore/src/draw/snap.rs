//! Snapping of the pointer. The core decides and also reports the **kind** of the snap point (`SnapKind`); the UI
//! only labels it. The snap order (strongest first):
//!
//! - 1. connection, 2. wire end or junction, 3. intersection of two wires (the magnet holds these three),
//! - 4. on a wire (half the snap radius, along the wire on the grid: branch),
//! - 5. track (only from the start point and acquired points), 6. grid.
//!
//! Alt held: none of it, the pointer stays free.
//!
//! The snap radius is in screen pixels (setting `snap_radius_px`, default 10); `InputEv::tol` is five pixels in
//! page units, the reach follows from it (`snap_reach`).
//!
//! The candidates (connections, junctions, wire ends, wire pieces) are in the `SnapIndex` once per page and revision
//! (same key as the draw list: change counter of the page), built from the cached model
//! of the page. A pointer move then parses no text and searches in the grid (`kxmodel::Grid`) instead of all
//! objects. The results are the same as with the earlier search over all
//! objects, also for candidates at the same distance (the order of the objects decides).

use crate::base::geometry::snap_grid;
use crate::workspace::Workspace;
use kxewf::draw::P;

use kxmodel::Grid;
use serde::Serialize;
use std::collections::HashMap;
use std::rc::Rc;

/// Kind of the snap point as the core reports it (`InputOut::snap_kind`).
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum SnapKind {
    /// connection of a device
    Pin,
    /// wire end or junction
    End,
    /// lies on a wire (a click there hits it)
    OnLine,
    /// lies on at least two wires
    Cross,
    /// pulled onto the horizontal or vertical track of a point
    Track,
    /// grid point
    Grid,
    /// insertion point of a symbol being placed (see `place`)
    Insert,
    /// nothing snapped (grid off)
    #[default]
    Free,
}

/// Precision in page units with which a point lies "on a wire".
const ON_EPS: f64 = 0.06;
/// The magnet holds a grabbed point until the pointer leaves 1.5 times the radius.
const HOLD: f64 = 1.5;
/// Another point only replaces the held one when it is closer by this share of the radius (no flicker).
const SWITCH: f64 = 0.25;
/// "On wire" snaps with half the radius: parallel wires one grid step apart stay drawable.
const ON_LINE_REACH: f64 = 0.5;
/// At most this many wires are checked in pairs by the intersection snap.
const MAX_CROSS_SEGS: usize = 24;
/// At most this many acquired track points (the oldest drops out).
pub(crate) const MAX_ACQUIRED: usize = 8;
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
    grid: Grid,
    pub segs: Vec<[f64; 4]>,
    /// object number for every wire piece in `segs`
    pub seg_obj: Vec<kxmodel::ElementId>,
    seg_grid: Grid,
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
    fn index(&mut self) {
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
fn same_pt(a: P, b: P) -> bool {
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

/// Magnet: the point grabbed last.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hold {
    pub page: i64,
    /// revision of the page (a changed revision drops the hold)
    pub gen: u64,
    /// snap tolerance when grabbed (another zoom drops the hold)
    pub tol: f64,
    pub p: P,
    pub pin: bool,
    pub kind: SnapKind,
}

/// Snap candidate: point, lies on a connection, kind.
type Cand = (P, bool, SnapKind);

/// Cache of the indexes: page → (change counter, number of objects, index).
pub(crate) type SnapCache = std::cell::RefCell<HashMap<i64, (u64, usize, Rc<SnapIndex>)>>;

impl Workspace {
    /// Grid step and zero point of the page.
    pub(crate) fn grid_of(&self, page: i64) -> (f64, [f64; 2]) {
        let h = self.doc.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.header()).unwrap_or_default();
        // the grid step of the settings applies before that of the page
        (crate::base::settings::grid_override().unwrap_or(if h.grid > 0.0 { h.grid } else { 10.0 }), h.zero)
    }

    /// Snap index of the page (built once per revision; the number of objects guards against changes without a new revision).
    pub(crate) fn snap_index(&self, page: i64) -> Option<Rc<SnapIndex>> {
        let doc = self.doc.session.as_ref().and_then(|s| s.doc(page))?;
        let gen = self.doc.page_gen.get(&page).copied().unwrap_or(0);
        if let Some((g, n, ix)) = self.tool.caches.snap.borrow().get(&page) {
            if *g == gen && *n == doc.objects.len() {
                return Some(ix.clone());
            }
        }
        // from the model in the session's cache (the same that drawing and checking built already)
        let m = self.doc.session.as_ref().and_then(|s| s.model(page))?;
        let ix = Rc::new(SnapIndex::build_from(&m));
        let mut cache = self.tool.caches.snap.borrow_mut();
        if cache.len() > 64 {
            cache.clear();
        }
        cache.insert(page, (gen, doc.objects.len(), ix.clone()));
        Some(ix)
    }

    /// Does the pointer snap to the grid now (snapping on and Alt not held)?
    pub(crate) fn snapping(&self) -> bool {
        self.tool.grid_snap && !self.tool.snap_free.get()
    }

    /// Reach of the snap in page units: the snap radius in pixels (setting) times page units per pixel
    /// (`tol` is five pixels).
    pub(crate) fn snap_reach(&self, tol: f64) -> f64 {
        crate::base::settings::snap_radius_px() * tol / 5.0
    }

    /// Snap: connection, wire end, intersection, wire, grid (see the head of the file). Second value: lies on a connection.
    pub(crate) fn snap_point(&self, page: i64, raw: P, tol: f64) -> (P, bool) {
        let (p, pin, _) = self.snap_point_kind(page, raw, tol);
        (p, pin)
    }

    /// Like `snap_point`, with the kind of the snap point.
    fn snap_point_kind(&self, page: i64, raw: P, tol: f64) -> (P, bool, SnapKind) {
        let (p, pin, kind, _) = self.snap_full(page, raw, tol);
        (p, pin, kind)
    }

    /// The snap itself. Fourth value: something stronger than the grid was snapped (junction, intersection, wire): then there is no track.
    fn snap_full(&self, page: i64, raw: P, tol: f64) -> (P, bool, SnapKind, bool) {
        self.snap_full_from(page, raw, tol, None)
    }

    /// Like `snap_full`; `from` is the start point of the running wire or shape: it is no snap target and is not held
    /// (else the pointer would stick to the start up to 1.5 times the radius and the first grid steps could not be drawn).
    fn snap_full_from(&self, page: i64, raw: P, tol: f64, from: Option<P>) -> (P, bool, SnapKind, bool) {
        let done = |p: P, pin: bool, kind: SnapKind, strong: bool| {
            self.tool.snap_kind.set(kind);
            (p, pin, kind, strong)
        };
        // Alt held: free, no magnet
        if self.tool.snap_free.get() {
            self.tool.snap_hold.set(None);
            return done(raw, false, SnapKind::Free, false);
        }
        let (grid, zero) = self.grid_of(page);
        let ix = self.snap_index(page);
        let reach = self.snap_reach(tol);
        // the wire whose end is being dragged is no snap target (else the end would stick to it)
        let skip_obj = self.tool.snap_skip_obj.borrow().clone();
        let gen = self.doc.page_gen.get(&page).copied().unwrap_or(0);
        let mut cand: Option<Cand> = None;
        if let Some(ix) = ix.as_deref() {
            cand = ix.nearest_skip(raw, reach, crate::base::settings::pin_snap(), from, &skip_obj).map(|(p, pin)| (p, pin, if pin { SnapKind::Pin } else { SnapKind::End }));
            if cand.is_none() {
                cand = ix.cross_near(raw, reach, &skip_obj).filter(|p| !from.is_some_and(|f| same_pt(f, *p))).map(|p| (p, false, SnapKind::Cross));
            }
        }
        if let Some((p, pin, kind)) = self.magnet(page, gen, tol, raw, reach, cand, from) {
            return done(p, pin, kind, true);
        }
        let snapping = self.tool.grid_snap;
        // "on wire" snaps at most up to just under half the grid step: even at small zoom every grid line next to
        // a wire stays reachable (parallel wires one grid step apart)
        let line_reach = if snapping { (reach * ON_LINE_REACH).min(grid * 0.45) } else { reach * ON_LINE_REACH };
        if let Some(p) = ix.as_deref().and_then(|ix| ix.on_line(raw, line_reach, snapping.then_some((grid, zero)), &skip_obj)) {
            return done(p, false, SnapKind::OnLine, true);
        }
        let (p, kind) = if snapping { (snap_grid(raw, zero, grid), SnapKind::Grid) } else { (raw, SnapKind::Free) };
        let kind = self.refine_kind(ix.as_deref(), p, kind);
        done(p, false, kind, false)
    }

    /// magnet: a grabbed point stays until the pointer leaves 1.5 times the radius; another only replaces it when it is
    /// a quarter of the radius closer (or a connection against a non-connection). Page, revision and zoom must
    /// have stayed the same, else the hold does not apply (likewise when snapping to connections is off).
    #[allow(clippy::too_many_arguments)]
    fn magnet(&self, page: i64, gen: u64, tol: f64, raw: P, reach: f64, best: Option<Cand>, skip: Option<P>) -> Option<Cand> {
        let d = |p: P| ((p[0] - raw[0]).powi(2) + (p[1] - raw[1]).powi(2)).sqrt();
        // a held connection no longer applies when snapping to connections was switched off
        let pins_on = crate::base::settings::pin_snap();
        let held =
            self.tool.snap_hold.get().filter(|h| {
                h.page == page && h.gen == gen && (h.tol - tol).abs() <= 1e-9 * tol.abs().max(1.0) && d(h.p) <= HOLD * reach && (pins_on || !h.pin) && !skip.is_some_and(|s| same_pt(s, h.p))
            });
        let out = match (held, best) {
            (Some(h), Some(b)) if b.0 != h.p && ((b.1 && !h.pin) || d(b.0) + SWITCH * reach < d(h.p)) => Some(b),
            (Some(h), _) => Some((h.p, h.pin, h.kind)),
            (None, b) => b,
        };
        self.tool.snap_hold.set(out.map(|c| Hold { page, gen, tol, p: c.0, pin: c.1, kind: c.2 }));
        out
    }

    /// grid and free points: if the point lies on wires, that is the more important information.
    fn refine_kind(&self, ix: Option<&SnapIndex>, p: P, kind: SnapKind) -> SnapKind {
        match ix.map(|ix| ix.lines_at(p)).unwrap_or(0) {
            0 => kind,
            1 => SnapKind::OnLine,
            _ => SnapKind::Cross,
        }
    }

    /// Snap with track: if the pointer snapped nothing stronger (junction, intersection, wire), the horizontal or
    /// vertical track of the start point (`from`) or of an **acquired** point pulls it onto the same line (see `acquire_point`).
    /// Third value: the track lines to draw (from the reference point to the pointer).
    pub(crate) fn snap_track(&self, page: i64, raw: P, tol: f64, from: Option<P>) -> (P, bool, Vec<[f64; 4]>) {
        let (c, pin, _, strong) = self.snap_full_from(page, raw, tol, from);
        if !self.tool.track || strong || self.tool.snap_free.get() {
            return (c, pin, vec![]);
        }
        let d2 = |a: P, b: P| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        let reach = self.snap_reach(tol);
        let Some(ix) = self.snap_index(page) else { return (c, pin, vec![]) };
        // on a snap point: no track
        if from.map(|f| d2(f, raw) <= reach).unwrap_or(false) || ix.any_within(raw, reach) {
            return (c, pin, vec![]);
        }
        // sources: the start point first (it wins on a tie), then the acquired points of this page
        let cands: Vec<P> = from.into_iter().chain(self.tool.acquired.iter().filter(|a| a.0 == page).map(|a| a.1)).collect();
        let near = |axis: usize| -> Option<P> {
            cands.iter().copied().filter(|p| (p[axis] - raw[axis]).abs() <= tol).min_by(|a, b| {
                let (da, db) = ((a[axis] - raw[axis]).abs(), (b[axis] - raw[axis]).abs());
                da.total_cmp(&db).then(d2(*a, raw).total_cmp(&d2(*b, raw)))
            })
        };
        let (tx, ty) = (near(0), near(1));
        if tx.is_none() && ty.is_none() {
            return (c, pin, vec![]);
        }
        let r = [tx.map(|p| p[0]).unwrap_or(c[0]), ty.map(|p| p[1]).unwrap_or(c[1])];
        let mut lines = Vec::new();
        if let Some(p) = tx {
            lines.push([p[0], p[1], r[0], r[1]]);
        }
        if let Some(p) = ty {
            lines.push([p[0], p[1], r[0], r[1]]);
        }
        self.tool.snap_kind.set(SnapKind::Track);
        (r, false, lines)
    }

    /// Acquired track points that no longer exist (undo, delete) are dropped: no tracks run from a phantom.
    pub(crate) fn prune_acquired(&mut self) {
        if self.tool.acquired.is_empty() {
            return;
        }
        let mut keep = Vec::with_capacity(self.tool.acquired.len());
        for &(page, p) in &self.tool.acquired {
            let alive = self.snap_index(page).is_some_and(|ix| ix.any_within(p, 0.01) || ix.cross_near(p, 0.01, &[]).is_some());
            if alive {
                keep.push((page, p));
            }
        }
        self.tool.acquired = keep;
    }

    /// Acquires a track point: the pointer rests (the UI reports it with `dwell` after about 300 ms) on a connection,
    /// wire end or intersection. From there tracks run from now on until the tool ends (at most `MAX_ACQUIRED`).
    pub(crate) fn acquire_point(&mut self, page: i64, raw: P, tol: f64) {
        if !self.tool.track || self.tool.snap_free.get() {
            return;
        }
        // exactly the point the mark shows is acquired (also one held by the magnet), nothing else
        let (p, _, kind, _) = self.snap_full(page, raw, tol);
        if !matches!(kind, SnapKind::Pin | SnapKind::End | SnapKind::Cross) {
            return;
        }
        if self.tool.acquired.iter().any(|a| a.0 == page && (a.1[0] - p[0]).abs() < 0.01 && (a.1[1] - p[1]).abs() < 0.01) {
            return;
        }
        if self.tool.acquired.len() >= MAX_ACQUIRED {
            self.tool.acquired.remove(0);
        }
        self.tool.acquired.push((page, p));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxewf::doc::Doc;

    /// The earlier search over all objects, for comparison.
    fn old_point(doc: &Doc, raw: P, tol: f64, pin_snap: bool) -> Option<(P, bool)> {
        let reach = tol * 2.0;
        let mut best: Option<(f64, P, bool)> = None;
        for o in &doc.objects {
            let k = o.raw_kind();
            let is_pin = k == "sAns";
            if !(is_pin || k == "Line" || k == "Point") || (is_pin && !pin_snap) {
                continue;
            }
            let pts: Vec<P> = if k == "Line" {
                o.raw_nums("line").filter(|v| v.len() >= 4).map(|v| vec![[v[0], v[1]], [v[2], v[3]]]).unwrap_or_default()
            } else {
                o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| vec![[v[0], v[1]]]).unwrap_or_default()
            };
            for p in pts {
                let d = ((p[0] - raw[0]).powi(2) + (p[1] - raw[1]).powi(2)).sqrt();
                if d <= reach && best.map(|b| d < b.0 || (is_pin && !b.2 && d <= b.0 + 1e-9)).unwrap_or(true) {
                    best = Some((d, p, is_pin));
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// The track search for comparison (only the part after the snap): sources are the start point and the acquired points;
    /// "on a snap point" applies to every candidate of the page. Result and track lines.
    fn ref_track(doc: &Doc, c: P, raw: P, tol: f64, from: Option<P>, acquired: &[P], reach: f64) -> (P, Vec<[f64; 4]>) {
        let d2 = |a: P, b: P| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        let mut on_point = from.map(|f| d2(f, raw) <= reach).unwrap_or(false);
        for o in &doc.objects {
            match o.raw_kind().as_str() {
                "sAns" | "Point" => {
                    if let Some(v) = o.raw_nums("pt").filter(|v| v.len() >= 2) {
                        on_point |= d2([v[0], v[1]], raw) <= reach;
                    }
                }
                "Line" => {
                    if let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4) {
                        on_point |= d2([v[0], v[1]], raw) <= reach || d2([v[2], v[3]], raw) <= reach;
                    }
                }
                _ => {}
            }
        }
        if on_point {
            return (c, vec![]);
        }
        let cands: Vec<P> = from.into_iter().chain(acquired.iter().copied()).collect();
        let near = |axis: usize| -> Option<P> {
            cands.iter().copied().filter(|p| (p[axis] - raw[axis]).abs() <= tol).min_by(|a, b| {
                let (da, db) = ((a[axis] - raw[axis]).abs(), (b[axis] - raw[axis]).abs());
                da.total_cmp(&db).then(d2(*a, raw).total_cmp(&d2(*b, raw)))
            })
        };
        let (tx, ty) = (near(0), near(1));
        if tx.is_none() && ty.is_none() {
            return (c, vec![]);
        }
        let r = [tx.map(|p| p[0]).unwrap_or(c[0]), ty.map(|p| p[1]).unwrap_or(c[1])];
        let mut lines = Vec::new();
        if let Some(p) = tx {
            lines.push([p[0], p[1], r[0], r[1]]);
        }
        if let Some(p) = ty {
            lines.push([p[0], p[1], r[0], r[1]]);
        }
        (r, lines)
    }

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    fn open_a3() -> Workspace {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
        Workspace::open(&p)
    }

    /// Random comparison: index and earlier search give the same points, connection flags, tracks.
    #[test]
    fn index_matches_the_old_search_on_random_pointers() {
        let mut w = open_a3();
        let pages: Vec<i64> = w.doc.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
        let mut r = Rng(0x2545F4914F6CDD1D);
        let mut checked = 0;
        for page in pages {
            let Some(doc) = w.doc.session.as_ref().and_then(|s| s.doc(page)) else { continue };
            let ix = SnapIndex::build(doc);
            let paper = doc.header().paper;
            // pointer also placed close to candidates on purpose (else chance would rarely hit)
            let near: Vec<P> = ix.pts.iter().map(|c| c.p).step_by(3).take(400).collect();
            for k in 0..1500 {
                let raw = if k % 2 == 0 || near.is_empty() {
                    [paper[0] + r.next() * paper[2], paper[1] + r.next() * paper[3]]
                } else {
                    let b = near[(r.next() * near.len() as f64) as usize % near.len()];
                    [b[0] + (r.next() - 0.5) * 30.0, b[1] + (r.next() - 0.5) * 30.0]
                };
                let tol = [1.0, 3.0, 5.0, 12.0][(r.next() * 4.0) as usize % 4];
                for pin_snap in [true, false] {
                    assert_eq!(ix.nearest(raw, tol * 2.0, pin_snap), old_point(doc, raw, tol, pin_snap), "Blatt {page} Zeiger {raw:?} tol {tol} pin {pin_snap}");
                    checked += 1;
                }
                assert_eq!(ix.any_within(raw, tol * 2.0), {
                    let reach = tol * 2.0;
                    ix.pts.iter().any(|c| ((c.p[0] - raw[0]).powi(2) + (c.p[1] - raw[1]).powi(2)).sqrt() <= reach)
                });
            }
        }
        assert!(checked > 10_000);
        let _ = &mut w;
    }

    /// The track search matches a simple reference computation: sources are only the start point and the acquired points;
    /// if the snap grabbed something stronger than the grid, there is no track.
    #[test]
    fn track_matches_the_reference_with_start_and_acquired_points() {
        let mut w = open_a3();
        w.set_grid_snap(false);
        w.set_track(true);
        let pages: Vec<i64> = w.doc.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
        let mut r = Rng(0x9E3779B97F4A7C15);
        let mut with_tracks = 0;
        for page in pages {
            let Some(doc) = w.doc.session.as_ref().and_then(|s| s.doc(page)) else { continue };
            let paper = doc.header().paper;
            let pts: Vec<P> = SnapIndex::build(doc).pts.iter().map(|c| c.p).collect();
            for k in 0..800 {
                let raw = if k % 2 == 0 || pts.is_empty() {
                    [paper[0] + r.next() * paper[2], paper[1] + r.next() * paper[3]]
                } else {
                    let b = pts[(r.next() * pts.len() as f64) as usize % pts.len()];
                    [b[0] + (r.next() - 0.5) * 80.0, b[1] + (r.next() - 0.5) * 80.0]
                };
                let tol = [2.0, 3.0, 6.0][(r.next() * 3.0) as usize % 3];
                let from = if k % 3 == 0 {
                    Some([paper[0] + r.next() * paper[2], paper[1] + r.next() * paper[3]])
                } else if k % 3 == 1 && !pts.is_empty() {
                    Some(pts[(r.next() * pts.len() as f64) as usize % pts.len()])
                } else {
                    None
                };
                // acquired points: a few points of the page, different for every pointer
                let acquired: Vec<P> = if pts.is_empty() { vec![] } else { (0..(k % 4)).map(|_| pts[(r.next() * pts.len() as f64) as usize % pts.len()]).collect() };
                w.tool.acquired = acquired.iter().map(|p| (page, *p)).collect();
                w.tool.snap_hold.set(None);
                let (c, _, _, strong) = w.snap_full_from(page, raw, tol, from);
                w.tool.snap_hold.set(None);
                let (got, _, lines) = w.snap_track(page, raw, tol, from);
                let doc = w.doc.session.as_ref().and_then(|s| s.doc(page)).unwrap();
                if strong {
                    assert_eq!((got, lines), (c, vec![]), "stark gefangen: keine Spur, Blatt {page} Zeiger {raw:?}");
                    continue;
                }
                let reach = w.snap_reach(tol);
                let (want, want_lines) = ref_track(doc, c, raw, tol, from, &acquired, reach);
                assert_eq!(got, want, "Blatt {page} Zeiger {raw:?} tol {tol} from {from:?} erworben {acquired:?}");
                assert_eq!(lines, want_lines);
                if !lines.is_empty() {
                    with_tracks += 1;
                }
            }
        }
        assert!(with_tracks > 30, "zu wenige Fälle mit Spur: {with_tracks}");
    }

    #[test]
    fn kinds_are_reported() {
        let mut w = open_a3();
        w.set_grid_snap(true);
        let page = 12;
        let doc = w.doc.session.as_ref().and_then(|s| s.doc(page)).unwrap();
        let ix = SnapIndex::build(doc);
        // at a connection
        let pin = ix.pts.iter().find(|c| c.pin).expect("Anschluss").p;
        let (p, on_pin, _) = w.snap_track(page, [pin[0] + 0.5, pin[1] - 0.4], 3.0, None);
        assert_eq!(p, pin);
        assert!(on_pin);
        assert_eq!(w.tool.snap_kind.get(), SnapKind::Pin);
        // at the end of a wire (no connection in reach)
        let end = ix.pts.iter().find(|c| !c.pin && !ix.pts.iter().any(|o| o.pin && ((o.p[0] - c.p[0]).abs() < 12.0 && (o.p[1] - c.p[1]).abs() < 12.0))).expect("Leitungsende").p;
        w.set_track(false);
        let (_, on_pin) = w.snap_point(page, [end[0] + 0.3, end[1] + 0.3], 3.0);
        assert!(!on_pin);
        assert_eq!(w.tool.snap_kind.get(), SnapKind::End);
        // free point without grid
        w.set_grid_snap(false);
        let free = [-5000.0, -5000.0];
        let (p, _) = w.snap_point(page, free, 3.0);
        assert_eq!(p, free);
        assert_eq!(w.tool.snap_kind.get(), SnapKind::Free);
        // grid point
        w.set_grid_snap(true);
        w.snap_point(page, [-5001.0, -5003.0], 3.0);
        assert_eq!(w.tool.snap_kind.get(), SnapKind::Grid);
    }

    /// A point in the middle of a wire is "on wire", on two wires "intersection".
    #[test]
    fn point_on_line_and_crossing_are_named() {
        let mut ix = SnapIndex { segs: vec![[0.0, 0.0, 100.0, 0.0], [50.0, -50.0, 50.0, 50.0]], ..Default::default() };
        ix.index();
        assert_eq!(ix.lines_at([20.0, 0.0]), 1);
        assert_eq!(ix.lines_at([50.0, 0.0]), 2);
        assert_eq!(ix.lines_at([20.0, 5.0]), 0);
        assert_eq!(ix.lines_at([50.0, 30.0]), 1);
    }

    /// Undo and redo: the snap sees the state afterwards at once (no stale index).
    #[test]
    fn index_follows_undo_and_redo() {
        let mut w = open_a3();
        let page = 12;
        let at = [3333.0, 3333.0];
        assert_ne!(w.snap_point(page, at, 3.0).0, at);
        w.doc.checkpoint();
        let st = kxewf::session::default_line_style();
        w.doc.session.as_mut().unwrap().add_wire(page, at, [3433.0, 3333.0], &st);
        w.doc.touch(page);
        let n = w.doc.session.as_ref().and_then(|s| s.doc(page)).unwrap().objects.len();
        w.set_grid_snap(false);
        assert_eq!(w.snap_point(page, [at[0] + 0.5, at[1]], 3.0).0, at);
        assert!(w.undo());
        assert_eq!(w.snap_point(page, [at[0] + 0.5, at[1]], 3.0).0, [at[0] + 0.5, at[1]]);
        assert!(w.redo());
        assert_eq!(w.doc.session.as_ref().and_then(|s| s.doc(page)).unwrap().objects.len(), n);
        assert_eq!(w.snap_point(page, [at[0] + 0.5, at[1]], 3.0).0, at);
    }

    /// Absurd coordinates (from a damaged file) must neither overflow nor hang.
    #[test]
    fn absurd_coordinates_do_not_overflow_or_hang() {
        let mut ix = SnapIndex {
            segs: vec![[-1e300, -1e300, 1e300, 1e300], [f64::MAX, 0.0, f64::MIN, 0.0]],
            pts: vec![SnapPt { p: [1e300, -1e300], pin: false }, SnapPt { p: [1.0, 1.0], pin: true }],
            ..Default::default()
        };
        ix.index();
        assert_eq!(ix.nearest([1.0, 1.0], 1e300, true).map(|h| h.1), Some(true));
        assert!(ix.nearest([0.0, 0.0], f64::MAX, true).is_some());
        assert_eq!(ix.lines_at([0.0, 0.0]), 0);
    }

    #[test]
    fn index_follows_changes() {
        let mut w = open_a3();
        let page = 12;
        let n0 = w.snap_index(page).unwrap().pts.len();
        // same revision: the same index (no rebuild)
        assert!(Rc::ptr_eq(&w.snap_index(page).unwrap(), &w.snap_index(page).unwrap()));
        let st = kxewf::session::default_line_style();
        w.doc.session.as_mut().unwrap().add_wire(page, [1.0, 1.0], [101.0, 1.0], &st);
        w.doc.touch(page);
        assert!(w.snap_index(page).unwrap().pts.len() >= n0 + 2);
        let (p, _) = w.snap_point(page, [101.2, 1.3], 3.0);
        assert_eq!(p, [101.0, 1.0]);
    }
}
