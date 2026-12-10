//! Moving objects with the wires attached to them: what changes on the wires, whatever the format of the sheet.

use crate::{ElementId, P};
use std::collections::HashSet;

const EPS: f64 = 0.01;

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

/// What a page holds that a move cares about, in drawing order.
#[derive(Default, Clone, Debug)]
pub struct Fabric {
    /// wires and drawn lines: id and both ends
    pub lines: Vec<(ElementId, [f64; 4])>,
    /// device connections: id and place
    pub pins: Vec<(ElementId, P)>,
    /// junction dots: id and place
    pub dots: Vec<(ElementId, P)>,
}

impl Fabric {
    /// What sheet `m` holds that a move cares about, in drawing order.
    pub fn of(m: &crate::Sheet) -> Fabric {
        let mut dots: Vec<(ElementId, P)> = m.junctions.iter().map(|j| (j.id, j.at)).collect();
        dots.sort_by_key(|(id, _)| m.pos_of(*id));
        Fabric {
            lines: m.order.iter().filter_map(|&id| m.line_ends(id).map(|(a, b)| (id, [a[0], a[1], b[0], b[1]]))).collect(),
            pins: m.order.iter().filter_map(|&id| m.pin_at(id).map(|p| (id, p.at))).collect(),
            dots,
        }
    }
}

/// Lines with their ids.
type Lines = Vec<(ElementId, [f64; 4])>;

fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS
}

fn on_segment(p: P, a: P, b: P) -> bool {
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
    ((p[0] - cx).powi(2) + (p[1] - cy).powi(2)).sqrt() <= EPS
}

/// Strictly inside the line, not at one of its ends.
fn interior(p: P, l: &[f64; 4]) -> bool {
    on_segment(p, [l[0], l[1]], [l[2], l[3]]) && !same(p, [l[0], l[1]]) && !same(p, [l[2], l[3]])
}

fn axis(l: &[f64; 4]) -> bool {
    (l[0] - l[2]).abs() < EPS || (l[1] - l[3]).abs() < EPS
}

/// Wires attached to objects that move by `d` (`moved`: the objects of `fabric` that move): they follow instead of
/// tearing off. A line attached at one end is laid again from its far end with `route(far, new, was_axis_parallel)`;
/// attached at both ends it moves along. A moved line whose end sits on something fixed (a device connection or the
/// middle of another wire) gets a connecting piece, unless it just slides along that wire.
pub fn plan_move(fabric: &Fabric, moved: &HashSet<ElementId>, d: P, route: &dyn Fn(P, P, bool) -> Vec<P>) -> WireEdit {
    let mut e = WireEdit::default();
    if d[0].abs() < EPS && d[1].abs() < EPS {
        return e;
    }
    let shift = |p: P| [p[0] + d[0], p[1] + d[1]];
    let (moved_lines, fixed_lines): (Lines, Lines) = fabric.lines.iter().copied().partition(|(i, _)| moved.contains(i));
    let moved_pins: Vec<P> = fabric.pins.iter().filter(|(i, _)| moved.contains(i)).map(|(_, p)| *p).collect();
    let fixed_pins: Vec<P> = fabric.pins.iter().filter(|(i, _)| !moved.contains(i)).map(|(_, p)| *p).collect();
    let on_fixed_pin = |p: P| fixed_pins.iter().any(|q| same(*q, p));
    let moving = |p: P| !on_fixed_pin(p) && (moved_pins.iter().any(|q| same(*q, p)) || moved_lines.iter().any(|(_, l)| on_segment(p, [l[0], l[1]], [l[2], l[3]])));
    // 1. fixed lines attached to something that moves
    for (i, l) in &fixed_lines {
        let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
        let (am, bm) = (moving(a), moving(b));
        if am && bm {
            let (na, nb) = (shift(a), shift(b));
            e.change.push((*i, [na[0], na[1], nb[0], nb[1]]));
        } else if am || bm {
            let (far, near) = if am { (b, a) } else { (a, b) };
            // a stub from a rail (the fixed end is a branch in the middle of a fixed wire, across it, and nothing else hangs
            // there): the branch slides along the rail, the stub stays straight. Otherwise the new path would run a stretch
            // on top of the rail.
            // only when nothing hangs on the stub itself (wire end, dot, pin: they would stay behind) and the rail itself
            // does not change (none of its ends moves)
            let stub_clear =
                !fabric.lines.iter().any(|(k, o)| k != i && (interior([o[0], o[1]], l) || interior([o[2], o[3]], l))) && !fabric.pins.iter().chain(&fabric.dots).any(|(_, p)| interior(*p, l));
            let rails: Lines = fixed_lines.iter().filter(|(_, r)| !moving([r[0], r[1]]) && !moving([r[2], r[3]])).copied().collect();
            if let Some(nf) = stub_clear.then(|| slide_on_rail(&rails, *i, far, near, d)).flatten() {
                if fixed_lines.iter().filter(|(_, f)| same([f[0], f[1]], far) || same([f[2], f[3]], far)).count() == 1 && !on_fixed_pin(far) {
                    let nn = shift(near);
                    e.change.push((*i, if am { [nn[0], nn[1], nf[0], nf[1]] } else { [nf[0], nf[1], nn[0], nn[1]] }));
                    for (k, p) in &fabric.dots {
                        if !moved.contains(k) && same(*p, far) {
                            e.dots.push((*k, nf));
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
            if !on_fixed_pin(p) && on_wire.iter().any(|f| on_segment(q, [f[0], f[1]], [f[2], f[3]])) {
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
    // connection silently); a moved wire at this point connects already, step 2, and fixed wires stay at the fixed pin
    let moved_end_at = |p: P| moved_lines.iter().any(|(_, l)| same([l[0], l[1]], p) || same([l[2], l[3]], p));
    let style_of = |p: P| fixed_lines.iter().find(|(_, l)| same([l[0], l[1]], p) || same([l[2], l[3]], p)).or(moved_lines.first()).or(fixed_lines.first()).map(|x| x.0);
    let mut linked: Vec<P> = Vec::new();
    for p in &moved_pins {
        if on_fixed_pin(*p) && !moved_end_at(*p) && !linked.iter().any(|q| same(*q, *p)) {
            linked.push(*p);
            // style of the wire at the fixed pin (`add_from` stays in step with `add`: with no wire on the sheet at all it is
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
    for (i, p) in &fabric.dots {
        if !moved.contains(i) && moving(*p) {
            e.dots.push((*i, shift(*p)));
        }
    }
    e.style_from = moved_lines.first().or(fixed_lines.first()).map(|x| x.0);
    e
}

/// New place of the fixed end `far` of a stub (wire `idx` from `far` to `near`), when `far` lies in the middle of a fixed,
/// axis-parallel rail across the stub and is still on it after sliding by the part of `d` along the rail.
fn slide_on_rail(fixed: &[(ElementId, [f64; 4])], idx: ElementId, far: P, near: P, d: P) -> Option<P> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u32) -> ElementId {
        ElementId::from_u32(n)
    }

    fn straight(a: P, c: P, _: bool) -> Vec<P> {
        vec![a, c]
    }

    #[test]
    fn a_wire_on_a_moving_pin_is_laid_again_from_its_fixed_end() {
        let fabric = Fabric { lines: vec![(id(1), [0.0, 0.0, 10.0, 0.0])], pins: vec![(id(2), [10.0, 0.0])], dots: vec![] };
        let plan = plan_move(&fabric, &HashSet::from([id(2)]), [0.0, 5.0], &straight);
        assert_eq!(plan.change, vec![(id(1), [0.0, 0.0, 10.0, 5.0])]);
        assert!(plan.add.is_empty() && plan.remove.is_empty());
    }

    #[test]
    fn a_wire_between_two_moving_ends_moves_along() {
        let fabric = Fabric { lines: vec![(id(1), [0.0, 0.0, 10.0, 0.0])], pins: vec![(id(2), [0.0, 0.0]), (id(3), [10.0, 0.0])], dots: vec![] };
        let plan = plan_move(&fabric, &HashSet::from([id(2), id(3)]), [0.0, 5.0], &straight);
        assert_eq!(plan.change, vec![(id(1), [0.0, 5.0, 10.0, 5.0])]);
    }

    #[test]
    fn a_moved_wire_on_a_fixed_pin_gets_a_connecting_piece() {
        let fabric = Fabric { lines: vec![(id(1), [0.0, 0.0, 10.0, 0.0])], pins: vec![(id(2), [0.0, 0.0])], dots: vec![] };
        let plan = plan_move(&fabric, &HashSet::from([id(1)]), [0.0, 5.0], &straight);
        assert_eq!(plan.add, vec![[0.0, 0.0, 0.0, 5.0]]);
        assert_eq!(plan.add_from, vec![id(1)]);
    }

    #[test]
    fn nothing_moves_without_a_distance() {
        let fabric = Fabric { lines: vec![(id(1), [0.0, 0.0, 10.0, 0.0])], pins: vec![(id(2), [10.0, 0.0])], dots: vec![] };
        assert_eq!(plan_move(&fabric, &HashSet::from([id(2)]), [0.0, 0.0], &straight), WireEdit::default());
    }
}
