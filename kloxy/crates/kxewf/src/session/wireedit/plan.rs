//! The plan of a wire edit (by id and by place) and the planning of end drags and segment moves.

use super::geometry::*;
use crate::doc::Doc;
use crate::session::Session;
use kxmodel::ElementId;
use std::collections::{BTreeMap, HashMap};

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
pub(super) struct SlotEdit {
    pub(super) change: Vec<(usize, [f64; 4])>,
    pub(super) remove: Vec<usize>,
    pub(super) add: Vec<[f64; 4]>,
    pub(super) dots: Vec<(usize, P)>,
    pub(super) style_from: Option<usize>,
    pub(super) add_from: Vec<usize>,
}

impl SlotEdit {
    /// The plan in ids (`ids`: the ids of the page in list order).
    pub(super) fn ids(self, ids: &[u32]) -> WireEdit {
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
    pub(super) fn slots(&self, doc: &Doc) -> SlotEdit {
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
    pub(super) fn touched(&self, doc: &Doc) -> Vec<P> {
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
}
