//! Deriving the operations from two states of a sheet.

use super::{Act, Elem, Op};
use crate::{ElementId, Placement, Sheet, What, P};
use std::collections::HashMap;

/// The operations from `before` to `after` of the same sheet. Order: devices, wires, junctions, texts, graphics,
/// form, drawing order; within a kind by id. Form parts appear only as changed, never as added or deleted (a new
/// page brings its form).
pub fn diff(before: &Sheet, after: &Sheet) -> Vec<Op> {
    let mut out = Vec::new();
    diff_devices(before, after, &mut out);
    diff_by_id(
        &before.wires,
        &after.wires,
        |w| w.id,
        |w| Elem::Wire { a: w.a, b: w.b },
        |a, b| {
            let (da, db) = (sub(b.a, a.a), sub(b.b, a.b));
            if a == b {
                None
            } else if crate::same(da, db) && a.width == b.width {
                Some(Act::Move { by: da })
            } else {
                Some(Act::Change)
            }
        },
        &mut out,
    );
    diff_by_id(&before.junctions, &after.junctions, |j| j.id, |j| Elem::Junction { at: j.at }, |a, b| (a != b).then(|| Act::Move { by: sub(b.at, a.at) }), &mut out);
    let texts = |s: &Sheet| -> Vec<(ElementId, String, P, String)> {
        let free = s.texts.iter().map(|t| (t.id, t.text.clone(), t.at, format!("{} {} {}", t.size, t.bold, t.font)));
        let loose = s.loose_texts.iter().map(|t| (t.id, t.text.clone(), t.at.unwrap_or_default(), format!("{} {} {}", t.size, t.bold, t.font)));
        free.chain(loose).collect()
    };
    let (tb, ta) = (texts(before), texts(after));
    let start = out.len();
    diff_by_id(
        &tb,
        &ta,
        |t| t.0,
        |t| Elem::Text { text: t.1.clone() },
        |a, b| {
            if a.1 != b.1 {
                Some(Act::SetText { from: a.1.clone(), to: b.1.clone() })
            } else if !crate::same(a.2, b.2) {
                Some(Act::Move { by: sub(b.2, a.2) })
            } else {
                (a.3 != b.3).then_some(Act::Change)
            }
        },
        &mut out,
    );
    // a text that was also moved: the move as an operation of its own
    let moved: Vec<Op> = out[start..]
        .iter()
        .filter(|o| matches!(o.act, Act::SetText { .. }))
        .filter_map(|o| {
            let (a, b) = (tb.iter().find(|t| t.0 == o.id)?, ta.iter().find(|t| t.0 == o.id)?);
            (!crate::same(a.2, b.2)).then(|| Op { id: o.id, elem: o.elem.clone(), act: Act::Move { by: sub(b.2, a.2) } })
        })
        .collect();
    out.extend(moved);
    diff_by_id(
        &before.shapes,
        &after.shapes,
        |s| s.id,
        |_| Elem::Shape,
        |a, b| {
            if a == b {
                return None;
            }
            match (a.bbox, b.bbox) {
                (Some(x), Some(y)) if crate::same(sub([y[0], y[1]], [x[0], x[1]]), sub([y[2], y[3]], [x[2], x[3]])) && a.kind == b.kind && a.filled == b.filled => {
                    Some(Act::Move { by: sub([y[0], y[1]], [x[0], x[1]]) })
                }
                _ => Some(Act::Change),
            }
        },
        &mut out,
    );
    diff_by_id(
        &before.graphics,
        &after.graphics,
        |g| g.id,
        |_| Elem::Shape,
        |a, b| {
            if a == b {
                None
            } else if a.symbol_name == b.symbol_name && a.frame.zip(b.frame).is_none_or(|(x, y)| crate::same(sub([y[0], y[1]], [x[0], x[1]]), sub(b.at, a.at))) {
                Some(Act::Move { by: sub(b.at, a.at) })
            } else {
                Some(Act::Change)
            }
        },
        &mut out,
    );
    // form: only changed parts (text of a field)
    let form_b: HashMap<ElementId, &crate::FormItem> = before.form_items.iter().map(|f| (f.id, f)).collect();
    for f in &after.form_items {
        if let Some(b) = form_b.get(&f.id) {
            if b.text != f.text {
                out.push(Op { id: f.id, elem: Elem::Form, act: Act::SetText { from: b.text.clone().unwrap_or_default(), to: f.text.clone().unwrap_or_default() } });
            }
        }
    }
    // drawing order of the elements that stayed: the first one that changed its rank
    let kept_b: Vec<ElementId> = before.order.iter().copied().filter(|i| after.has(*i)).collect();
    let kept_a: Vec<ElementId> = after.order.iter().copied().filter(|i| before.has(*i)).collect();
    if let Some((x, _)) = kept_b.iter().zip(&kept_a).find(|(x, y)| x != y) {
        let id = *kept_a.iter().find(|y| kept_b.iter().position(|v| v == *y) != kept_a.iter().position(|v| v == *y)).unwrap_or(x);
        out.push(Op { id, elem: elem_of(after, id), act: Act::Reorder });
    }
    out
}

/// An element as `Op` names it (a part of a device names the device).
pub fn elem_of(s: &Sheet, id: ElementId) -> Elem {
    match s.what(id) {
        What::Device { dev, .. } => s.devices.get(*dev).map(device_elem).unwrap_or(Elem::Other),
        What::Wire(i) => s.wires.get(*i).map(|w| Elem::Wire { a: w.a, b: w.b }).unwrap_or(Elem::Other),
        What::Junction(i) => s.junctions.get(*i).map(|j| Elem::Junction { at: j.at }).unwrap_or(Elem::Other),
        What::Text(i) => s.texts.get(*i).map(|t| Elem::Text { text: t.text.clone() }).unwrap_or(Elem::Other),
        What::Loose(i) => s.loose_texts.get(*i).map(|t| Elem::Text { text: t.text.clone() }).unwrap_or(Elem::Other),
        What::Line(_) | What::Shape(_) | What::Graphic(_) => Elem::Shape,
        What::Form => Elem::Form,
        What::Table | What::Other => Elem::Other,
    }
}

fn device_elem(d: &Placement) -> Elem {
    Elem::Device { tag: d.tag(), class: d.class }
}

fn diff_devices(before: &Sheet, after: &Sheet, out: &mut Vec<Op>) {
    let b: HashMap<ElementId, &Placement> = before.devices.iter().map(|d| (d.id, d)).collect();
    let a: HashMap<ElementId, &Placement> = after.devices.iter().map(|d| (d.id, d)).collect();
    let mut ops: Vec<Op> = Vec::new();
    for d in &after.devices {
        let Some(old) = b.get(&d.id) else {
            ops.push(Op { id: d.id, elem: device_elem(d), act: Act::Add });
            continue;
        };
        if *old == d {
            continue;
        }
        let (tag0, tag1) = (old.tag(), d.tag());
        let by = sub(d.at, old.at);
        if tag0 != tag1 {
            ops.push(Op { id: d.id, elem: device_elem(d), act: Act::SetText { from: tag0, to: tag1 } });
        }
        if !crate::same(by, [0.0, 0.0]) {
            ops.push(Op { id: d.id, elem: device_elem(d), act: Act::Move { by } });
        } else if old.tag() == d.tag() || other_change(old, d) {
            ops.push(Op { id: d.id, elem: device_elem(d), act: Act::Change });
        }
    }
    for d in before.devices.iter().filter(|d| !a.contains_key(&d.id)) {
        ops.push(Op { id: d.id, elem: device_elem(d), act: Act::Remove });
    }
    ops.sort_by_key(|o| o.id);
    out.extend(ops);
}

/// Did the device change in more than its tag (type, pins, symbol, font)?
fn other_change(a: &Placement, b: &Placement) -> bool {
    let strip = |d: &Placement| {
        let mut d = d.clone();
        d.texts.retain(|t| t.field != crate::Field::Tag);
        d.bbox = None;
        d
    };
    strip(a) != strip(b)
}

fn diff_by_id<T>(before: &[T], after: &[T], id: impl Fn(&T) -> ElementId, elem: impl Fn(&T) -> Elem, changed: impl Fn(&T, &T) -> Option<Act>, out: &mut Vec<Op>) {
    let b: HashMap<ElementId, &T> = before.iter().map(|x| (id(x), x)).collect();
    let a: HashMap<ElementId, &T> = after.iter().map(|x| (id(x), x)).collect();
    let mut ops: Vec<Op> = Vec::new();
    for x in after {
        match b.get(&id(x)) {
            None => ops.push(Op { id: id(x), elem: elem(x), act: Act::Add }),
            Some(old) => {
                if let Some(act) = changed(old, x) {
                    ops.push(Op { id: id(x), elem: elem(x), act });
                }
            }
        }
    }
    for x in before.iter().filter(|x| !a.contains_key(&id(x))) {
        ops.push(Op { id: id(x), elem: elem(x), act: Act::Remove });
    }
    ops.sort_by_key(|o| o.id);
    out.extend(ops);
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
