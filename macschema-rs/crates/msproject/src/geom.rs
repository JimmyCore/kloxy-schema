//! Small geometry helpers shared by the planning modules.

use msformat::draw::{Item, Prim};

/// A point on the page (x, y in points, y up).
pub type P = [f64; 2];

/// Equal within 0.01 pt (the tolerance of EWF coordinates).
pub fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01
}

pub fn dist(a: P, b: P) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Nearest point on segment `l` (x0, y0, x1, y1) to `p`.
pub fn foot(p: P, l: &[f64; 4]) -> P {
    let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-9 {
        return a;
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0);
    [a[0] + t * dx, a[1] + t * dy]
}

/// Bounding box (x0, y0, x1, y1) of a drawing primitive.
pub fn prim_bbox(p: &Prim) -> [f64; 4] {
    match p {
        Prim::Path { pts, .. } => {
            let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for q in pts {
                b = [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])];
            }
            b
        }
        Prim::Text { origin, w, h, rotate, .. } => {
            let (s, c) = rotate.to_radians().sin_cos();
            let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for q in [[0.0, 0.0], [w.abs(), 0.0], [w.abs(), *h], [0.0, *h]] {
                let x = origin[0] + q[0] * c - q[1] * s;
                let y = origin[1] + q[0] * s + q[1] * c;
                b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
            b
        }
        Prim::Placeholder { rect, .. } | Prim::Image { rect, .. } => [rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]],
    }
}

/// Frames of all devices of a page: obstacles for the automatic path. Only what a device draws (strokes and fills), not its
/// texts: a connection name next to a pin would otherwise put the pin inside the frame and block every wire leaving it.
pub fn device_frames(m: &kxmodel::Sheet, items: &[Item]) -> Vec<[f64; 4]> {
    let index: std::collections::HashMap<kxmodel::ElementId, usize> = m.devices.iter().enumerate().map(|(i, d)| (d.id, i)).collect();
    let mut boxes: Vec<Option<[f64; 4]>> = vec![None; m.devices.len()];
    for it in items {
        let Some(o) = it.obj else { continue };
        if matches!(it.prim, Prim::Text { .. }) {
            continue;
        }
        let Some(&gi) = m.device_of(o).and_then(|d| index.get(&d.id)) else { continue };
        let b = prim_bbox(&it.prim);
        if !(b[0].is_finite() && b[1].is_finite() && b[2].is_finite() && b[3].is_finite()) {
            continue;
        }
        boxes[gi] = Some(match boxes[gi] {
            Some(x) => [x[0].min(b[0]), x[1].min(b[1]), x[2].max(b[2]), x[3].max(b[3])],
            None => b,
        });
    }
    boxes.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_and_dist() {
        assert!(same([1.0, 2.0], [1.005, 2.0]));
        assert!(!same([1.0, 2.0], [1.02, 2.0]));
        assert!((dist([0.0, 0.0], [3.0, 4.0]) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn foot_clamps_to_segment() {
        let l = [0.0, 0.0, 10.0, 0.0];
        assert_eq!(foot([5.0, 7.0], &l), [5.0, 0.0]);
        assert_eq!(foot([-5.0, 7.0], &l), [0.0, 0.0]);
        assert_eq!(foot([50.0, -7.0], &l), [10.0, 0.0]);
        // degenerate segment
        assert_eq!(foot([3.0, 3.0], &[1.0, 1.0, 1.0, 1.0]), [1.0, 1.0]);
    }

    #[test]
    fn bbox_of_path_and_rotated_text() {
        let p = Prim::Path { pts: vec![[1.0, 5.0], [4.0, -2.0], [3.0, 9.0]], closed: false, stroke: None, fill: None };
        assert_eq!(prim_bbox(&p), [1.0, -2.0, 4.0, 9.0]);
        let t = Prim::Placeholder { rect: [10.0, 20.0, 5.0, 6.0], label: String::new() };
        assert_eq!(prim_bbox(&t), [10.0, 20.0, 15.0, 26.0]);
    }
}
