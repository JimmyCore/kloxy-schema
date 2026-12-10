//! Moving objects with the wires attached to them.

use super::geometry::*;
use super::plan::WireEdit;
use crate::session::Session;
use kxmodel::follow::{plan_move, Fabric};
use kxmodel::ElementId;
use std::collections::HashSet;

impl Session {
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
        let ids = doc.ids();
        let id = |i: usize| ElementId::from_u32(ids[i]);
        let spot = |i: usize, key: &str, kind: &str| {
            let o = &doc.objects[i];
            (o.raw_kind() == kind).then(|| o.raw_nums(key).filter(|v| v.len() >= 2).map(|v| (id(i), [v[0], v[1]]))).flatten()
        };
        let fabric = Fabric {
            lines: (0..doc.objects.len()).filter_map(|i| line_of(doc, i).map(|l| (id(i), l))).collect(),
            pins: (0..doc.objects.len()).filter_map(|i| spot(i, "pt", "sAns")).collect(),
            dots: (0..doc.objects.len()).filter_map(|i| spot(i, "pt", "Point")).collect(),
        };
        let moved: HashSet<ElementId> = moved.iter().filter(|i| **i < ids.len()).map(|i| id(*i)).collect();
        plan_move(&fabric, &moved, d, route)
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
