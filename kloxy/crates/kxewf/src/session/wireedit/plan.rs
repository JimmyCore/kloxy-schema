//! The plan of a wire edit (by id and by place); end drags and segment moves are planned on the model.

use super::geometry::*;
use crate::doc::Doc;
use crate::session::Session;
use kxmodel::ElementId;
use std::collections::HashMap;

pub use kxmodel::follow::WireEdit;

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

/// The plan in places of `doc` (what is no longer there falls away; a style taken from such a line falls back to
/// `style_from`).
pub(super) fn slots(e: &WireEdit, doc: &Doc) -> SlotEdit {
    let at: HashMap<u32, usize> = doc.ids().into_iter().enumerate().map(|(i, id)| (id, i)).collect();
    let slot = |id: &ElementId| at.get(&id.as_u32()).copied();
    SlotEdit {
        change: e.change.iter().filter_map(|(i, l)| Some((slot(i)?, *l))).collect(),
        remove: e.remove.iter().filter_map(slot).collect(),
        add: e.add.clone(),
        dots: e.dots.iter().filter_map(|(i, p)| Some((slot(i)?, *p))).collect(),
        style_from: e.style_from.as_ref().and_then(slot),
        add_from: e.add_from.iter().map(|i| slot(i).unwrap_or(usize::MAX)).collect(),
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
    /// Lines, connections and dots of page `num`, as the wire grips plan on them.
    pub fn fabric(&self, num: i64) -> Option<kxmodel::follow::Fabric> {
        Some(kxmodel::follow::Fabric::of(&*self.model(num)?))
    }

    /// Can this end be dragged? Ends on a device connection are fixed.
    pub fn wire_end_free(&self, num: i64, id: kxmodel::ElementId, end: usize) -> bool {
        self.fabric(num).is_some_and(|f| f.end_free(id, end))
    }

    /// Is the end at a corner (shared with exactly one other line, no dot)?
    pub fn wire_corner_partner(&self, num: i64, id: kxmodel::ElementId, end: usize) -> Option<kxmodel::ElementId> {
        self.fabric(num)?.corner_partner(id, end)
    }

    /// Dragging an end (or corner) of line `id` to `to`: every line that ends there is re-routed from its far end with
    /// `route`.
    pub fn plan_wire_end(&self, num: i64, id: kxmodel::ElementId, end: usize, to: P, route: &dyn Fn(P, P) -> Vec<P>) -> Option<WireEdit> {
        self.fabric(num)?.plan_end(id, end, to, route)
    }

    /// Moving the whole segment `id` by `t` (see [`kxmodel::follow::Fabric::plan_mid`]).
    pub fn plan_wire_mid(&self, num: i64, id: kxmodel::ElementId, t: P) -> Option<WireEdit> {
        self.fabric(num)?.plan_mid(id, t)
    }
}
