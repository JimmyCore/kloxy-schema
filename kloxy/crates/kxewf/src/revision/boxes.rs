//! Bounding boxes of drawn objects and clustering of nearby boxes.

use crate::doc::Doc;
use crate::draw::{doc_items_with, Prim};
use crate::raw::Record;
use std::collections::HashMap;

fn prim_bbox(p: &Prim) -> Option<[f64; 4]> {
    let b = match p {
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
    };
    (b[0].is_finite() && b[2].is_finite() && b[0] <= b[2]).then_some(b)
}

pub(super) fn union(a: Option<[f64; 4]>, b: [f64; 4]) -> [f64; 4] {
    match a {
        Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
        None => b,
    }
}

pub(super) fn boxes_of(doc: &Doc, logos: &[Record]) -> HashMap<usize, [f64; 4]> {
    let mut m: HashMap<usize, [f64; 4]> = HashMap::new();
    let slots: HashMap<u32, usize> = doc.ids().into_iter().enumerate().map(|(i, id)| (id, i)).collect();
    for it in doc_items_with(doc, &logos.to_vec(), &()) {
        if let (Some(&o), Some(b)) = (it.obj.and_then(|id| slots.get(&id.as_u32())), prim_bbox(&it.prim)) {
            let e = m.get(&o).copied();
            m.insert(o, union(e, b));
        }
    }
    m
}

/// Clusters boxes closer than `gap`.
pub(super) type BoxItem = (usize, [f64; 4]);

pub(super) fn cluster(items: Vec<BoxItem>, gap: f64) -> Vec<Vec<BoxItem>> {
    let mut groups: Vec<(Vec<BoxItem>, [f64; 4])> = Vec::new();
    for it in items {
        let b = it.1;
        let mut hit: Option<usize> = None;
        let mut i = 0;
        while i < groups.len() {
            let g = groups[i].1;
            let near = b[0] <= g[2] + gap && b[2] >= g[0] - gap && b[1] <= g[3] + gap && b[3] >= g[1] - gap;
            if near {
                match hit {
                    None => {
                        groups[i].0.push(it);
                        groups[i].1 = union(Some(g), b);
                        hit = Some(i);
                    }
                    Some(h) => {
                        // the new box bridges two clusters: merge
                        let (v, gb) = groups.remove(i);
                        let h = if h > i { h - 1 } else { h };
                        groups[h].0.extend(v);
                        groups[h].1 = union(Some(groups[h].1), gb);
                        continue;
                    }
                }
            }
            i += 1;
        }
        if hit.is_none() {
            groups.push((vec![it], b));
        }
    }
    groups.into_iter().map(|g| g.0).collect()
}

pub(super) fn box_of(v: &[(usize, [f64; 4])]) -> [f64; 4] {
    v.iter().fold(None, |a, x| Some(union(a, x.1))).unwrap_or([0.0; 4])
}
