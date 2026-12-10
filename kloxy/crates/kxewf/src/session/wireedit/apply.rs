//! Applying a wire edit: changing, removing and adding lines, splitting and tidying.

use super::geometry::*;
use super::plan::{slots, WireEdit};
use crate::num::fmt_nums;
use crate::session::Session;
use std::collections::{HashMap, HashSet};

impl Session {
    /// Applies a planned edit. `auto_dots`: set junction dots where needed.
    /// Returns the new segments (after tidying).
    pub fn apply_wire_edit(&mut self, num: i64, e: &WireEdit, auto_dots: bool) -> Vec<kxmodel::ElementId> {
        self.apply_wire_edit_map(num, e, auto_dots).1
    }

    /// Like [`Session::apply_wire_edit`]; also returns where every object
    /// index of before the edit ends up (None = removed).
    pub(crate) fn apply_wire_edit_map(&mut self, num: i64, e: &WireEdit, auto_dots: bool) -> (Vec<Option<usize>>, Vec<kxmodel::ElementId>) {
        let Some(doc) = self.doc(num) else { return (vec![], vec![]) };
        let e = &slots(e, doc);
        let n0 = doc.objects.len();
        let mut map: Vec<Option<usize>> = (0..n0).map(Some).collect();
        let fallback = e.style_from.and_then(|i| doc.objects.get(i)).map(|o| o.style.clone()).unwrap_or_else(crate::session::default_line_style);
        let styles: Vec<crate::style::Style> = (0..e.add.len()).map(|k| e.add_from.get(k).and_then(|i| doc.objects.get(*i)).map(|o| o.style.clone()).unwrap_or_else(|| fallback.clone())).collect();
        let touched = e.touched(doc);
        let Some(doc) = self.doc_mut(num) else { return (map, vec![]) };
        for (i, v) in &e.change {
            if let Some(o) = doc.objects.get_mut(*i) {
                o.rec.set("line", &fmt_nums(v));
            }
        }
        for (i, p) in &e.dots {
            if let Some(o) = doc.objects.get_mut(*i) {
                o.rec.set("pt", &fmt_nums(p));
            }
        }
        let mut rm = e.remove.clone();
        rm.sort_unstable();
        rm.dedup();
        for i in rm.into_iter().rev() {
            if i < doc.objects.len() {
                doc.objects.remove(i);
                track_removal(&mut map, i, None);
            }
        }
        let mut new = Vec::new();
        for (l, st) in e.add.iter().zip(styles.iter()) {
            new.extend(self.add_line(num, [l[0], l[1]], [l[2], l[3]], st));
        }
        if auto_dots && !new.is_empty() {
            self.auto_junctions(num, &new);
        }
        // ids before tidying up, to know which line merged into which
        let mut cur = self.doc(num).map(|d| d.ids()).unwrap_or_default();
        let mut into: HashMap<u32, Option<u32>> = HashMap::new();
        for (r, repl) in self.tidy_wires_at(num, &touched) {
            track_removal(&mut map, r, repl);
            if r < cur.len() {
                let gone = cur.remove(r);
                into.insert(gone, repl.map(|k| if k > r { k - 1 } else { k }).and_then(|k| cur.get(k).copied()));
            }
        }
        // a new line merged into another one is now that one; a deleted one falls away
        let follow = |mut id: u32| {
            while let Some(next) = into.get(&id) {
                id = (*next)?;
            }
            Some(id)
        };
        let mut seen = HashSet::new();
        let new = new.into_iter().filter_map(|id| follow(id.as_u32())).filter(|id| seen.insert(*id)).map(kxmodel::ElementId::from_u32).collect();
        (map, new)
    }

    /// Removes zero-length lines and merges two collinear lines that meet at
    /// a plain vertex (no connection, no dot, no third line) at `pts`.
    /// Returns the removals in order: (index at that moment, merged into).
    pub fn tidy_wires_at(&mut self, num: i64, pts: &[P]) -> Vec<(usize, Option<usize>)> {
        let mut log = Vec::new();
        // zero-length lines first
        let zero: Vec<usize> = match self.doc(num) {
            Some(d) => (0..d.objects.len()).filter(|i| line_of(d, *i).map(|l| same([l[0], l[1]], [l[2], l[3]])).unwrap_or(false)).collect(),
            None => return log,
        };
        if !zero.is_empty() {
            if let Some(d) = self.doc_mut(num) {
                for i in zero.into_iter().rev() {
                    d.objects.remove(i);
                    log.push((i, None));
                }
            }
        }
        for p in pts {
            let plan = {
                let Some(d) = self.doc(num) else { return log };
                let ends = ends_at(d, *p, None);
                if ends.len() != 2 || ends[0].0 == ends[1].0 || on_pin(d, *p) || !dots_at(d, *p).is_empty() {
                    continue;
                }
                let far = |(i, w): (usize, usize)| line_of(d, i).map(|l| if w == 0 { [l[2], l[3]] } else { [l[0], l[1]] });
                let (Some(fa), Some(fb)) = (far(ends[0]), far(ends[1])) else { continue };
                let (ux, uy) = (fa[0] - p[0], fa[1] - p[1]);
                let (vx, vy) = (fb[0] - p[0], fb[1] - p[1]);
                let cross = ux * vy - uy * vx;
                let dot = ux * vx + uy * vy;
                let scale = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-9);
                if (cross / scale).abs() > 1e-6 || dot >= 0.0 {
                    continue;
                }
                (ends[0].0, ends[1].0, fa, fb)
            };
            let (keep, drop, fa, fb) = plan;
            if let Some(d) = self.doc_mut(num) {
                if let Some(o) = d.objects.get_mut(keep) {
                    o.rec.set("line", &fmt_nums(&[fa[0], fa[1], fb[0], fb[1]]));
                }
                if drop < d.objects.len() {
                    d.objects.remove(drop);
                    log.push((drop, Some(keep)));
                }
            }
        }
        log
    }

    /// Inserts a bend point: the line is split at `at` (which must lie on it).
    pub fn split_wire(&mut self, num: i64, id: kxmodel::ElementId, at: P) -> Option<(kxmodel::ElementId, kxmodel::ElementId)> {
        let doc = self.doc(num)?;
        let idx = doc.slot_of(id.as_u32())?;
        let l = line_of(doc, idx)?;
        let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
        if !on_segment(at, a, b, 0.5) || same(at, a) || same(at, b) {
            return None;
        }
        let style = doc.objects[idx].style.clone();
        let d = self.doc_mut(num)?;
        d.objects[idx].rec.set("line", &fmt_nums(&[a[0], a[1], at[0], at[1]]));
        let j = self.add_line(num, at, b, &style)?;
        Some((id, j))
    }
}

/// Updates an index map after object `r` was removed (`repl`: merged into).
fn track_removal(map: &mut [Option<usize>], r: usize, repl: Option<usize>) {
    let repl = repl.map(|k| if k > r { k - 1 } else { k });
    for m in map.iter_mut() {
        if let Some(x) = *m {
            *m = if x == r {
                repl
            } else if x > r {
                Some(x - 1)
            } else {
                Some(x)
            };
        }
    }
}
