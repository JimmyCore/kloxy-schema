//! Geometry of wire ends, corners and junction dots on a page.

use crate::doc::Doc;

pub(super) type P = [f64; 2];
pub(super) const EPS: f64 = 0.01;

pub(super) fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS
}

pub(super) fn line_of(doc: &Doc, i: usize) -> Option<[f64; 4]> {
    let o = doc.objects.get(i)?;
    if o.raw_kind() != "Line" {
        return None;
    }
    let v = o.raw_nums("line")?;
    (v.len() >= 4).then(|| [v[0], v[1], v[2], v[3]])
}

/// Lines with an end on `p`: (index, end 0 or 1).
pub(super) fn ends_at(doc: &Doc, p: P, except: Option<usize>) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for i in 0..doc.objects.len() {
        if Some(i) == except {
            continue;
        }
        let Some(v) = line_of(doc, i) else { continue };
        if same([v[0], v[1]], p) {
            out.push((i, 0));
        }
        if same([v[2], v[3]], p) {
            out.push((i, 1));
        }
    }
    out
}

pub(super) fn on_pin(doc: &Doc, p: P) -> bool {
    doc.objects.iter().any(|o| o.raw_kind() == "sAns" && o.raw_nums("pt").map(|v| v.len() >= 2 && same([v[0], v[1]], p)).unwrap_or(false))
}

pub(super) fn dots_at(doc: &Doc, p: P) -> Vec<usize> {
    (0..doc.objects.len()).filter(|i| doc.objects[*i].raw_kind() == "Point" && doc.objects[*i].raw_nums("pt").map(|v| v.len() >= 2 && same([v[0], v[1]], p)).unwrap_or(false)).collect()
}

pub(super) fn on_segment(p: P, a: P, b: P, tol: f64) -> bool {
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

/// A plain bend: exactly two line ends, no connection, no dot, nothing passing through.
pub(super) fn plain_bend(doc: &Doc, p: P) -> bool {
    if ends_at(doc, p, None).len() != 2 || on_pin(doc, p) || !dots_at(doc, p).is_empty() {
        return false;
    }
    !(0..doc.objects.len()).any(|i| line_of(doc, i).map(|l| on_segment(p, [l[0], l[1]], [l[2], l[3]], EPS) && !same(p, [l[0], l[1]]) && !same(p, [l[2], l[3]])).unwrap_or(false))
}
