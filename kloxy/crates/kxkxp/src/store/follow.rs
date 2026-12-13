//! Wires that follow a move: the plan comes from `kxmodel::follow`, applied here to the items of the sheet.

use super::{add, corners, wire_stroke};
use crate::file::{self, Item, Part, SheetFile};
use crate::nets;
use kxmodel::edit::EditError;
use kxmodel::follow::{Fabric, WireEdit};
use kxmodel::graph::{junction_points, unkey, PageGraph};
use kxmodel::{ElementId, P};
use std::collections::{HashMap, HashSet};

const EPS: f64 = 0.01;

fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS
}

fn ends(i: &Item) -> Option<(P, P)> {
    match i {
        Item::Wire { a, b, .. } | Item::Line { a, b, .. } => Some((*a, *b)),
        _ => None,
    }
}

/// The lines, connections and dots of the sheet in drawing order.
pub(super) fn fabric(f: &SheetFile) -> Fabric {
    let items: HashMap<u32, &Item> = f.items.iter().map(|i| (i.id(), i)).collect();
    let pins: HashMap<u32, P> = f
        .items
        .iter()
        .filter_map(|i| if let Item::Device(d) = i { Some(d) } else { None })
        .flat_map(|d| d.parts.iter())
        .filter_map(|p| if let Part::Pin { id, at, .. } = p { Some((*id, *at)) } else { None })
        .collect();
    let mut out = Fabric::default();
    for id in &f.head.order {
        let e = ElementId::from_u32(*id);
        if let Some(at) = pins.get(id) {
            out.pins.push((e, *at));
        } else if let Some(i) = items.get(id) {
            match i {
                Item::Junction { at, .. } => out.dots.push((e, *at)),
                other => {
                    if let Some((a, b)) = ends(other) {
                        out.lines.push((e, [a[0], a[1], b[0], b[1]]));
                    }
                }
            }
        }
    }
    out
}

/// The line `id` in the file.
fn line_at(f: &SheetFile, id: u32) -> Option<usize> {
    f.items.iter().position(|i| i.id() == id && ends(i).is_some())
}

fn set_ends(i: &mut Item, from: P, to: P) {
    match i {
        Item::Wire { a, b, .. } => (*a, *b) = (from, to),
        Item::Line { a, b, outline, .. } => {
            (*a, *b) = (from, to);
            *outline = Some(corners(from, to));
        }
        _ => {}
    }
}

fn remove(f: &mut SheetFile, id: u32) {
    f.items.retain(|i| i.id() != id);
    f.head.order.retain(|o| *o != id);
}

/// Applies the plan: lines changed, dots moved, lines removed and added in the style of their model, dots where a new
/// line ends on another one (with `junctions`), then the lines that became zero-length or a plain straight bend tidied.
pub(super) fn apply(f: &mut SheetFile, plan: &WireEdit, junctions: bool) {
    let style_of = |f: &SheetFile, id: Option<&ElementId>| id.and_then(|id| f.items.iter().find(|i| i.id() == id.as_u32())).filter(|i| ends(i).is_some()).cloned();
    let fallback = style_of(f, plan.style_from.as_ref());
    let models: Vec<Option<Item>> = (0..plan.add.len()).map(|k| style_of(f, plan.add_from.get(k)).or_else(|| fallback.clone())).collect();
    // every place where a vertex was created, moved or removed
    let mut touched: Vec<P> = Vec::new();
    for (_, l) in &plan.change {
        touched.extend([[l[0], l[1]], [l[2], l[3]]]);
    }
    for l in &plan.add {
        touched.extend([[l[0], l[1]], [l[2], l[3]]]);
    }
    for id in &plan.remove {
        if let Some((a, b)) = line_at(f, id.as_u32()).and_then(|k| ends(&f.items[k])) {
            touched.extend([a, b]);
        }
    }
    for (id, l) in &plan.change {
        if let Some(k) = line_at(f, id.as_u32()) {
            set_ends(&mut f.items[k], [l[0], l[1]], [l[2], l[3]]);
        }
    }
    for (id, p) in &plan.dots {
        if let Some(Item::Junction { at, .. }) = f.items.iter_mut().find(|i| i.id() == id.as_u32()) {
            *at = *p;
        }
    }
    for id in &plan.remove {
        if line_at(f, id.as_u32()).is_some() {
            remove(f, id.as_u32());
        }
    }
    let mut new = Vec::new();
    for (l, model) in plan.add.iter().zip(&models) {
        let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
        let id = match model {
            Some(Item::Line { stroke, .. }) => {
                let stroke: file::Stroke = stroke.clone();
                add(f, |id| Item::Line { id, a, b, stroke, outline: Some(corners(a, b)), user_lock: false })
            }
            Some(Item::Wire { stroke, .. }) => {
                let stroke = stroke.clone();
                add(f, |id| Item::Wire { id, a, b, stroke, potential: None, conductor: None, user_lock: false })
            }
            _ => {
                let stroke = wire_stroke(None);
                add(f, |id| Item::Wire { id, a, b, stroke, potential: None, conductor: None, user_lock: false })
            }
        };
        new.push(ElementId::from_u32(id));
    }
    if junctions && !new.is_empty() {
        let g = PageGraph::build(nets::input(f));
        for p in junction_points(&g, &[], &HashSet::new(), &new) {
            let at = unkey(p);
            add(f, |id| Item::Junction { id, at, user_lock: false });
        }
    }
    tidy(f, &touched);
}

/// Splits the line `id` at `at` (on it, not at an end): the first piece keeps the line, the second is a new one like it.
pub(super) fn split(f: &mut SheetFile, id: ElementId, at: P) -> Result<(), EditError> {
    let k = line_at(f, id.as_u32()).ok_or(EditError::WrongElement(id, "keine Leitung"))?;
    let (a, b) = ends(&f.items[k]).ok_or(EditError::WrongElement(id, "keine Leitung"))?;
    if !kxmodel::rewire::on_segment(at, a, b, 0.5) || same(at, a) || same(at, b) {
        return Err(EditError::Refused("Die Leitung lässt sich nur zwischen ihren Enden teilen.".into()));
    }
    set_ends(&mut f.items[k], a, at);
    let like = f.items[k].clone();
    add(f, |id| match like {
        Item::Line { stroke, .. } => Item::Line { id, a: at, b, stroke, outline: Some(corners(at, b)), user_lock: false },
        Item::Wire { stroke, .. } => Item::Wire { id, a: at, b, stroke, potential: None, conductor: None, user_lock: false },
        _ => unreachable!("a line has ends"),
    });
    Ok(())
}

/// Removes zero-length lines and merges two collinear lines that meet at a plain vertex (no connection, no dot, no third
/// line) at `points`.
fn tidy(f: &mut SheetFile, points: &[P]) {
    let zero: Vec<u32> = f.items.iter().filter(|i| ends(i).is_some_and(|(a, b)| same(a, b))).map(Item::id).collect();
    for id in zero {
        remove(f, id);
    }
    for p in points {
        let at: HashMap<u32, usize> = f.head.order.iter().enumerate().map(|(k, id)| (*id, k)).collect();
        let mut at_p: Vec<(usize, u32, usize)> = Vec::new();
        for i in &f.items {
            if let Some((a, b)) = ends(i) {
                let k = at.get(&i.id()).copied().unwrap_or(usize::MAX);
                if same(a, *p) {
                    at_p.push((k, i.id(), 0));
                }
                if same(b, *p) {
                    at_p.push((k, i.id(), 1));
                }
            }
        }
        at_p.sort();
        if at_p.len() != 2 || at_p[0].1 == at_p[1].1 {
            continue;
        }
        let on_pin = f.items.iter().any(|i| matches!(i, Item::Device(d) if d.parts.iter().any(|q| matches!(q, Part::Pin { at, .. } if same(*at, *p)))));
        let on_dot = f.items.iter().any(|i| matches!(i, Item::Junction { at, .. } if same(*at, *p)));
        if on_pin || on_dot {
            continue;
        }
        let far = |(_, id, end): (usize, u32, usize)| f.items.iter().find(|i| i.id() == id).and_then(ends).map(|(a, b)| if end == 0 { b } else { a });
        let (Some(fa), Some(fb)) = (far(at_p[0]), far(at_p[1])) else { continue };
        let (ux, uy) = (fa[0] - p[0], fa[1] - p[1]);
        let (vx, vy) = (fb[0] - p[0], fb[1] - p[1]);
        let cross = ux * vy - uy * vx;
        let dot = ux * vx + uy * vy;
        let scale = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-9);
        if (cross / scale).abs() > 1e-6 || dot >= 0.0 {
            continue;
        }
        let (keep, gone) = (at_p[0].1, at_p[1].1);
        if let Some(i) = f.items.iter_mut().find(|i| i.id() == keep) {
            set_ends(i, fa, fb);
        }
        remove(f, gone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::{Header, Known, Origin, SheetHead, SheetKind};
    use kxmodel::edit::Stroke;

    fn sheet(items: Vec<Item>) -> SheetFile {
        let order = items.iter().map(Item::id).collect();
        let next_id = items.iter().map(Item::id).max().unwrap_or(0) + 1;
        let header = Header { number: "1".into(), format: "A3".into(), paper: [0.0; 4], frame: [0.0; 4], paths: [0.0; 4], zero: [0.0, 0.0], grid_pt: 10.0 };
        let head = SheetHead {
            id: 1,
            number: 1,
            next_id,
            header,
            kind: Known { value: SheetKind::Electrical, origin: Origin::Rule },
            terminal_line_pt: None,
            bands: None,
            wire_origin: Origin::Rule,
            plant: String::new(),
            place: String::new(),
            title: String::new(),
            index: String::new(),
            created: String::new(),
            form: None,
            order,
        };
        SheetFile { head, items }
    }

    fn wire(id: u32, a: P, b: P) -> Item {
        Item::Wire { id, a, b, stroke: crate::map::stroke_rec(&Stroke::default()), potential: None, conductor: None, user_lock: false }
    }

    fn ends_of(f: &SheetFile) -> Vec<(u32, P, P)> {
        f.items.iter().filter_map(|i| ends(i).map(|(a, b)| (i.id(), a, b))).collect()
    }

    #[test]
    fn two_collinear_wires_at_a_plain_bend_become_one_and_zero_length_ones_go() {
        let mut f = sheet(vec![wire(1, [0.0, 0.0], [10.0, 0.0]), wire(2, [10.0, 0.0], [30.0, 0.0]), wire(3, [50.0, 0.0], [50.0, 0.0])]);
        tidy(&mut f, &[[10.0, 0.0]]);
        assert_eq!(ends_of(&f), vec![(1, [0.0, 0.0], [30.0, 0.0])]);
        assert_eq!(f.head.order, vec![1]);
    }

    #[test]
    fn a_bend_with_a_dot_or_a_corner_is_kept() {
        let mut f = sheet(vec![
            wire(1, [0.0, 0.0], [10.0, 0.0]),
            wire(2, [10.0, 0.0], [10.0, 20.0]),
            wire(3, [20.0, 0.0], [30.0, 0.0]),
            wire(4, [30.0, 0.0], [40.0, 0.0]),
            Item::Junction { id: 5, at: [30.0, 0.0], user_lock: false },
        ]);
        tidy(&mut f, &[[10.0, 0.0], [30.0, 0.0]]);
        assert_eq!(ends_of(&f).len(), 4);
    }

    #[test]
    fn a_plan_changes_moves_removes_and_adds_in_the_style_of_its_model() {
        let mut f = sheet(vec![wire(1, [0.0, 0.0], [10.0, 0.0]), Item::Junction { id: 2, at: [10.0, 0.0], user_lock: false }, wire(3, [20.0, 0.0], [30.0, 0.0])]);
        let e = ElementId::from_u32;
        let plan = WireEdit {
            change: vec![(e(1), [0.0, 0.0, 10.0, 5.0])],
            remove: vec![e(3)],
            add: vec![[10.0, 5.0, 40.0, 5.0]],
            dots: vec![(e(2), [10.0, 5.0])],
            style_from: Some(e(1)),
            add_from: vec![e(1)],
        };
        apply(&mut f, &plan, false);
        assert_eq!(ends_of(&f), vec![(1, [0.0, 0.0], [10.0, 5.0]), (4, [10.0, 5.0], [40.0, 5.0])]);
        assert!(matches!(f.items[1], Item::Junction { at: [10.0, 5.0], .. }));
    }
}
