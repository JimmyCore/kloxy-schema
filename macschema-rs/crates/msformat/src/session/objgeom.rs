//! Geometry of single drawing objects for the inspector: the frame
//! (`rect x y w h`) of rectangles, ovals, arcs and texts.

use super::Session;
use crate::num::fmt_nums;

/// Object kinds whose geometry is a `rect` line.
pub fn has_rect(kind: &str) -> bool {
    let base = crate::style::base_kind(kind);
    matches!(base, "Rect" | "RRect" | "Oval" | "Arc" | "Text") && !kind.ends_with("_arr")
}

impl Session {
    /// Frame (x, y, w, h) of a rectangle, oval, arc or text.
    pub fn obj_rect(&self, num: i64, idx: usize) -> Option<[f64; 4]> {
        let o = self.doc(num)?.objects.get(idx)?;
        if !has_rect(&o.raw_kind()) {
            return None;
        }
        let v = o.raw_nums("rect")?;
        (v.len() >= 4).then(|| [v[0], v[1], v[2], v[3]])
    }

    /// Sets the frame of a rectangle, oval, arc or text (width / height ≥ 1).
    pub fn set_obj_rect(&mut self, num: i64, idx: usize, r: [f64; 4]) -> bool {
        if self.obj_rect(num, idx).is_none() {
            return false;
        }
        let r = [r[0], r[1], r[2].max(1.0), r[3].max(1.0)];
        let Some(d) = self.doc_mut(num) else { return false };
        d.objects[idx].rec.set("rect", &fmt_nums(&r));
        true
    }
}
