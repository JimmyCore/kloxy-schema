//! Editing existing wires: drag an end or corner (the path is re-routed with
//! the chosen line mode), move a whole segment sideways, insert a bend,
//! tidy up.
//!
//! Wires stay plain `Obj Line` segments. Ends on a device connection are
//! never detached: moving a segment away from a connection adds a short
//! jog segment instead, so EWF's nets keep working.

use super::Session;
use crate::doc::Doc;
use crate::num::fmt_nums;
use kxmodel::ElementId;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

type P = [f64; 2];
const EPS: f64 = 0.01;

fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS
}

fn line_of(doc: &Doc, i: usize) -> Option<[f64; 4]> {
    let o = doc.objects.get(i)?;
    if o.raw_kind() != "Line" {
        return None;
    }
    let v = o.raw_nums("line")?;
    (v.len() >= 4).then(|| [v[0], v[1], v[2], v[3]])
}

/// Lines with an end on `p`: (index, end 0 or 1).
fn ends_at(doc: &Doc, p: P, except: Option<usize>) -> Vec<(usize, usize)> {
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

fn on_pin(doc: &Doc, p: P) -> bool {
    doc.objects.iter().any(|o| o.raw_kind() == "sAns" && o.raw_nums("pt").map(|v| v.len() >= 2 && same([v[0], v[1]], p)).unwrap_or(false))
}

fn dots_at(doc: &Doc, p: P) -> Vec<usize> {
    (0..doc.objects.len()).filter(|i| doc.objects[*i].raw_kind() == "Point" && doc.objects[*i].raw_nums("pt").map(|v| v.len() >= 2 && same([v[0], v[1]], p)).unwrap_or(false)).collect()
}

fn on_segment(p: P, a: P, b: P, tol: f64) -> bool {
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

/// A planned change of the wires on one page.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct WireEdit {
    /// existing lines with new geometry
    pub change: Vec<(ElementId, [f64; 4])>,
    /// lines to delete
    pub remove: Vec<ElementId>,
    /// new segments
    pub add: Vec<[f64; 4]>,
    /// junction dots to move
    pub dots: Vec<(ElementId, P)>,
    /// the new segments take the style of this line
    pub style_from: Option<ElementId>,
    /// per new segment: the line whose style it takes (falls back to `style_from`)
    pub add_from: Vec<ElementId>,
}

/// The same plan with places in the object list (the planning walks the list).
#[derive(Default, Clone, Debug)]
struct SlotEdit {
    change: Vec<(usize, [f64; 4])>,
    remove: Vec<usize>,
    add: Vec<[f64; 4]>,
    dots: Vec<(usize, P)>,
    style_from: Option<usize>,
    add_from: Vec<usize>,
}

impl SlotEdit {
    /// The plan in ids (`ids`: the ids of the page in list order).
    fn ids(self, ids: &[u32]) -> WireEdit {
        let id = |i: usize| ElementId::from_u32(ids[i]);
        WireEdit {
            change: self.change.into_iter().map(|(i, l)| (id(i), l)).collect(),
            remove: self.remove.into_iter().map(id).collect(),
            add: self.add,
            dots: self.dots.into_iter().map(|(i, p)| (id(i), p)).collect(),
            style_from: self.style_from.map(id),
            add_from: self.add_from.into_iter().map(id).collect(),
        }
    }
}

impl WireEdit {
    /// The plan in places of `doc` (what is no longer there falls away; a style taken from such a line falls back to
    /// `style_from`).
    fn slots(&self, doc: &Doc) -> SlotEdit {
        let at: HashMap<u32, usize> = doc.ids().into_iter().enumerate().map(|(i, id)| (id, i)).collect();
        let slot = |id: &ElementId| at.get(&id.as_u32()).copied();
        SlotEdit {
            change: self.change.iter().filter_map(|(i, l)| Some((slot(i)?, *l))).collect(),
            remove: self.remove.iter().filter_map(slot).collect(),
            add: self.add.clone(),
            dots: self.dots.iter().filter_map(|(i, p)| Some((slot(i)?, *p))).collect(),
            style_from: self.style_from.as_ref().and_then(slot),
            add_from: self.add_from.iter().map(|i| slot(i).unwrap_or(usize::MAX)).collect(),
        }
    }
}

impl SlotEdit {
    /// All points where a vertex was created, moved or removed.
    fn touched(&self, doc: &Doc) -> Vec<P> {
        let mut v: Vec<P> = Vec::new();
        for (_, l) in &self.change {
            v.push([l[0], l[1]]);
            v.push([l[2], l[3]]);
        }
        for l in &self.add {
            v.push([l[0], l[1]]);
            v.push([l[2], l[3]]);
        }
        for i in &self.remove {
            if let Some(l) = line_of(doc, *i) {
                v.push([l[0], l[1]]);
                v.push([l[2], l[3]]);
            }
        }
        v
    }
}

impl Session {
    /// Can this end be dragged? Ends on a device connection are fixed.
    pub fn wire_end_free(&self, num: i64, id: kxmodel::ElementId, end: usize) -> bool {
        let Some(doc) = self.doc(num) else { return false };
        let Some(v) = doc.slot_of(id.as_u32()).and_then(|idx| line_of(doc, idx)) else { return false };
        let p = if end == 0 { [v[0], v[1]] } else { [v[2], v[3]] };
        !on_pin(doc, p)
    }

    /// Is the end at a corner (shared with exactly one other line, no dot)?
    pub fn wire_corner_partner(&self, num: i64, id: kxmodel::ElementId, end: usize) -> Option<kxmodel::ElementId> {
        let doc = self.doc(num)?;
        let idx = doc.slot_of(id.as_u32())?;
        let v = line_of(doc, idx)?;
        let p = if end == 0 { [v[0], v[1]] } else { [v[2], v[3]] };
        let others = ends_at(doc, p, Some(idx));
        (others.len() == 1 && !on_pin(doc, p) && dots_at(doc, p).is_empty()).then(|| doc.ids_at(&[others[0].0]).first().copied()).flatten()
    }

    /// Dragging an end (or corner) of line `idx` to `to`: every line that
    /// ends there is re-routed from its far end with `route`.
    pub fn plan_wire_end(&self, num: i64, id: kxmodel::ElementId, end: usize, to: P, route: &dyn Fn(P, P) -> Vec<P>) -> Option<WireEdit> {
        let doc = self.doc(num)?;
        let idx = doc.slot_of(id.as_u32())?;
        let v = line_of(doc, idx)?;
        let p = if end == 0 { [v[0], v[1]] } else { [v[2], v[3]] };
        if on_pin(doc, p) || same(p, to) {
            return None;
        }
        let mut e = SlotEdit { style_from: Some(idx), ..Default::default() };
        for (i, w) in ends_at(doc, p, None) {
            let l = line_of(doc, i)?;
            let far = if w == 0 { [l[2], l[3]] } else { [l[0], l[1]] };
            e.remove.push(i);
            if !same(far, to) {
                for s in route(far, to).windows(2) {
                    if !same(s[0], s[1]) {
                        e.add.push([s[0][0], s[0][1], s[1][0], s[1][1]]);
                    }
                }
            }
        }
        for d in dots_at(doc, p) {
            e.dots.push((d, to));
        }
        Some(e.ids(&doc.ids()))
    }

    /// Moving the whole segment `idx` by `t`. Perpendicular neighbours are
    /// stretched; any other attached end (connection, dot, other angle)
    /// stays and gets a jog segment; a free end simply moves along.
    pub fn plan_wire_mid(&self, num: i64, id: kxmodel::ElementId, t: P) -> Option<WireEdit> {
        let doc = self.doc(num)?;
        let idx = doc.slot_of(id.as_u32())?;
        let l = line_of(doc, idx)?;
        if t[0].abs() < EPS && t[1].abs() < EPS {
            return None;
        }
        let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
        let (a2, b2) = ([a[0] + t[0], a[1] + t[1]], [b[0] + t[0], b[1] + t[1]]);
        let mut e = SlotEdit { style_from: Some(idx), ..Default::default() };
        let mut chg: BTreeMap<usize, [f64; 4]> = BTreeMap::new();
        chg.insert(idx, [a2[0], a2[1], b2[0], b2[1]]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt().max(1e-9);
        for (p, p2) in [(a, a2), (b, b2)] {
            let others = ends_at(doc, p, Some(idx));
            let pin = on_pin(doc, p);
            let dots = dots_at(doc, p);
            if others.is_empty() && !pin && dots.is_empty() {
                continue;
            }
            let perpendicular = !others.is_empty()
                && others.iter().all(|(i, _)| {
                    let Some(o) = line_of(doc, *i) else { return false };
                    let (ox, oy) = (o[2] - o[0], o[3] - o[1]);
                    let ol = (ox * ox + oy * oy).sqrt().max(1e-9);
                    ((dx * ox + dy * oy) / (len * ol)).abs() < 1e-6
                });
            if perpendicular && !pin {
                for (i, w) in &others {
                    let cur = chg.get(i).copied().or_else(|| line_of(doc, *i)).unwrap();
                    let mut n = cur;
                    if *w == 0 {
                        n[0] = p2[0];
                        n[1] = p2[1];
                    } else {
                        n[2] = p2[0];
                        n[3] = p2[1];
                    }
                    chg.insert(*i, n);
                }
                for d in dots {
                    e.dots.push((d, p2));
                }
            } else {
                e.add.push([p[0], p[1], p2[0], p2[1]]);
            }
        }
        e.change = chg.into_iter().collect();
        Some(e.ids(&doc.ids()))
    }

    /// Applies a planned edit. `auto_dots`: set junction dots where needed.
    /// Returns the new segments (after tidying).
    pub fn apply_wire_edit(&mut self, num: i64, e: &WireEdit, auto_dots: bool) -> Vec<kxmodel::ElementId> {
        self.apply_wire_edit_map(num, e, auto_dots).1
    }

    /// Like [`Session::apply_wire_edit`]; also returns where every object
    /// index of before the edit ends up (None = removed).
    pub(crate) fn apply_wire_edit_map(&mut self, num: i64, e: &WireEdit, auto_dots: bool) -> (Vec<Option<usize>>, Vec<kxmodel::ElementId>) {
        let Some(doc) = self.doc(num) else { return (vec![], vec![]) };
        let e = &e.slots(doc);
        let n0 = doc.objects.len();
        let mut map: Vec<Option<usize>> = (0..n0).map(Some).collect();
        let fallback = e.style_from.and_then(|i| doc.objects.get(i)).map(|o| o.style.clone()).unwrap_or_else(super::default_line_style);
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

    /// Lines passing through (or ending at) `p`.
    pub fn lines_through(&self, num: i64, p: P) -> Vec<kxmodel::ElementId> {
        let Some(doc) = self.doc(num) else { return vec![] };
        let v: Vec<usize> = (0..doc.objects.len()).filter(|i| line_of(doc, *i).map(|l| on_segment(p, [l[0], l[1]], [l[2], l[3]], 0.5)).unwrap_or(false)).collect();
        doc.ids_at(&v)
    }

    /// The whole wire run ("Leitungszug") that line `idx` belongs to: all
    /// segments joined at plain bends (exactly two line ends, no device
    /// connection, no junction dot, no branch on the bend).
    pub fn wire_chain(&self, num: i64, id: kxmodel::ElementId) -> Vec<kxmodel::ElementId> {
        let Some(doc) = self.doc(num) else { return vec![] };
        let Some(idx) = doc.slot_of(id.as_u32()) else { return vec![] };
        doc.ids_at(&self.wire_chain_slots(num, idx))
    }

    /// Like `wire_chain`, with places in the object list (for the plans of the wire handles, which work with places).
    pub fn wire_chain_slots(&self, num: i64, idx: usize) -> Vec<usize> {
        let Some(doc) = self.doc(num) else { return vec![] };
        if line_of(doc, idx).is_none() {
            return vec![];
        }
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        let mut todo = vec![idx];
        while let Some(i) = todo.pop() {
            if !seen.insert(i) {
                continue;
            }
            let Some(l) = line_of(doc, i) else { continue };
            for p in [[l[0], l[1]], [l[2], l[3]]] {
                if !plain_bend(doc, p) {
                    continue;
                }
                for (j, _) in ends_at(doc, p, Some(i)) {
                    if !seen.contains(&j) {
                        todo.push(j);
                    }
                }
            }
        }
        seen.into_iter().collect()
    }

    /// The two open ends of a wire run (None for a closed loop).
    pub fn chain_ends(&self, num: i64, chain: &[kxmodel::ElementId]) -> Option<(P, P)> {
        let doc = self.doc(num)?;
        let mut pts: Vec<(P, usize)> = Vec::new();
        for i in doc.slots_of(chain) {
            let l = line_of(doc, i)?;
            for p in [[l[0], l[1]], [l[2], l[3]]] {
                match pts.iter_mut().find(|(q, _)| same(*q, p)) {
                    Some((_, n)) => *n += 1,
                    None => pts.push((p, 1)),
                }
            }
        }
        let ends: Vec<P> = pts.into_iter().filter(|(_, n)| *n == 1).map(|(p, _)| p).collect();
        (ends.len() == 2).then(|| (ends[0], ends[1]))
    }

    /// Lays the wire run again between its two ends with `route`
    /// (eckig / direkt / 45° / automatisch).
    pub fn plan_reroute_chain(&self, num: i64, chain: &[kxmodel::ElementId], route: &dyn Fn(P, P) -> Vec<P>) -> Option<WireEdit> {
        let (a, b) = self.chain_ends(num, chain)?;
        let mut e = WireEdit { style_from: chain.first().copied(), remove: chain.to_vec(), ..Default::default() };
        for s in route(a, b).windows(2) {
            if !same(s[0], s[1]) {
                e.add.push([s[0][0], s[0][1], s[1][0], s[1][1]]);
            }
        }
        Some(e)
    }

    /// Wires attached to objects that move by `d`: they follow instead of
    /// tearing off. A line attached at one end is laid again from its far
    /// end with `route(far, new, was_axis_parallel)`; attached at both ends
    /// it moves along. A moved line whose end sits on something fixed (a
    /// device connection or the middle of another wire) gets a connecting
    /// piece, unless it just slides along that wire.
    pub fn plan_move_attached(&self, num: i64, ids: &[kxmodel::ElementId], d: P, route: &dyn Fn(P, P, bool) -> Vec<P>) -> WireEdit {
        let moved = self.doc(num).map(|doc| doc.slots_of(ids)).unwrap_or_default();
        self.plan_move_attached_slots(num, &moved, d, route)
    }

    pub fn plan_move_attached_slots(&self, num: i64, moved: &[usize], d: P, route: &dyn Fn(P, P, bool) -> Vec<P>) -> WireEdit {
        let Some(doc) = self.doc(num) else { return WireEdit::default() };
        Self::plan_move(doc, moved, d, route).ids(&doc.ids())
    }

    fn plan_move(doc: &Doc, moved: &[usize], d: P, route: &dyn Fn(P, P, bool) -> Vec<P>) -> SlotEdit {
        let mut e = SlotEdit::default();
        if d[0].abs() < EPS && d[1].abs() < EPS {
            return e;
        }
        let mset: HashSet<usize> = moved.iter().copied().collect();
        let shift = |p: P| [p[0] + d[0], p[1] + d[1]];
        let lines: Vec<(usize, [f64; 4])> = (0..doc.objects.len()).filter_map(|i| line_of(doc, i).map(|l| (i, l))).collect();
        let moved_lines: Vec<(usize, [f64; 4])> = lines.iter().filter(|(i, _)| mset.contains(i)).copied().collect();
        let fixed_lines: Vec<(usize, [f64; 4])> = lines.iter().filter(|(i, _)| !mset.contains(i)).copied().collect();
        let pin_of = |i: usize| -> Option<P> {
            let o = doc.objects.get(i)?;
            if o.raw_kind() != "sAns" {
                return None;
            }
            o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]])
        };
        let moved_pins: Vec<P> = mset.iter().filter_map(|i| pin_of(*i)).collect();
        let fixed_pins: Vec<P> = (0..doc.objects.len()).filter(|i| !mset.contains(i)).filter_map(pin_of).collect();
        let on_fixed_pin = |p: P| fixed_pins.iter().any(|q| same(*q, p));
        let moving = |p: P| !on_fixed_pin(p) && (moved_pins.iter().any(|q| same(*q, p)) || moved_lines.iter().any(|(_, l)| on_segment(p, [l[0], l[1]], [l[2], l[3]], EPS)));
        let interior = |p: P, l: &[f64; 4]| on_segment(p, [l[0], l[1]], [l[2], l[3]], EPS) && !same(p, [l[0], l[1]]) && !same(p, [l[2], l[3]]);
        let axis = |l: &[f64; 4]| (l[0] - l[2]).abs() < EPS || (l[1] - l[3]).abs() < EPS;
        // 1. fixed lines attached to something that moves
        for (i, l) in &fixed_lines {
            let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
            let (am, bm) = (moving(a), moving(b));
            if am && bm {
                let (na, nb) = (shift(a), shift(b));
                e.change.push((*i, [na[0], na[1], nb[0], nb[1]]));
            } else if am || bm {
                let (far, near) = if am { (b, a) } else { (a, b) };
                // a stub from a rail (the fixed end is a branch in the middle of a fixed wire, across it, and nothing else
                // hangs there): the branch slides along the rail, the stub stays straight. Otherwise the new path would run a
                // stretch on top of the rail.
                // only when nothing hangs on the stub itself (wire end, dot, pin: they would stay behind) and the rail itself
                // does not change (none of its ends moves)
                let stub_clear = !lines.iter().any(|(k, o)| *k != *i && (interior([o[0], o[1]], l) || interior([o[2], o[3]], l)))
                    && !doc.objects.iter().any(|o| (o.raw_kind() == "Point" || o.raw_kind() == "sAns") && o.raw_nums("pt").filter(|v| v.len() >= 2).is_some_and(|v| interior([v[0], v[1]], l)));
                let rails: Vec<(usize, [f64; 4])> = fixed_lines.iter().filter(|(_, r)| !moving([r[0], r[1]]) && !moving([r[2], r[3]])).copied().collect();
                if let Some(nf) = stub_clear.then(|| slide_on_rail(&rails, *i, far, near, d, &interior)).flatten() {
                    if fixed_lines.iter().filter(|(_, f)| same([f[0], f[1]], far) || same([f[2], f[3]], far)).count() == 1 && !on_fixed_pin(far) {
                        let nn = shift(near);
                        e.change.push((*i, if am { [nn[0], nn[1], nf[0], nf[1]] } else { [nf[0], nf[1], nn[0], nn[1]] }));
                        for (k, o) in doc.objects.iter().enumerate() {
                            if o.raw_kind() == "Point" && !mset.contains(&k) && o.raw_nums("pt").filter(|v| v.len() >= 2).is_some_and(|v| same([v[0], v[1]], far)) {
                                e.dots.push((k, nf));
                            }
                        }
                        continue;
                    }
                }
                // the piece at the fixed end keeps the wire and its id; the rest of the new path is added
                let pieces: Vec<[f64; 4]> = route(far, shift(near), axis(l)).windows(2).filter(|s| !same(s[0], s[1])).map(|s| [s[0][0], s[0][1], s[1][0], s[1][1]]).collect();
                let Some((first, rest)) = pieces.split_first() else {
                    e.remove.push(*i);
                    continue;
                };
                e.change.push((*i, *first));
                for s in rest {
                    e.add.push(*s);
                    e.add_from.push(*i);
                }
            }
        }
        // 2. moved lines whose end is held by something fixed
        for (j, l) in &moved_lines {
            for p in [[l[0], l[1]], [l[2], l[3]]] {
                let on_wire: Vec<&[f64; 4]> = fixed_lines.iter().filter(|(_, f)| interior(p, f)).map(|(_, f)| f).collect();
                if !on_fixed_pin(p) && on_wire.is_empty() {
                    continue;
                }
                let q = shift(p);
                if !on_fixed_pin(p) && on_wire.iter().any(|f| on_segment(q, [f[0], f[1]], [f[2], f[3]], EPS)) {
                    continue; // slides along the wire it branches from
                }
                for s in route(p, q, axis(l)).windows(2) {
                    if !same(s[0], s[1]) {
                        e.add.push([s[0][0], s[0][1], s[1][0], s[1][1]]);
                        e.add_from.push(*j);
                    }
                }
            }
        }
        // 3b. pin on pin without a wire between: a wire from the fixed pin to the new place (else moving would lose the
        // connection silently)
        // (a moved wire at this point connects already, step 2; fixed wires stay at the fixed pin)
        let moved_end_at = |p: P| moved_lines.iter().any(|(_, l)| same([l[0], l[1]], p) || same([l[2], l[3]], p));
        let style_of = |p: P| fixed_lines.iter().find(|(_, l)| same([l[0], l[1]], p) || same([l[2], l[3]], p)).or(moved_lines.first()).or(fixed_lines.first()).map(|x| x.0);
        let mut linked: Vec<P> = Vec::new();
        for p in &moved_pins {
            if on_fixed_pin(*p) && !moved_end_at(*p) && !linked.iter().any(|q| same(*q, *p)) {
                linked.push(*p);
                // style of the wire at the fixed pin (add_from stays in step with add: with no wire on the sheet at all it is
                // missing for all these pieces, then the default applies)
                for s in route(*p, shift(*p), true).windows(2) {
                    if !same(s[0], s[1]) {
                        e.add.push([s[0][0], s[0][1], s[1][0], s[1][1]]);
                        if let Some(k) = style_of(*p) {
                            e.add_from.push(k);
                        }
                    }
                }
            }
        }
        // 3. junction dots on moving points move along
        for (i, o) in doc.objects.iter().enumerate() {
            if mset.contains(&i) || o.raw_kind() != "Point" {
                continue;
            }
            if let Some(v) = o.raw_nums("pt").filter(|v| v.len() >= 2) {
                let p = [v[0], v[1]];
                if moving(p) {
                    e.dots.push((i, shift(p)));
                }
            }
        }
        e.style_from = moved_lines.first().or(fixed_lines.first()).map(|x| x.0);
        e
    }

    /// Moves objects by `d` and lets attached wires follow (see [`Session::plan_move_attached`]). The moved
    /// objects keep their ids, and so does a following wire (its piece at the fixed end); wires that merge into another one
    /// disappear.
    pub fn move_with_wires(&mut self, num: i64, ids: &[kxmodel::ElementId], d: P, route: &dyn Fn(P, P, bool) -> Vec<P>, auto_dots: bool) {
        let moved = self.doc(num).map(|doc| doc.slots_of(ids)).unwrap_or_default();
        self.move_with_wires_slots(num, &moved, d, route, auto_dots);
    }

    /// Like `move_with_wires`, with places of objects just added. Returns where every object index ends up
    /// (None = removed).
    pub fn move_with_wires_slots(&mut self, num: i64, moved: &[usize], d: P, route: &dyn Fn(P, P, bool) -> Vec<P>, auto_dots: bool) -> Vec<Option<usize>> {
        let plan = self.plan_move_attached_slots(num, moved, d, route);
        let follow = self.follow_wires;
        self.follow_wires = false;
        self.move_objects_slots(num, moved, d[0], d[1]);
        self.follow_wires = follow;
        self.apply_wire_edit_map(num, &plan, auto_dots).0
    }
}

/// New place of the fixed end `far` of a stub (wire `idx` from `far` to `near`), when `far` lies in the middle of a fixed,
/// axis-parallel rail across the stub and is still on it after sliding by the part of `d` along the rail.
fn slide_on_rail(fixed: &[(usize, [f64; 4])], idx: usize, far: P, near: P, d: P, interior: &dyn Fn(P, &[f64; 4]) -> bool) -> Option<P> {
    let stub_vertical = (far[0] - near[0]).abs() < EPS;
    let stub_horizontal = (far[1] - near[1]).abs() < EPS;
    if stub_vertical == stub_horizontal {
        return None;
    }
    fixed.iter().filter(|(j, _)| *j != idx).find_map(|(_, r)| {
        if !interior(far, r) {
            return None;
        }
        let rail_horizontal = (r[1] - r[3]).abs() < EPS;
        let rail_vertical = (r[0] - r[2]).abs() < EPS;
        let nf = if rail_horizontal && stub_vertical {
            [far[0] + d[0], far[1]]
        } else if rail_vertical && stub_horizontal {
            [far[0], far[1] + d[1]]
        } else {
            return None;
        };
        // the stub stays on its side of the rail and keeps a length (else it would shrink to nothing or tip over the rail),
        // and the new end stays on the rail
        let axis = if rail_horizontal { 1 } else { 0 };
        let (before, after) = (near[axis] - far[axis], near[axis] + d[axis] - far[axis]);
        (interior(nf, r) && before * after > 0.0 && after.abs() > EPS).then_some(nf)
    })
}

/// A plain bend: exactly two line ends, no connection, no dot, nothing passing through.
fn plain_bend(doc: &Doc, p: P) -> bool {
    if ends_at(doc, p, None).len() != 2 || on_pin(doc, p) || !dots_at(doc, p).is_empty() {
        return false;
    }
    !(0..doc.objects.len()).any(|i| line_of(doc, i).map(|l| on_segment(p, [l[0], l[1]], [l[2], l[3]], EPS) && !same(p, [l[0], l[1]]) && !same(p, [l[2], l[3]])).unwrap_or(false))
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
