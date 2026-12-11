//! Editing wires by their grips, whatever the format of the sheet: runs of pieces joined at plain bends, dragging an end
//! or a bend, shifting a piece. Every plan is a [`WireEdit`] the store applies.
//!
//! Ends on a device connection are never torn off.

use crate::follow::{Fabric, WireEdit};
use crate::{ElementId, P};
use std::collections::BTreeSet;

const EPS: f64 = 0.01;

fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS
}

/// `p` lies on the segment a–b, within `tol`.
pub fn on_segment(p: P, a: P, b: P, tol: f64) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-9 {
        return same(p, a);
    }
    let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2;
    if !(-1e-9..=1.0 + 1e-9).contains(&t) {
        return false;
    }
    let (cx, cy) = (a[0] + t * dx, a[1] + t * dy);
    ((p[0] - cx).powi(2) + (p[1] - cy).powi(2)).sqrt() <= tol
}

fn end_of(l: &[f64; 4], end: usize) -> P {
    if end == 0 {
        [l[0], l[1]]
    } else {
        [l[2], l[3]]
    }
}

/// The pieces of a route, without those of length zero.
fn pieces(route: &[P]) -> impl Iterator<Item = [f64; 4]> + '_ {
    route.windows(2).filter(|s| !same(s[0], s[1])).map(|s| [s[0][0], s[0][1], s[1][0], s[1][1]])
}

impl Fabric {
    /// The ends of line `id`.
    pub fn line(&self, id: ElementId) -> Option<[f64; 4]> {
        self.lines.iter().find(|(i, _)| *i == id).map(|(_, l)| *l)
    }

    /// Lines with an end on `p`: id and end (0 or 1), in drawing order.
    fn ends_at(&self, p: P, except: Option<ElementId>) -> Vec<(ElementId, usize)> {
        let mut out = Vec::new();
        for (i, l) in self.lines.iter().filter(|(i, _)| Some(*i) != except) {
            for end in 0..2 {
                if same(end_of(l, end), p) {
                    out.push((*i, end));
                }
            }
        }
        out
    }

    fn on_pin(&self, p: P) -> bool {
        self.pins.iter().any(|(_, q)| same(*q, p))
    }

    fn dots_at(&self, p: P) -> Vec<ElementId> {
        self.dots.iter().filter(|(_, q)| same(*q, p)).map(|(i, _)| *i).collect()
    }

    /// A plain bend: exactly two line ends, no connection, no dot, nothing passing through.
    fn plain_bend(&self, p: P) -> bool {
        if self.ends_at(p, None).len() != 2 || self.on_pin(p) || !self.dots_at(p).is_empty() {
            return false;
        }
        !self.lines.iter().any(|(_, l)| on_segment(p, [l[0], l[1]], [l[2], l[3]], EPS) && !same(p, [l[0], l[1]]) && !same(p, [l[2], l[3]]))
    }

    /// Lines passing through or ending at `p`, in drawing order.
    pub fn lines_through(&self, p: P) -> Vec<ElementId> {
        self.lines.iter().filter(|(_, l)| on_segment(p, [l[0], l[1]], [l[2], l[3]], 0.5)).map(|(i, _)| *i).collect()
    }

    /// The run line `id` belongs to: all pieces joined at plain bends, in drawing order; empty for no line.
    pub fn chain(&self, id: ElementId) -> Vec<ElementId> {
        if self.line(id).is_none() {
            return Vec::new();
        }
        let mut seen: BTreeSet<ElementId> = BTreeSet::new();
        let mut todo = vec![id];
        while let Some(i) = todo.pop() {
            if !seen.insert(i) {
                continue;
            }
            let Some(l) = self.line(i) else { continue };
            for p in [end_of(&l, 0), end_of(&l, 1)] {
                if self.plain_bend(p) {
                    todo.extend(self.ends_at(p, Some(i)).into_iter().map(|(j, _)| j).filter(|j| !seen.contains(j)));
                }
            }
        }
        self.lines.iter().map(|(i, _)| *i).filter(|i| seen.contains(i)).collect()
    }

    /// The two open ends of a run (`None` for a closed loop).
    pub fn chain_ends(&self, chain: &[ElementId]) -> Option<(P, P)> {
        let mut pts: Vec<(P, usize)> = Vec::new();
        for i in self.lines.iter().filter(|(i, _)| chain.contains(i)).map(|(i, _)| *i) {
            let l = self.line(i)?;
            for p in [end_of(&l, 0), end_of(&l, 1)] {
                match pts.iter_mut().find(|(q, _)| same(*q, p)) {
                    Some((_, n)) => *n += 1,
                    None => pts.push((p, 1)),
                }
            }
        }
        let ends: Vec<P> = pts.into_iter().filter(|(_, n)| *n == 1).map(|(p, _)| p).collect();
        (ends.len() == 2).then(|| (ends[0], ends[1]))
    }

    /// Lays the run `chain` again between its two ends with `route`.
    pub fn plan_reroute(&self, chain: &[ElementId], route: &dyn Fn(P, P) -> Vec<P>) -> Option<WireEdit> {
        let (a, b) = self.chain_ends(chain)?;
        Some(WireEdit { style_from: chain.first().copied(), remove: chain.to_vec(), add: pieces(&route(a, b)).collect(), ..Default::default() })
    }

    /// Can this end be dragged? Ends on a device connection are fixed.
    pub fn end_free(&self, id: ElementId, end: usize) -> bool {
        self.line(id).is_some_and(|l| !self.on_pin(end_of(&l, end)))
    }

    /// The other line at a corner (shared with exactly one other line, no connection, no dot).
    pub fn corner_partner(&self, id: ElementId, end: usize) -> Option<ElementId> {
        let p = end_of(&self.line(id)?, end);
        let others = self.ends_at(p, Some(id));
        (others.len() == 1 && !self.on_pin(p) && self.dots_at(p).is_empty()).then(|| others[0].0)
    }

    /// Dragging an end (or bend) of line `id` to `to`: every line that ends there is laid again from its far end with
    /// `route`, a dot there goes along.
    pub fn plan_end(&self, id: ElementId, end: usize, to: P, route: &dyn Fn(P, P) -> Vec<P>) -> Option<WireEdit> {
        let p = end_of(&self.line(id)?, end);
        if self.on_pin(p) || same(p, to) {
            return None;
        }
        let mut e = WireEdit { style_from: Some(id), ..Default::default() };
        for (i, w) in self.ends_at(p, None) {
            let far = end_of(&self.line(i)?, 1 - w);
            e.remove.push(i);
            if !same(far, to) {
                e.add.extend(pieces(&route(far, to)));
            }
        }
        e.dots.extend(self.dots_at(p).into_iter().map(|d| (d, to)));
        Some(e)
    }

    /// Shifting the whole piece `id` by `t`. Perpendicular neighbours stretch; any other attached end (connection, dot,
    /// other angle) stays and gets a jog piece; a free end simply moves along.
    pub fn plan_mid(&self, id: ElementId, t: P) -> Option<WireEdit> {
        let l = self.line(id)?;
        if t[0].abs() < EPS && t[1].abs() < EPS {
            return None;
        }
        let (a, b) = (end_of(&l, 0), end_of(&l, 1));
        let (a2, b2) = ([a[0] + t[0], a[1] + t[1]], [b[0] + t[0], b[1] + t[1]]);
        let mut e = WireEdit { style_from: Some(id), ..Default::default() };
        let mut chg: Vec<(ElementId, [f64; 4])> = vec![(id, [a2[0], a2[1], b2[0], b2[1]])];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt().max(1e-9);
        for (p, p2) in [(a, a2), (b, b2)] {
            let others = self.ends_at(p, Some(id));
            let pin = self.on_pin(p);
            let dots = self.dots_at(p);
            if others.is_empty() && !pin && dots.is_empty() {
                continue;
            }
            let perpendicular = !others.is_empty()
                && others.iter().all(|(i, _)| {
                    let Some(o) = self.line(*i) else { return false };
                    let (ox, oy) = (o[2] - o[0], o[3] - o[1]);
                    let ol = (ox * ox + oy * oy).sqrt().max(1e-9);
                    ((dx * ox + dy * oy) / (len * ol)).abs() < 1e-6
                });
            if perpendicular && !pin {
                for (i, w) in &others {
                    let at = chg.iter().position(|(c, _)| c == i);
                    let mut n = at.map(|k| chg[k].1).or_else(|| self.line(*i))?;
                    if *w == 0 {
                        (n[0], n[1]) = (p2[0], p2[1]);
                    } else {
                        (n[2], n[3]) = (p2[0], p2[1]);
                    }
                    match at {
                        Some(k) => chg[k].1 = n,
                        None => chg.push((*i, n)),
                    }
                }
                e.dots.extend(dots.into_iter().map(|d| (d, p2)));
            } else {
                e.add.push([p[0], p[1], p2[0], p2[1]]);
            }
        }
        // in drawing order, as the stores apply it
        chg.sort_by_key(|(i, _)| self.lines.iter().position(|(j, _)| j == i));
        e.change = chg;
        Some(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u32) -> ElementId {
        ElementId::from_u32(n)
    }

    /// An L from a pin at (0,0) over a bend at (0,100) to a free end at (100,100), and a dot in the middle of nowhere.
    fn ell() -> Fabric {
        Fabric { lines: vec![(id(1), [0.0, 0.0, 0.0, 100.0]), (id(2), [0.0, 100.0, 100.0, 100.0])], pins: vec![(id(9), [0.0, 0.0])], dots: vec![] }
    }

    #[test]
    fn a_run_goes_over_plain_bends_and_stops_at_pins() {
        let f = ell();
        assert_eq!(f.chain(id(2)), [id(1), id(2)]);
        assert_eq!(f.chain_ends(&f.chain(id(1))), Some(([0.0, 0.0], [100.0, 100.0])));
        assert!(!f.end_free(id(1), 0) && f.end_free(id(1), 1));
        assert_eq!(f.corner_partner(id(1), 1), Some(id(2)));
        assert_eq!(f.lines_through([0.0, 50.0]), [id(1)]);
    }

    #[test]
    fn dragging_a_bend_lays_both_lines_again() {
        let f = ell();
        let straight = |a: P, b: P| vec![a, b];
        let e = f.plan_end(id(1), 1, [50.0, 50.0], &straight).unwrap();
        assert_eq!(e.remove, [id(1), id(2)]);
        assert_eq!(e.add, [[0.0, 0.0, 50.0, 50.0], [100.0, 100.0, 50.0, 50.0]]);
        assert!(f.plan_end(id(1), 0, [10.0, 0.0], &straight).is_none(), "an end on a pin stays");
    }

    #[test]
    fn shifting_a_piece_stretches_its_perpendicular_neighbour_and_jogs_at_a_pin() {
        let f = ell();
        let e = f.plan_mid(id(2), [0.0, 20.0]).unwrap();
        assert_eq!(e.change, [(id(1), [0.0, 0.0, 0.0, 120.0]), (id(2), [0.0, 120.0, 100.0, 120.0])]);
        let e = f.plan_mid(id(1), [20.0, 0.0]).unwrap();
        assert_eq!(e.add, [[0.0, 0.0, 20.0, 0.0]], "a jog piece at the pin");
    }
}
