//! Fang-Spur: alignment with connection points while drawing and moving.
//!
//! Is the cursor (or a moved connection point) nearly level with a point of
//! the sheet, that coordinate is taken over exactly and a guide is shown from
//! the point to the cursor – like object snap tracking in CAD programs.
//! Plans only; the editor draws the guides.

use crate::geom::P;

/// A guide: from the point of the sheet to the aligned position.
pub type Guide = (P, P);

/// Aligns `p` (already snapped to the grid) with `pts`: an x and a y within
/// `reach` of the raw cursor `raw` are taken over, from points at most `span`
/// away along the guide. Returns the point and the guides (at most one
/// vertical, one horizontal).
pub fn track_point(raw: P, p: P, pts: &[P], reach: f64, span: f64) -> (P, Vec<Guide>) {
    let pts: Vec<P> = pts.iter().copied().filter(|c| (c[0] - raw[0]).abs() <= span && (c[1] - raw[1]).abs() <= span).collect();
    let pts = pts.as_slice();
    let mut out = p;
    let mut guides = Vec::new();
    // vertical guide: same x
    if let Some(c) = nearest(pts, |c| (c[0] - raw[0]).abs(), |c| (c[1] - raw[1]).abs(), reach) {
        out[0] = c[0];
        guides.push((c, [0.0, 0.0]));
    }
    // horizontal guide: same y
    if let Some(c) = nearest(pts, |c| (c[1] - raw[1]).abs(), |c| (c[0] - raw[0]).abs(), reach) {
        out[1] = c[1];
        guides.push((c, [0.0, 0.0]));
    }
    for g in guides.iter_mut() {
        g.1 = out;
    }
    // a guide from a point onto itself shows nothing
    guides.retain(|g| (g.0[0] - g.1[0]).abs() > 0.01 || (g.0[1] - g.1[1]).abs() > 0.01);
    (out, guides)
}

/// Aligns moved points: `moving` shifted by `off` (snapped) is compared with
/// `others` (at most `span` away along the guide); the smallest correction
/// within `reach` per axis is applied to the offset. Returns the offset and
/// the guides.
pub fn track_offset(moving: &[P], others: &[P], off: P, reach: f64, span: f64) -> (P, Vec<Guide>) {
    let mut best_x: Option<(f64, f64)> = None; // (|dx|, correction)
    let mut best_y: Option<(f64, f64)> = None;
    for m in moving {
        let q = [m[0] + off[0], m[1] + off[1]];
        for o in others {
            if (o[0] - q[0]).abs() > span || (o[1] - q[1]).abs() > span {
                continue;
            }
            let dx = o[0] - q[0];
            if dx.abs() <= reach && best_x.map(|b| dx.abs() < b.0).unwrap_or(true) {
                best_x = Some((dx.abs(), dx));
            }
            let dy = o[1] - q[1];
            if dy.abs() <= reach && best_y.map(|b| dy.abs() < b.0).unwrap_or(true) {
                best_y = Some((dy.abs(), dy));
            }
        }
    }
    let off = [off[0] + best_x.map(|b| b.1).unwrap_or(0.0), off[1] + best_y.map(|b| b.1).unwrap_or(0.0)];
    // guides: every moved point that now lines up exactly, to the nearest such point
    let mut guides = Vec::new();
    for m in moving {
        let q = [m[0] + off[0], m[1] + off[1]];
        if best_x.is_some() {
            if let Some(o) = nearest(others, |o| (o[0] - q[0]).abs(), |o| (o[1] - q[1]).abs(), 0.01) {
                if (o[1] - q[1]).abs() > 0.01 {
                    guides.push((o, q));
                }
            }
        }
        if best_y.is_some() {
            if let Some(o) = nearest(others, |o| (o[1] - q[1]).abs(), |o| (o[0] - q[0]).abs(), 0.01) {
                if (o[0] - q[0]).abs() > 0.01 {
                    guides.push((o, q));
                }
            }
        }
    }
    (off, guides)
}

/// Point with `off_axis(c) <= reach`, smallest off-axis distance first, then
/// the nearest along the axis.
fn nearest(pts: &[P], off_axis: impl Fn(P) -> f64, along: impl Fn(P) -> f64, reach: f64) -> Option<P> {
    let mut best: Option<(f64, f64, P)> = None;
    for &c in pts {
        let a = off_axis(c);
        if a > reach {
            continue;
        }
        let b = along(c);
        let better = match best {
            None => true,
            Some((ba, bb, _)) => a < ba - 1e-9 || ((a - ba).abs() <= 1e-9 && b < bb),
        };
        if better {
            best = Some((a, b, c));
        }
    }
    best.map(|b| b.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_takes_over_x_and_y() {
        let pts = [[100.0, 500.0], [300.0, 200.0]];
        let (p, g) = track_point([102.0, 197.0], [100.0, 200.0], &pts, 4.0, 1000.0);
        assert_eq!(p, [100.0, 200.0]);
        assert_eq!(g.len(), 2);
        // off the grid: the point wins over the grid
        let (p, g) = track_point([101.5, 50.0], [100.0, 50.0], &[[101.5, 400.0]], 4.0, 1000.0);
        assert_eq!(p, [101.5, 50.0]);
        assert_eq!(g, vec![([101.5, 400.0], [101.5, 50.0])]);
    }

    #[test]
    fn far_points_do_nothing() {
        let (p, g) = track_point([150.0, 150.0], [150.0, 150.0], &[[100.0, 100.0]], 4.0, 1000.0);
        assert_eq!(p, [150.0, 150.0]);
        assert!(g.is_empty());
        // too far along the guide: ignored
        let (p, _) = track_point([101.0, 0.0], [100.0, 0.0], &[[101.5, 900.0]], 4.0, 300.0);
        assert_eq!(p, [100.0, 0.0]);
    }

    #[test]
    fn moved_pin_lines_up_with_a_wire_end() {
        // a device pin at (98, 0) moved by (0, -50) lines up with a wire end at x 100
        let (off, g) = track_offset(&[[98.0, 0.0]], &[[100.0, 300.0]], [0.0, -50.0], 4.0, 1000.0);
        assert_eq!(off, [2.0, -50.0]);
        assert_eq!(g, vec![([100.0, 300.0], [100.0, -50.0])]);
        // nothing near: offset unchanged
        let (off, g) = track_offset(&[[0.0, 0.0]], &[[100.0, 300.0]], [10.0, 10.0], 4.0, 1000.0);
        assert_eq!(off, [10.0, 10.0]);
        assert!(g.is_empty());
    }
}
