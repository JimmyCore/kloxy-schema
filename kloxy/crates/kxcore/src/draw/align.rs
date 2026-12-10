//! Guide lines when placing and moving devices: a connection lies at the **same height** or in the **same alignment**
//! as a connection of another device, or the device stands in the **middle of a path** (column of the form).
//!
//! The core decides and reports the lines (`InputOut::guides`); the UI only draws them. The guide lines snap
//! strongly (three quarters of a grid step around the pointer); Alt releases. Preview
//! and click use the same function.

use crate::draw::snap::SnapIndex;
use crate::workspace::{Document, Workspace};
use kxewf::draw::P;
use std::collections::HashSet;

/// Accuracy with which two connections lie at the same height.
const EPS: f64 = 0.01;
/// At most this many connections of the moved device are searched.
const MAX_PINS: usize = 32;
/// This many candidates per connection and direction (densely filled rows).
const MAX_CANDS: usize = 400;
/// At most this far along (pt) the other connection may be (about one A3 sheet: from the motor at the bottom to the fuse at the top).
const ALONG: f64 = 2000.0;
/// When dragging a selection with more connections than this (a block of several devices) the guide lines do not pull.
pub(crate) const PULL_MAX_PINS: usize = 12;
/// Snap range of the guide lines with grid, in grid steps: this close to the pointer an alignment, height or path middle snaps.
/// Under one grid step: the grid point next to an alignment stays reachable (the pointer only has to be closer to it).
const CATCH: f64 = 0.75;
/// How far the path centre line extends beyond the frame of the device.
const PATH_OVER: f64 = 30.0;

/// Result: the shift that creates the alignment (zero if already aligned or nothing in reach), and the lines.
#[derive(Default, Debug, Clone, PartialEq)]
pub(crate) struct Align {
    pub shift: P,
    pub guides: Vec<[f64; 4]>,
}

/// Best candidate of a direction: distance across (what the shift compensates), candidate and moved connection.
#[derive(Clone, Copy)]
struct Best {
    d: f64,
    along: f64,
    cand: P,
    pin: P,
}

fn better(b: &Option<Best>, d: f64, along: f64) -> bool {
    match b {
        None => true,
        Some(b) => d.abs() + 1e-9 < b.d.abs() || ((d.abs() - b.d.abs()).abs() <= 1e-9 && along < b.along),
    }
}

/// Key of a position to 0.01 (for the set of own connections).
fn key(p: P) -> (i64, i64) {
    ((p[0] / EPS).round() as i64, (p[1] / EPS).round() as i64)
}

/// Own connections (the moved devices at their old place) as a set: one lookup per candidate instead of a search.
pub(crate) fn own_set(own: &[P]) -> HashSet<(i64, i64)> {
    own.iter().map(|p| key(*p)).collect()
}

/// The nearest foreign connection across the direction `axis` (1: same height, 0: same alignment) within `reach` of one of the `pins`,
/// at most `ALONG` away along it. The candidates are checked from the cross position of the connection outwards (the exactly
/// matching row is not cut off by the limit even on densely filled sheets).
fn nearest_row(ix: &SnapIndex, pins: &[P], own: &HashSet<(i64, i64)>, axis: usize, reach: f64) -> Option<Best> {
    // pins_by_y holds (y, x), pins_by_x holds (x, y): the first value is the cross position
    let list = if axis == 1 { &ix.pins_by_y } else { &ix.pins_by_x };
    let other = 1 - axis;
    let mut best: Option<Best> = None;
    for p in pins.iter().take(MAX_PINS) {
        let q = p[axis];
        let mid = list.partition_point(|c| c[0] < q);
        let (mut lo, mut hi) = (mid, mid);
        for _ in 0..MAX_CANDS {
            // the nearer of the two neighbours first
            let dl = if lo > 0 { q - list[lo - 1][0] } else { f64::INFINITY };
            let dh = if hi < list.len() { list[hi][0] - q } else { f64::INFINITY };
            let c = if dl <= dh {
                if dl > reach {
                    break;
                }
                lo -= 1;
                list[lo]
            } else {
                if dh > reach {
                    break;
                }
                hi += 1;
                list[hi - 1]
            };
            let cand = if axis == 1 { [c[1], c[0]] } else { [c[0], c[1]] };
            // the same point is a connection, not an alignment; own connections (before the move) do not count
            if (cand[0] - p[0]).abs() < EPS && (cand[1] - p[1]).abs() < EPS || own.contains(&key(cand)) {
                continue;
            }
            let along = (cand[other] - p[other]).abs();
            if along > ALONG {
                continue;
            }
            let d = c[0] - q;
            if better(&best, d, along) {
                best = Some(Best { d, along, cand, pin: *p });
            }
        }
    }
    best
}

impl Document {
    /// Connections and frame of the objects `ids` (for moving; without connections no guide lines). At most a few
    /// thousand objects, otherwise nothing (nobody aligns a huge selection to a connection).
    pub(crate) fn drag_pins(&mut self, page: i64, ids: &[kxmodel::ElementId]) -> (Vec<P>, Option<[f64; 4]>) {
        if ids.is_empty() || ids.len() > 3000 || !crate::base::settings::align_guides() {
            return (vec![], None);
        }
        let set: std::collections::HashSet<kxmodel::ElementId> = ids.iter().copied().collect();
        let pins: Vec<P> = {
            let Some(m) = self.session.as_ref().and_then(|s| s.model(page)) else { return (vec![], None) };
            ids.iter().filter_map(|i| m.pin_at(*i)).map(|p| p.at).filter(|p| p[0].is_finite() && p[1].is_finite()).collect()
        };
        if pins.is_empty() {
            return (vec![], None);
        }
        let items = self.page_items(page);
        let mut f = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for it in items.iter().filter(|it| it.obj.is_some_and(|o| set.contains(&o))) {
            let b = kxsdk::geom::prim_bbox(&it.prim);
            if b.iter().all(|v| v.is_finite()) && b[0] <= b[2] {
                f = [f[0].min(b[0]), f[1].min(b[1]), f[2].max(b[2]), f[3].max(b[3])];
            }
        }
        (pins, (f[0] <= f[2]).then_some(f))
    }
}

impl Workspace {
    /// Guide lines for a device whose connections (absolute, snapped, before the alignment) are `pins` and whose frame
    /// is `frame`. `own`: connection positions that are no target (the moved devices at their old place). `pull`: may the position
    /// be shifted (off with Alt, when a magnet already pulled or a connection joined, and with a caught
    /// target point). `raw_off`: where the pointer stands relative to the snapped position.
    ///
    /// Pulling follows the pointer: if a connection (at the pointer, unsnapped) is at most `catch` from the alignment or height of
    /// another connection (with grid three quarters of a grid step), the device snaps there; likewise
    /// the middle of its connections onto the middle of a path (channel). Further away the grid applies again.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn align_guides(&self, page: i64, pins: &[P], frame: Option<[f64; 4]>, own: &HashSet<(i64, i64)>, tol: f64, pull: bool, raw_off: P) -> Align {
        let mut out = Align::default();
        if !crate::base::settings::align_guides() || self.tool.snap_free.get() || pins.is_empty() {
            return out;
        }
        let Some(ix) = self.snap_index(page) else { return out };
        let (grid, _) = self.doc.grid_of(page);
        let reach = self.doc.snap_reach(tol);
        let snapping = self.tool.grid_snap;
        // with grid below one grid step regardless of zoom (zooming out would otherwise grow the snap radius beyond the grid)
        let catch = if snapping { grid * CATCH } else { reach };
        // connections at the pointer (unsnapped): what snaps follows them
        let raw: Vec<P> = pins.iter().map(|p| [p[0] + raw_off[0], p[1] + raw_off[1]]).collect();
        let near = if pull { [nearest_row(&ix, &raw, own, 0, catch), nearest_row(&ix, &raw, own, 1, catch)] } else { [None, None] };
        // already exactly aligned (without pulling): only for the lines
        let exact = [nearest_row(&ix, pins, own, 0, EPS), nearest_row(&ix, pins, own, 1, EPS)];
        // middle of a path: the middle of the connections (the middle one for a three-pole device) on the middle of a column
        let (pmin, pmax) = pins.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[0]), hi.max(p[0])));
        let pm = (pmin + pmax) / 2.0;
        let col = (|| {
            let (x0, dx, n) = self.doc.session.as_ref()?.columns(page)?;
            let pw = self.doc.session.as_ref()?.doc(page)?.header().paths[2];
            // without a path division (width 0 or not a number) no path middle
            if dx <= 0.0 || n <= 0 || pw.is_nan() || pw <= 0.0 {
                return None;
            }
            let at = pm + raw_off[0];
            let k = ((at - x0) / dx).floor().clamp(0.0, (n - 1) as f64);
            Some(x0 + (k + 0.5) * dx)
        })();
        let mut shift = [0.0, 0.0];
        // per direction the nearest candidate at the pointer; vertically the path middle competes with the alignment of a connection
        let mut from: [Option<Best>; 2] = [None, None];
        for axis in 0..2 {
            if let Some(b) = near[axis] {
                shift[axis] = b.d + raw_off[axis];
                from[axis] = Some(b);
            }
        }
        let mut centered = false;
        if let Some(cc) = col.filter(|_| pull) {
            let d_raw = cc - (pm + raw_off[0]);
            if d_raw.abs() <= catch && near[0].is_none_or(|b| d_raw.abs() < b.d.abs()) {
                shift[0] = cc - pm;
                from[0] = None;
                centered = true;
            }
        }
        // drop small rounding remainders (a shift of 1e-12 is none)
        for v in shift.iter_mut() {
            if v.abs() < 1e-9 {
                *v = 0.0;
            }
        }
        out.shift = shift;
        // lines for the position after the shift: only what then fits exactly
        for axis in 0..2 {
            let line = |cand: P, pin: P| if axis == 1 { [cand[0], cand[1], pin[0], cand[1]] } else { [cand[0], cand[1], cand[0], pin[1]] };
            if let Some(b) = from[axis] {
                let pin = [b.pin[0] - raw_off[0] + shift[0], b.pin[1] - raw_off[1] + shift[1]];
                out.guides.push(line(b.cand, pin));
            } else if shift[axis] == 0.0 {
                if let Some(b) = exact[axis] {
                    out.guides.push(line(b.cand, b.pin));
                }
            }
        }
        if let Some(cc) = col {
            if centered || (pm + shift[0] - cc).abs() < EPS {
                let f = frame.unwrap_or([pmin, pins.iter().map(|p| p[1]).fold(f64::MAX, f64::min), pmax, pins.iter().map(|p| p[1]).fold(f64::MIN, f64::max)]);
                out.guides.push([cc, f[1] + shift[1] - PATH_OVER, cc, f[3] + shift[1] + PATH_OVER]);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ix_with(pins: &[P]) -> SnapIndex {
        let mut ix = SnapIndex::default();
        for p in pins {
            ix.pins_by_y.push([p[1], p[0]]);
            ix.pins_by_x.push(*p);
        }
        ix.pins_by_y.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        ix.pins_by_x.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        ix
    }

    #[test]
    fn same_height_finds_the_nearest_pin_in_the_row() {
        let ix = ix_with(&[[100.0, 200.0], [300.0, 200.0], [500.0, 203.0]]);
        let b = nearest_row(&ix, &[[420.0, 202.0]], &own_set(&[]), 1, 5.0).expect("Reihe in Reichweite");
        assert!((b.d - 1.0).abs() < 1e-9, "die nähere Höhe (203) gewinnt: {}", b.d);
        let b = nearest_row(&ix, &[[420.0, 200.0]], &own_set(&[]), 1, 5.0).unwrap();
        assert_eq!(b.d, 0.0);
        assert_eq!(b.cand, [300.0, 200.0], "bei gleicher Höhe der nächste Anschluss in der Reihe");
    }

    #[test]
    fn own_pins_and_the_same_point_do_not_count() {
        let ix = ix_with(&[[100.0, 200.0], [300.0, 200.0]]);
        assert!(nearest_row(&ix, &[[100.0, 200.0]], &own_set(&[[300.0, 200.0]]), 1, 5.0).is_none());
    }

    #[test]
    fn far_rows_do_not_count_and_dense_rows_find_the_exact_one() {
        let ix = ix_with(&[[3000.0, 200.0]]);
        assert!(nearest_row(&ix, &[[100.0, 202.0]], &own_set(&[]), 1, 5.0).is_none(), "2900 pt längs: zu weit");
        // 1000 connections just below the height, the exactly matching row above
        let mut pins: Vec<P> = (0..1000).map(|i| [100.0 + i as f64 * 0.1, 196.0 + (i % 3) as f64]).collect();
        pins.push([300.0, 200.0]);
        let ix = ix_with(&pins);
        let b = nearest_row(&ix, &[[420.0, 200.0]], &own_set(&[]), 1, 5.0).unwrap();
        assert_eq!(b.d, 0.0);
    }
}
