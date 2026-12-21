//! Line modes of the wire tool: how the path between two clicks is built.
//!
//! - **Ortho** (default): axis-parallel, one bend if needed (L-shape).
//! - **Auto**: the path is searched on the grid around devices (few bends).
//! - **45°**: axis-parallel and 45° pieces.
//! - **Free**: one straight segment at any angle.
//!
//! Wires stay plain `Line` segments, so connection points, nets and the
//! terminal plan keep working in EWF. Curves are a separate, purely
//! graphic tool (see [`smooth_curve`]).

use crate::geom::{same, P};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum LineMode {
    #[default]
    Ortho,
    Auto,
    Deg45,
    Free,
}

impl LineMode {
    pub const ALL: [LineMode; 4] = [LineMode::Ortho, LineMode::Auto, LineMode::Deg45, LineMode::Free];

    pub fn label(self) -> &'static str {
        match self {
            LineMode::Ortho => "Eckig",
            LineMode::Auto => "Auto",
            LineMode::Deg45 => "45°",
            LineMode::Free => "Direkt",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            LineMode::Ortho => "Eckig: waagrecht und senkrecht mit Knick",
            LineMode::Auto => "Automatisch: der Weg um Geräte herum wird gesucht",
            LineMode::Deg45 => "45°: waagrecht, senkrecht und schräg im 45°-Winkel",
            LineMode::Free => "Direkt: eine gerade Linie in beliebigem Winkel",
        }
    }
}

/// Drops duplicate and collinear points.
pub fn simplify(pts: Vec<P>) -> Vec<P> {
    let mut v: Vec<P> = Vec::with_capacity(pts.len());
    for p in pts {
        if v.last().map(|l| same(*l, p)).unwrap_or(false) {
            continue;
        }
        while v.len() >= 2 {
            let (a, b) = (v[v.len() - 2], v[v.len() - 1]);
            let cross = (b[0] - a[0]) * (p[1] - b[1]) - (b[1] - a[1]) * (p[0] - b[0]);
            let dot = (b[0] - a[0]) * (p[0] - b[0]) + (b[1] - a[1]) * (p[1] - b[1]);
            if cross.abs() < 1e-6 && dot > 0.0 {
                v.pop();
            } else {
                break;
            }
        }
        v.push(p);
    }
    v
}

/// Path from `a` to `c` for `mode`. `flip` swaps the bend (vertical first
/// instead of horizontal first, diagonal first instead of last).
/// `obstacles` are device frames (x0, y0, x1, y1), used by `Auto`.
pub fn route(mode: LineMode, flip: bool, a: P, c: P, obstacles: &[[f64; 4]], grid: f64) -> Vec<P> {
    if same(a, c) {
        return vec![a];
    }
    let (dx, dy) = (c[0] - a[0], c[1] - a[1]);
    match mode {
        LineMode::Free => vec![a, c],
        LineMode::Ortho => ortho_l(a, c, flip),
        LineMode::Deg45 => {
            let (ax, ay) = (dx.abs(), dy.abs());
            if ax < 0.01 || ay < 0.01 || (ax - ay).abs() < 0.01 {
                return vec![a, c];
            }
            let d = ax.min(ay);
            let diag = [dx.signum() * d, dy.signum() * d];
            let mid = if (ax > ay) != flip {
                // straight part first, then the diagonal
                [c[0] - diag[0], c[1] - diag[1]]
            } else {
                // diagonal first
                [a[0] + diag[0], a[1] + diag[1]]
            };
            simplify(vec![a, mid, c])
        }
        LineMode::Auto => auto_route(a, c, flip, obstacles, grid).unwrap_or_else(|| ortho_l(a, c, flip)),
    }
}

/// L-shaped path. By default the longer leg comes first; `flip` inverts that.
fn ortho_l(a: P, c: P, flip: bool) -> Vec<P> {
    let (dx, dy) = ((c[0] - a[0]).abs(), (c[1] - a[1]).abs());
    if dx < 0.01 || dy < 0.01 {
        return vec![a, c];
    }
    let horizontal_first = (dx >= dy) != flip;
    let corner = if horizontal_first { [c[0], a[1]] } else { [a[0], c[1]] };
    vec![a, corner, c]
}

/// A* on the grid for the wire tool: devices are blocked, frames that contain the start or the end are ignored.
fn auto_route(a: P, c: P, flip: bool, obstacles: &[[f64; 4]], grid: f64) -> Option<Vec<P>> {
    search(a, c, flip, obstacles, None, grid)
}

/// What a path by name ([`route_clear`]) must not touch.
pub struct Keep<'a> {
    /// existing wires: only cross, never run along a piece, never bend on them
    pub wires: &'a [(P, P)],
    /// foreign pins, junctions and ends of wires: do not touch
    pub points: &'a [P],
    /// the path stays inside (drawing frame), x0, y0, x1, y1
    pub bounds: Option<[f64; 4]>,
}

/// Path from `a` to `c` around devices (`frames`) that touches nothing in `keep`. First with all frames as obstacles,
/// then without the frames that `a` or `c` lie in (pins inside the frame). `None` if there is none.
pub fn route_clear(a: P, c: P, frames: &[[f64; 4]], keep: &Keep, grid: f64) -> Option<Vec<P>> {
    if same(a, c)
        || !grid.is_finite()
        || grid <= 0.
        || a.into_iter().chain(c).any(|v| !v.is_finite())
        || keep.bounds.is_some_and(|b| [a, c].iter().any(|p| p[0] < b[0] || p[0] > b[2] || p[1] < b[1] || p[1] > b[3]))
    {
        return None;
    }
    search(a, c, false, frames, Some((keep, true)), grid).or_else(|| search(a, c, false, frames, Some((keep, false)), grid))
}

/// A* on the grid: cost = length + bend penalty, devices are blocked. Without `keep` (the wire tool): frames that
/// contain the start or the end are ignored (the pin sits on them). With `keep`: wires, points and bounds as in
/// [`Keep`]; `strict` blocks all frames (only the end cells are free).
fn search(a: P, c: P, flip: bool, obstacles: &[[f64; 4]], keep: Option<(&Keep, bool)>, grid: f64) -> Option<Vec<P>> {
    let g = grid.max(2.5);
    let pad = 8.0 * g;
    let (mut lo, mut hi) = ([a[0].min(c[0]) - pad, a[1].min(c[1]) - pad], [a[0].max(c[0]) + pad, a[1].max(c[1]) + pad]);
    if let Some(b) = keep.and_then(|k| k.0.bounds) {
        lo = [lo[0].max(b[0]), lo[1].max(b[1])];
        hi = [hi[0].min(b[2]), hi[1].min(b[3])];
    }
    // the grid runs through `a` (its pins lie on the page grid like the wires)
    let x0 = a[0] - ((a[0] - lo[0]) / g + 1e-6).floor() * g;
    let y0 = a[1] - ((a[1] - lo[1]) / g + 1e-6).floor() * g;
    let (x1, y1) = (hi[0], hi[1]);
    if !((x1 - x0) / g <= 90000. && (y1 - y0) / g <= 90000. && x1 >= x0 && y1 >= y0) {
        return None;
    }
    let (w, h) = (((x1 - x0) / g + 1e-6).floor() as i64 + 1, ((y1 - y0) / g + 1e-6).floor() as i64 + 1);
    if w * h > 90_000 || w < 2 || h < 2 {
        return None;
    }
    let cell_of = |p: P| -> (i64, i64) { (((p[0] - x0) / g).round() as i64, ((p[1] - y0) / g).round() as i64) };
    let pos_of = |(i, j): (i64, i64)| -> P { [x0 + i as f64 * g, y0 + j as f64 * g] };
    let (s, t) = (cell_of(a), cell_of(c));
    if s.0 < 0 || s.1 < 0 || s.0 >= w || s.1 >= h || t.0 < 0 || t.1 < 0 || t.0 >= w || t.1 >= h {
        return None;
    }
    let inside = |b: &[f64; 4], p: P, m: f64| p[0] > b[0] + m && p[0] < b[2] - m && p[1] > b[1] + m && p[1] < b[3] - m;
    let touches = |b: &[f64; 4], p: P| p[0] >= b[0] - 0.6 && p[0] <= b[2] + 0.6 && p[1] >= b[1] - 0.6 && p[1] <= b[3] + 0.6;
    let strict = keep.is_some_and(|k| k.1);
    // frames of the devices the wire starts / ends at do not block (unless strict)
    let blocks: Vec<[f64; 4]> = obstacles.iter().filter(|b| strict || (!touches(b, a) && !touches(b, c))).copied().filter(|b| b[2] > x0 && b[0] < x1 && b[3] > y0 && b[1] < y1).collect();
    // what must not be touched, per cell: 1 on a horizontal wire, 2 on a vertical wire, 4 a point
    const HW: u8 = 1;
    const VW: u8 = 2;
    const PT: u8 = 4;
    let mut flags = vec![0u8; (w * h) as usize];
    if let Some((k, _)) = keep {
        let at = |i: i64, j: i64| -> Option<usize> { (i >= 0 && j >= 0 && i < w && j < h).then_some((j * w + i) as usize) };
        let on_grid = |v: f64| (v - v.round()).abs() < 0.01;
        for (p, q) in k.wires {
            let (horiz, vert) = ((p[1] - q[1]).abs() < 0.01, (p[0] - q[0]).abs() < 0.01);
            if horiz {
                let j = (p[1] - y0) / g;
                if on_grid(j) {
                    let (i0, i1) = (((p[0].min(q[0]) - x0) / g - 0.01).ceil() as i64, ((p[0].max(q[0]) - x0) / g + 0.01).floor() as i64);
                    for i in i0.max(0)..=i1.min(w - 1) {
                        if let Some(n) = at(i, j.round() as i64) {
                            flags[n] |= HW;
                        }
                    }
                }
            } else if vert {
                let i = (p[0] - x0) / g;
                if on_grid(i) {
                    let (j0, j1) = (((p[1].min(q[1]) - y0) / g - 0.01).ceil() as i64, ((p[1].max(q[1]) - y0) / g + 0.01).floor() as i64);
                    for j in j0.max(0)..=j1.min(h - 1) {
                        if let Some(n) = at(i.round() as i64, j) {
                            flags[n] |= VW;
                        }
                    }
                }
            }
        }
        for p in k.points {
            let (fi, fj) = ((p[0] - x0) / g, (p[1] - y0) / g);
            if on_grid(fi) && on_grid(fj) {
                if let Some(n) = at(fi.round() as i64, fj.round() as i64) {
                    flags[n] |= PT;
                }
            }
        }
    }
    let flag = |cell: (i64, i64)| -> u8 { flags[(cell.1 * w + cell.0) as usize] };
    let blocked = |cell: (i64, i64)| -> bool {
        if cell.0 < 0 || cell.1 < 0 || cell.0 >= w || cell.1 >= h {
            return true;
        }
        let p = pos_of(cell);
        blocks.iter().any(|b| inside(b, p, 0.5))
    };
    // directions: 0 right, 1 up, 2 left, 3 down
    let dirs: [(i64, i64); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    type State = ((i64, i64), u8);
    let mut dist: HashMap<State, u32> = HashMap::new();
    let mut prev: HashMap<State, State> = HashMap::new();
    type Node = (u32, u32, i64, i64, u8);
    let mut heap: BinaryHeap<Reverse<Node>> = BinaryHeap::new();
    let heur = |p: (i64, i64)| ((p.0 - t.0).abs() + (p.1 - t.1).abs()) as u32 * 10;
    const BEND: u32 = 30;
    const CROSS: u32 = 20;
    for d in 0..4u8 {
        dist.insert((s, d), 0);
        // flip prefers the other axis for the first leg
        let pen = if (d % 2 == 0) == flip { 1 } else { 0 };
        heap.push(Reverse((heur(s) + pen, 0, s.0, s.1, d)));
    }
    let mut goal: Option<State> = None;
    let mut expanded = 0u32;
    while let Some(Reverse((_, cost, i, j, d))) = heap.pop() {
        if dist.get(&((i, j), d)).copied().unwrap_or(u32::MAX) < cost {
            continue;
        }
        if (i, j) == t {
            goal = Some(((i, j), d));
            break;
        }
        expanded += 1;
        if expanded > 120_000 {
            return None;
        }
        // on a wire one goes straight on (crossing), never bends (that would touch it)
        let on_wire = (i, j) != s && flag((i, j)) & (HW | VW) != 0;
        for nd in 0..4u8 {
            if (nd + 2) % 4 == d {
                continue; // no U-turn
            }
            if on_wire && nd != d {
                continue;
            }
            let (ni, nj) = (i + dirs[nd as usize].0, j + dirs[nd as usize].1);
            let mut extra = 0;
            if (ni, nj) != t {
                if blocked((ni, nj)) {
                    continue;
                }
                let f = flag((ni, nj));
                let along = if nd % 2 == 0 { HW } else { VW };
                if f & PT != 0 || f & along != 0 {
                    continue;
                }
                if f & (HW | VW) != 0 {
                    extra = CROSS;
                }
            }
            let ncost = cost + 10 + extra + if nd != d { BEND } else { 0 };
            let st = ((ni, nj), nd);
            if ncost < dist.get(&st).copied().unwrap_or(u32::MAX) {
                dist.insert(st, ncost);
                prev.insert(st, ((i, j), d));
                heap.push(Reverse((ncost + heur((ni, nj)), ncost, ni, nj, nd)));
            }
        }
    }
    let mut cur = goal?;
    let mut cells = vec![cur.0];
    while let Some(p) = prev.get(&cur) {
        cur = *p;
        cells.push(cur.0);
        if cur.0 == s && !prev.contains_key(&cur) {
            break;
        }
    }
    cells.reverse();
    let mut pts: Vec<P> = cells.into_iter().map(pos_of).collect();
    // exact ends (the clicks need not lie on the grid)
    if let Some(f) = pts.first_mut() {
        *f = a;
    }
    if let Some(l) = pts.last_mut() {
        *l = c;
    }
    // the first / last step may leave the axis when a or c are off-grid: add corners
    let axis = |p: P, q: P| (p[0] - q[0]).abs() < 0.01 || (p[1] - q[1]).abs() < 0.01;
    let mut out: Vec<P> = Vec::with_capacity(pts.len() + 2);
    let n = pts.len();
    for (k, p) in pts.iter().enumerate() {
        if k == 1 && !axis(pts[0], *p) {
            out.push(if (p[0] - pts[0][0]).abs() > (p[1] - pts[0][1]).abs() { [p[0], pts[0][1]] } else { [pts[0][0], p[1]] });
        }
        if k == n - 1 && k >= 2 && !axis(pts[k - 1], *p) {
            let q = pts[k - 1];
            out.push(if (p[0] - q[0]).abs() > (p[1] - q[1]).abs() { [q[0], p[1]] } else { [p[0], q[1]] });
        }
        out.push(*p);
    }
    Some(simplify(out))
}

/// Smooth cubic Bézier through `pts` (Catmull-Rom converted): 1 + 3k points
/// in EWF's `CPath` order (anchor, control, control, anchor, …).
pub fn smooth_curve(pts: &[P]) -> Vec<P> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    let at = |i: isize| -> P { pts[i.clamp(0, n as isize - 1) as usize] };
    let mut out = vec![pts[0]];
    for i in 0..n - 1 {
        let (p0, p1, p2, p3) = (at(i as isize - 1), at(i as isize), at(i as isize + 1), at(i as isize + 2));
        let c1 = [p1[0] + (p2[0] - p0[0]) / 6.0, p1[1] + (p2[1] - p0[1]) / 6.0];
        let c2 = [p2[0] - (p3[0] - p1[0]) / 6.0, p2[1] - (p3[1] - p1[1]) / 6.0];
        out.push(c1);
        out.push(c2);
        out.push(p2);
    }
    out
}

/// The smooth curve through `pts` as a dense polyline (10 pieces per span).
/// Stored as a normal `Poly` object: EWF needs no curve support.
pub fn curve_polyline(pts: &[P]) -> Vec<P> {
    let b = smooth_curve(pts);
    if b.len() < 4 {
        return b;
    }
    let mut out = vec![b[0]];
    for k in 0..(b.len() - 1) / 3 {
        let (p0, p1, p2, p3) = (b[3 * k], b[3 * k + 1], b[3 * k + 2], b[3 * k + 3]);
        for s in 1..=10 {
            let t = s as f64 / 10.0;
            let u = 1.0 - t;
            let f = |i: usize| u * u * u * p0[i] + 3.0 * u * u * t * p1[i] + 3.0 * u * t * t * p2[i] + t * t * t * p3[i];
            let q = [(f(0) * 100.0).round() / 100.0, (f(1) * 100.0).round() / 100.0];
            out.push(if s == 10 { p3 } else { q });
        }
    }
    out
}

/// Length and angle (degrees, 0 = right, counter-clockwise, y up) of a segment.
pub fn length_angle(a: P, b: P) -> (f64, f64) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let mut ang = dy.atan2(dx).to_degrees();
    if ang < 0.0 {
        ang += 360.0;
    }
    ((dx * dx + dy * dy).sqrt(), ang)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ortho_makes_one_bend() {
        let r = route(LineMode::Ortho, false, [0.0, 0.0], [30.0, 10.0], &[], 10.0);
        assert_eq!(r, vec![[0.0, 0.0], [30.0, 0.0], [30.0, 10.0]]);
        let r = route(LineMode::Ortho, true, [0.0, 0.0], [30.0, 10.0], &[], 10.0);
        assert_eq!(r, vec![[0.0, 0.0], [0.0, 10.0], [30.0, 10.0]]);
    }

    #[test]
    fn deg45_uses_diagonal() {
        let r = route(LineMode::Deg45, false, [0.0, 0.0], [30.0, 10.0], &[], 10.0);
        assert_eq!(r, vec![[0.0, 0.0], [20.0, 0.0], [30.0, 10.0]]);
    }

    #[test]
    fn auto_goes_around_a_device() {
        // a block between start and end
        let block = [[40.0, -30.0, 60.0, 30.0]];
        let r = route(LineMode::Auto, false, [0.0, 0.0], [100.0, 0.0], &block, 10.0);
        assert!(r.len() >= 4, "{r:?}");
        for w in r.windows(2) {
            assert!(w[0][0] == w[1][0] || w[0][1] == w[1][1], "not axis parallel {r:?}");
        }
        // no segment crosses the block interior
        for w in r.windows(2) {
            let (x0, x1) = (w[0][0].min(w[1][0]), w[0][0].max(w[1][0]));
            let (y0, y1) = (w[0][1].min(w[1][1]), w[0][1].max(w[1][1]));
            assert!(!(x1 > 40.5 && x0 < 59.5 && y1 > -29.5 && y0 < 29.5), "crosses block {r:?}");
        }
    }

    /// Does `p` lie on the polyline `r`?
    fn on_path(r: &[P], p: P) -> bool {
        r.windows(2).any(|w| {
            let (x0, x1, y0, y1) = (w[0][0].min(w[1][0]), w[0][0].max(w[1][0]), w[0][1].min(w[1][1]), w[0][1].max(w[1][1]));
            p[0] >= x0 - 0.01 && p[0] <= x1 + 0.01 && p[1] >= y0 - 0.01 && p[1] <= y1 + 0.01
        })
    }

    #[test]
    fn a_clear_route_crosses_wires_but_never_runs_along_them() {
        // eine waagrechte Leitung zwischen beiden Enden auf ihrer Höhe: der Weg weicht aus
        let wires = [([10.0, 0.0], [90.0, 0.0])];
        let keep = Keep { wires: &wires, points: &[], bounds: None };
        let r = route_clear([0.0, 0.0], [100.0, 0.0], &[], &keep, 10.0).unwrap();
        assert!(r.len() >= 4, "{r:?}");
        for w in r.windows(2) {
            assert!(w[0][0] == w[1][0] || w[0][1] == w[1][1], "nicht rechtwinklig {r:?}");
            assert!(!(w[0][1] == 0.0 && w[1][1] == 0.0 && w[0][0].max(w[1][0]) > 10.0 && w[0][0].min(w[1][0]) < 90.0), "läuft auf der Leitung {r:?}");
        }
        // eine senkrechte Leitung quer zum Weg: kreuzen geht, knicken darauf nicht
        let wires = [([50.0, -100.0], [50.0, 100.0])];
        let keep = Keep { wires: &wires, points: &[], bounds: None };
        let r = route_clear([0.0, 0.0], [100.0, 0.0], &[], &keep, 10.0).unwrap();
        assert_eq!(r, vec![[0.0, 0.0], [100.0, 0.0]], "gerade hinüber");
        let r = route_clear([0.0, 0.0], [100.0, 40.0], &[], &keep, 10.0).unwrap();
        assert!(r.iter().all(|p| p[0] != 50.0), "kein Knick auf der Leitung {r:?}");
    }

    #[test]
    fn a_clear_route_avoids_points_frames_and_stays_in_bounds() {
        // ein fremder Anschluss auf der geraden Linie
        let points = [[50.0, 0.0]];
        let keep = Keep { wires: &[], points: &points, bounds: None };
        let r = route_clear([0.0, 0.0], [100.0, 0.0], &[], &keep, 10.0).unwrap();
        assert!(!on_path(&r, [50.0, 0.0]), "{r:?}");
        // ein Gerät dazwischen, oben lässt der Zeichenrahmen keinen Platz: der Weg geht unten herum
        let frames = [[40.0, -30.0, 60.0, 30.0]];
        let keep = Keep { wires: &[], points: &[], bounds: Some([-10.0, -25.0, 110.0, 200.0]) };
        let r = route_clear([0.0, 0.0], [100.0, 0.0], &frames, &keep, 10.0).unwrap();
        assert!(r.iter().all(|p| p[1] > -0.5) && r.iter().any(|p| p[1] >= 30.0), "unten herum, im Rahmen {r:?}");
        // ganz eingeschlossen: kein Weg
        let keep = Keep { wires: &[], points: &[], bounds: Some([-10.0, -10.0, 110.0, 10.0]) };
        assert!(route_clear([0.0, 0.0], [100.0, 0.0], &[[40.0, -20.0, 60.0, 20.0]], &keep, 10.0).is_none());
    }

    #[test]
    fn curve_polyline_passes_through_the_points() {
        let pts = [[0.0, 0.0], [10.0, 10.0], [20.0, 0.0]];
        let c = curve_polyline(&pts);
        assert_eq!(c.len(), 1 + 2 * 10);
        for p in pts {
            assert!(c.iter().any(|q| same(*q, p)), "{p:?} missing");
        }
    }

    #[test]
    fn curve_has_bezier_point_count() {
        let c = smooth_curve(&[[0.0, 0.0], [10.0, 10.0], [20.0, 0.0], [30.0, 10.0]]);
        assert_eq!(c.len(), 1 + 3 * 3);
    }

    #[test]
    fn same_point_gives_single_point_and_free_is_straight() {
        assert_eq!(route(LineMode::Ortho, false, [5.0, 5.0], [5.0, 5.0], &[], 10.0), vec![[5.0, 5.0]]);
        assert_eq!(route(LineMode::Free, false, [0.0, 0.0], [13.0, 7.0], &[], 10.0), vec![[0.0, 0.0], [13.0, 7.0]]);
    }

    #[test]
    fn straight_ortho_has_no_bend() {
        assert_eq!(route(LineMode::Ortho, false, [0.0, 0.0], [40.0, 0.0], &[], 10.0), vec![[0.0, 0.0], [40.0, 0.0]]);
        assert_eq!(route(LineMode::Ortho, true, [0.0, 0.0], [0.0, 40.0], &[], 10.0), vec![[0.0, 0.0], [0.0, 40.0]]);
    }

    #[test]
    fn deg45_flip_puts_the_diagonal_first() {
        let r = route(LineMode::Deg45, true, [0.0, 0.0], [30.0, 10.0], &[], 10.0);
        assert_eq!(r, vec![[0.0, 0.0], [10.0, 10.0], [30.0, 10.0]]);
        // exactly diagonal: one piece
        assert_eq!(route(LineMode::Deg45, false, [0.0, 0.0], [20.0, 20.0], &[], 10.0), vec![[0.0, 0.0], [20.0, 20.0]]);
    }

    #[test]
    fn auto_without_obstacles_has_one_bend_and_the_right_ends() {
        let a = route(LineMode::Auto, false, [0.0, 0.0], [30.0, 20.0], &[], 10.0);
        assert_eq!((a[0], *a.last().unwrap()), ([0.0, 0.0], [30.0, 20.0]));
        assert_eq!(a.len(), 3, "{a:?}");
        for w in a.windows(2) {
            assert!(w[0][0] == w[1][0] || w[0][1] == w[1][1], "not axis parallel {a:?}");
        }
    }

    #[test]
    fn simplify_drops_duplicates_and_collinear_points() {
        let r = simplify(vec![[0.0, 0.0], [0.0, 0.0], [10.0, 0.0], [20.0, 0.0], [20.0, 10.0]]);
        assert_eq!(r, vec![[0.0, 0.0], [20.0, 0.0], [20.0, 10.0]]);
    }

    #[test]
    fn length_and_angle() {
        let (l, a) = length_angle([0.0, 0.0], [0.0, 10.0]);
        assert!((l - 10.0).abs() < 1e-9 && (a - 90.0).abs() < 1e-9);
        let (_, a) = length_angle([0.0, 0.0], [-10.0, -10.0]);
        assert!((a - 225.0).abs() < 1e-9, "{a}");
    }

    #[test]
    fn mode_list_and_texts() {
        assert_eq!(LineMode::default(), LineMode::Ortho);
        for m in LineMode::ALL {
            assert!(!m.label().is_empty() && !m.tip().is_empty());
        }
    }
}
