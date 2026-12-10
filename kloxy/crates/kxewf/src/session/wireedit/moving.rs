//! Moving objects with the wires attached to them.

use super::geometry::*;
use super::plan::{SlotEdit, WireEdit};
use crate::doc::Doc;
use crate::session::Session;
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
