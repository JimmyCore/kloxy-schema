//! Point lists of rectangles, ellipses, arcs and curves.

use crate::P;

pub fn rect_pts(x: f64, y: f64, w: f64, h: f64) -> Vec<P> {
    vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}

pub fn ellipse_pts(x: f64, y: f64, w: f64, h: f64) -> Vec<P> {
    let (cx, cy, rx, ry) = (x + w / 2.0, y + h / 2.0, w.abs() / 2.0, h.abs() / 2.0);
    let n = ((rx.max(ry) * 1.5) as usize).clamp(16, 96);
    (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            [cx + rx * a.cos(), cy + ry * a.sin()]
        })
        .collect()
}

/// QuickDraw arc convention: 0° = 12 o'clock, positive = clockwise.
pub fn arc_pts(x: f64, y: f64, w: f64, h: f64, start: f64, sweep: f64) -> Vec<P> {
    let (cx, cy, rx, ry) = (x + w / 2.0, y + h / 2.0, w.abs() / 2.0, h.abs() / 2.0);
    let n = ((sweep.abs() / 6.0) as usize).clamp(4, 90);
    (0..=n)
        .map(|i| {
            let deg = start + sweep * i as f64 / n as f64;
            let a = deg.to_radians();
            [cx + rx * a.sin(), cy + ry * a.cos()]
        })
        .collect()
}

pub fn rrect_pts(x: f64, y: f64, w: f64, h: f64, r: f64) -> Vec<P> {
    let (x0, x1) = (x.min(x + w), x.max(x + w));
    let (y0, y1) = (y.min(y + h), y.max(y + h));
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    let mut out = Vec::new();
    let corners = [(x1 - r, y0 + r, 270.0), (x1 - r, y1 - r, 0.0), (x0 + r, y1 - r, 90.0), (x0 + r, y0 + r, 180.0)];
    for (cx, cy, a0) in corners {
        for i in 0..=6 {
            let a = (a0 + 90.0 * i as f64 / 6.0).to_radians();
            out.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    out
}

/// The head of an arrow from `from` to `to`: a triangle at `to`; none for a line without length.
pub fn arrow_head(from: P, to: P) -> Option<Vec<P>> {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-6 {
        return None;
    }
    let (ux, uy) = (dx / len, dy / len);
    let (l, w) = (8.0, 3.0);
    let base = [to[0] - ux * l, to[1] - uy * l];
    Some(vec![to, [base[0] - uy * w, base[1] + ux * w], [base[0] + uy * w, base[1] - ux * w]])
}

/// Radius of a junction dot drawn with line width `w`.
pub fn dot_radius(w: f64) -> f64 {
    (w * 0.75).max(2.0)
}

/// The width a line is drawn with: a width of 0 or less is the thinnest line.
pub fn line_width(w: f64) -> f64 {
    if w <= 0.0 {
        0.25
    } else {
        w
    }
}

pub fn bezier_pts(pts: &[P]) -> Vec<P> {
    if pts.len() < 4 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    let mut i = 0;
    while i + 3 < pts.len() {
        let (p0, p1, p2, p3) = (pts[i], pts[i + 1], pts[i + 2], pts[i + 3]);
        for k in 1..=8 {
            let t = k as f64 / 8.0;
            let u = 1.0 - t;
            let b = |a: f64, b: f64, c: f64, d: f64| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
            out.push([b(p0[0], p1[0], p2[0], p3[0]), b(p0[1], p1[1], p2[1], p3[1])]);
        }
        i += 3;
    }
    out
}

/// Closed quadratic spline through midpoints (TrueType style).
pub fn qpath_pts(pts: &[P]) -> Vec<P> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mid = |a: P, b: P| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let mut out = Vec::new();
    for i in 0..n {
        let (a, c, b) = (mid(pts[i], pts[(i + 1) % n]), pts[(i + 1) % n], mid(pts[(i + 1) % n], pts[(i + 2) % n]));
        for k in 0..6 {
            let t = k as f64 / 6.0;
            let u = 1.0 - t;
            out.push([u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1]]);
        }
    }
    out
}

/// Closed outline around `rect = [x0, y0, x1, y1]`. `bump` is the width of one
/// scallop; each side gets a whole number of them. The first point equals the last.
pub fn cloud_pts(rect: [f64; 4], bump: f64) -> Vec<P> {
    let (x0, y0, x1, y1) = (rect[0].min(rect[2]), rect[1].min(rect[3]), rect[0].max(rect[2]), rect[1].max(rect[3]));
    let bump = bump.max(4.0);
    // corners counter-clockwise; the outside is on the right of the walking direction
    let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    let mut out: Vec<P> = Vec::new();
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-6 {
            continue;
        }
        let n = ((len / bump).round() as usize).max(1);
        let s = len / n as f64;
        let (ux, uy) = (dx / len, dy / len);
        // outward normal for a counter-clockwise walk
        let (nx, ny) = (uy, -ux);
        for k in 0..n {
            let start = [a[0] + ux * s * k as f64, a[1] + uy * s * k as f64];
            // half circle from `start` to `start + s`, bulging outward
            let steps = 8;
            for j in 0..steps {
                let t = j as f64 / steps as f64;
                let th = std::f64::consts::PI * t;
                let along = s * 0.5 * (1.0 - th.cos());
                let out_by = s * 0.5 * th.sin();
                out.push([start[0] + ux * along + nx * out_by, start[1] + uy * along + ny * out_by]);
            }
        }
    }
    if let Some(f) = out.first().copied() {
        out.push(f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_quickdraw() {
        // 0° = top, 90° sweep clockwise ends at the right
        let p = arc_pts(-1.0, -1.0, 2.0, 2.0, 0.0, 90.0);
        let (a, b) = (p[0], *p.last().unwrap());
        assert!((a[0]).abs() < 1e-9 && (a[1] - 1.0).abs() < 1e-9);
        assert!((b[0] - 1.0).abs() < 1e-9 && b[1].abs() < 1e-9);
    }
}
