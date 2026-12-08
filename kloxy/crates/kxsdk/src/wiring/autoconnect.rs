//! Autoconnect proposals: free connection points of a device that lie exactly
//! above / below / beside a free point of the sheet get a straight wire
//! proposed (like EPLAN's autoconnect, but only as a proposal).
//!
//! A proposal is a straight line that
//! * runs along x or y exactly,
//! * passes through no device frame (the own one included: a pin on the top
//!   edge connects upwards),
//! * meets no other connection point on the way and does not run along an
//!   existing wire.
//!
//! Each free point is used once; shorter links win.

use crate::geom::P;

const EPS: f64 = 0.01;

/// Straight links from `sources` (free pins of the moved / placed devices) to
/// `targets` (free pins and open wire ends of the rest of the sheet).
/// `obstacles`: device frames, `wires`: wire segments, `pins`: all connection
/// points of the sheet, `max_len`: longest proposal.
pub fn propose_links(sources: &[P], targets: &[P], obstacles: &[[f64; 4]], wires: &[[f64; 4]], pins: &[P], max_len: f64) -> Vec<(P, P)> {
    propose_links_with(sources, targets, obstacles, wires, pins, max_len, &|_, _| true)
}

/// Like [`propose_links`]; `ok(source, target)` rules out pairs before the greedy choice (wrong direction out of a pin, a link
/// that would short two connections of the same device …), so an excluded pair never takes a target from a good one.
pub fn propose_links_with(sources: &[P], targets: &[P], obstacles: &[[f64; 4]], wires: &[[f64; 4]], pins: &[P], max_len: f64, ok: &dyn Fn(P, P) -> bool) -> Vec<(P, P)> {
    let mut cands: Vec<(f64, usize, usize)> = Vec::new();
    for (i, s) in sources.iter().enumerate() {
        for (j, t) in targets.iter().enumerate() {
            let (dx, dy) = ((t[0] - s[0]).abs(), (t[1] - s[1]).abs());
            let straight = (dx < EPS) != (dy < EPS);
            let len = dx.max(dy);
            if !straight || len > max_len || !ok(*s, *t) {
                continue;
            }
            if blocked(*s, *t, obstacles, wires, pins) {
                continue;
            }
            cands.push((len, i, j));
        }
    }
    cands.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let (mut used_s, mut used_t) = (vec![false; sources.len()], vec![false; targets.len()]);
    let mut out = Vec::new();
    for (_, i, j) in cands {
        if used_s[i] || used_t[j] {
            continue;
        }
        used_s[i] = true;
        used_t[j] = true;
        out.push((sources[i], targets[j]));
    }
    out
}

fn blocked(a: P, b: P, obstacles: &[[f64; 4]], wires: &[[f64; 4]], pins: &[P]) -> bool {
    let (x0, x1) = (a[0].min(b[0]), a[0].max(b[0]));
    let (y0, y1) = (a[1].min(b[1]), a[1].max(b[1]));
    // through a device frame (shrunk a little: pins sit on the edge)
    for f in obstacles {
        let (fx0, fy0, fx1, fy1) = (f[0].min(f[2]) + 1.0, f[1].min(f[3]) + 1.0, f[0].max(f[2]) - 1.0, f[1].max(f[3]) - 1.0);
        if fx0 >= fx1 || fy0 >= fy1 {
            continue;
        }
        if x1 > fx0 && x0 < fx1 && y1 > fy0 && y0 < fy1 {
            return true;
        }
    }
    // another connection point on the way
    let vertical = (a[0] - b[0]).abs() < EPS;
    let between = |p: P| {
        if vertical {
            (p[0] - a[0]).abs() < EPS && p[1] > y0 + EPS && p[1] < y1 - EPS
        } else {
            (p[1] - a[1]).abs() < EPS && p[0] > x0 + EPS && p[0] < x1 - EPS
        }
    };
    if pins.iter().any(|p| between(*p)) {
        return true;
    }
    // along an existing wire (overlap on the same line)
    for w in wires {
        if vertical && (w[0] - a[0]).abs() < EPS && (w[2] - a[0]).abs() < EPS {
            let (w0, w1) = (w[1].min(w[3]), w[1].max(w[3]));
            if w1.min(y1) - w0.max(y0) > EPS {
                return true;
            }
        }
        if !vertical && (w[1] - a[1]).abs() < EPS && (w[3] - a[1]).abs() < EPS {
            let (w0, w1) = (w[0].min(w[2]), w[0].max(w[2]));
            if w1.min(x1) - w0.max(x0) > EPS {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    // a device frame 100..140 x 200..240, pins on its top edge at x 110 / 130
    const FRAME: [f64; 4] = [100.0, 200.0, 140.0, 240.0];

    #[test]
    fn pins_below_open_ends_get_links() {
        let src = [[110.0, 240.0], [130.0, 240.0]];
        let tgt = [[110.0, 400.0], [130.0, 400.0], [300.0, 240.0]];
        let l = propose_links(&src, &tgt, &[FRAME], &[], &[], 1000.0);
        assert_eq!(l, vec![([110.0, 240.0], [110.0, 400.0]), ([130.0, 240.0], [130.0, 400.0])]);
    }

    #[test]
    fn never_through_a_device() {
        // pin on the top edge, target below the device: blocked by the own frame
        let l = propose_links(&[[110.0, 240.0]], &[[110.0, 100.0]], &[FRAME], &[], &[], 1000.0);
        assert!(l.is_empty());
    }

    #[test]
    fn nothing_in_between_and_not_along_a_wire() {
        let l = propose_links(&[[110.0, 240.0]], &[[110.0, 400.0]], &[], &[], &[[110.0, 300.0]], 1000.0);
        assert!(l.is_empty(), "a pin on the way");
        let l = propose_links(&[[110.0, 240.0]], &[[110.0, 400.0]], &[], &[[110.0, 350.0, 110.0, 380.0]], &[], 1000.0);
        assert!(l.is_empty(), "along a wire");
        // a wire crossing it is fine
        let l = propose_links(&[[110.0, 240.0]], &[[110.0, 400.0]], &[], &[[50.0, 300.0, 200.0, 300.0]], &[], 1000.0);
        assert_eq!(l.len(), 1);
    }

    #[test]
    fn shortest_wins_and_each_point_once() {
        let l = propose_links(&[[110.0, 240.0]], &[[110.0, 400.0], [110.0, 300.0]], &[], &[], &[], 1000.0);
        assert_eq!(l, vec![([110.0, 240.0], [110.0, 300.0])]);
        // too long
        assert!(propose_links(&[[0.0, 0.0]], &[[0.0, 500.0]], &[], &[], &[], 400.0).is_empty());
        // not straight
        assert!(propose_links(&[[0.0, 0.0]], &[[5.0, 500.0]], &[], &[], &[], 1000.0).is_empty());
    }
}
