//! Turning and mirroring. A device turns about its insertion point (its texts keep their reading direction), so every
//! point and box of its parts moves as the sheet format does; wires that end on its pins follow them. Everything else
//! turns about the middle of the common box of what is selected.

use super::text::refresh_outline;
use super::{bbox_union, corners, outline, refused, Index};
use crate::file::{self, Device, Item, Part, Rect, SheetFile};
use kxmodel::edit::{EditError, Turn};
use kxmodel::P;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Rot90,
    Rot180,
    Rot270,
    FlipH,
    FlipV,
}

fn op_of(t: Turn) -> Op {
    match t {
        Turn::Left => Op::Rot90,
        Turn::Half => Op::Rot180,
        Turn::Right => Op::Rot270,
        Turn::MirrorX => Op::FlipH,
        Turn::MirrorY => Op::FlipV,
    }
}

/// `p` turned or mirrored about `o`.
fn about(op: Op, o: P, p: P) -> P {
    let (x, y) = (p[0] - o[0], p[1] - o[1]);
    match op {
        Op::Rot90 => [o[0] - y, o[1] + x],
        Op::Rot180 => [o[0] - x, o[1] - y],
        Op::Rot270 => [o[0] + y, o[1] - x],
        Op::FlipH => [o[0] - x, o[1] + y],
        Op::FlipV => [o[0] + x, o[1] - y],
    }
}

/// The box of the moved corners of `r`.
fn corners_box(f: &dyn Fn(P) -> P, r: Rect) -> Rect {
    let cs = [f([r[0], r[1]]), f([r[2], r[1]]), f([r[0], r[3]]), f([r[2], r[3]])];
    let x0 = cs.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    let y0 = cs.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    let x1 = cs.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    let y1 = cs.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    [x0, y0, x1, y1]
}

/// A box of the same size around the moved middle: a text keeps its box, so it stays readable.
fn centre_box(f: &dyn Fn(P) -> P, r: Rect) -> Rect {
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    let c = f([r[0] + w / 2.0, r[1] + h / 2.0]);
    [c[0] - w / 2.0, c[1] - h / 2.0, c[0] - w / 2.0 + w, c[1] - h / 2.0 + h]
}

/// The orientation a symbol has after `op`, as quarter turns after mirroring.
fn orientation(turn: u8, mirror: bool, op: Op) -> (u8, bool) {
    match op {
        Op::Rot90 => ((turn + 1) % 4, mirror),
        Op::Rot180 => ((turn + 2) % 4, mirror),
        Op::Rot270 => ((turn + 3) % 4, mirror),
        Op::FlipH => ((4 - turn) % 4, !mirror),
        Op::FlipV => ((6 - turn) % 4, !mirror),
    }
}

/// Turns a device not yet on the sheet about its insertion point (nothing follows it).
pub(super) fn turn_alone(d: &mut Device, t: Turn) {
    turn_device(d, op_of(t), &mut Vec::new());
}

/// Turns a graphic not yet on the sheet about its insertion point.
pub(super) fn turn_graphic(at: P, turn: &mut u8, mirror: &mut bool, frame: &mut Option<Rect>, t: Turn) {
    turn_graphic_by(at, turn, mirror, frame, op_of(t));
}

fn turn_graphic_by(at: P, turn: &mut u8, mirror: &mut bool, frame: &mut Option<Rect>, op: Op) {
    let f = move |p: P| about(op, at, p);
    *frame = frame.map(|r| corners_box(&f, r));
    (*turn, *mirror) = orientation(*turn, *mirror, op);
}

/// Turns one device about its insertion point; the old and new places of its pins go to `pins`.
fn turn_device(d: &mut Device, op: Op, pins: &mut Vec<(P, P)>) {
    let origin = d.at;
    let f = move |p: P| about(op, origin, p);
    move_device(d, &f, pins);
    (d.turn, d.mirror) = orientation(d.turn, d.mirror, op);
}

/// Moves every point and box of a device by `f` (texts keep the size of their boxes); the old and new places of its pins
/// go to `pins`.
pub(super) fn move_device(d: &mut Device, f: &dyn Fn(P) -> P, pins: &mut Vec<(P, P)>) {
    let mut bound: Option<Rect> = None;
    let mut cover = |r: Rect| bound = Some(bound.map_or(r, |b| [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[2]), b[3].max(r[3])]));
    d.frame = d.frame.map(|r| corners_box(f, r));
    let (at, frame) = (d.at, d.frame);
    for p in d.parts.iter_mut() {
        match p {
            Part::Frame { .. } => {}
            Part::Symbol { outline, .. } => {
                if let Some(fr) = frame {
                    *outline = Some(bbox_union(fr, at));
                    cover(fr);
                }
            }
            Part::Text { at: text_at, outline, .. } => match outline {
                Some(o) => {
                    *o = centre_box(f, *o);
                    *text_at = text_at.map(|_| [o[0], o[1]]);
                    cover(*o);
                }
                None => *text_at = text_at.map(f),
            },
            Part::Pin { at: pt, label, outline, .. } | Part::Port { at: pt, label, outline, .. } => {
                let new = f(*pt);
                pins.push((*pt, new));
                let area = label.as_mut().and_then(|l| {
                    l.at = l.at.map(f);
                    l.area = l.area.map(|a| centre_box(f, a));
                    l.area
                });
                if let Some(b) = area.or_else(|| outline.map(|o| centre_box(f, o))) {
                    *outline = Some(bbox_union(b, new));
                    cover(b);
                }
                *pt = new;
            }
            Part::Other { outline, .. } => {
                if let Some(o) = outline {
                    *o = centre_box(f, *o);
                    cover(*o);
                }
            }
        }
    }
    // the frame in front of the group is as big as everything inside it, to whole points
    if let (Some(b), Some(Part::Frame { outline, .. })) = (bound, d.parts.first_mut()) {
        let (x0, y0) = (b[0].floor(), b[1].floor());
        *outline = Some([x0, y0, x0 + (b[2] - b[0]).ceil(), y0 + (b[3] - b[1]).ceil()]);
    }
    refresh_outline(d);
}

/// The corners of the box of a quarter circle: its centre is at the corner below or above `from` on the height of `to`.
fn arc_box(from: P, to: P) -> (Rect, i64) {
    let (rx, ry) = ((to[0] - from[0]).abs(), (to[1] - from[1]).abs());
    let c = [from[0], to[1]];
    let start = match (to[0] >= from[0], to[1] <= from[1]) {
        (true, true) => 0,
        (true, false) => 90,
        (false, true) => 270,
        (false, false) => 180,
    };
    ([c[0] - rx, c[1] - ry, c[0] + rx, c[1] + ry], start)
}

/// The quarter circle of a box and the angle it starts at.
fn arc_of(r: Rect, start: i64) -> Option<(P, P)> {
    let (rx, ry) = ((r[2] - r[0]) / 2.0, (r[3] - r[1]) / 2.0);
    let c = [r[0] + rx, r[1] + ry];
    let (dy, dx) = match start {
        0 => (ry, rx),
        90 => (-ry, rx),
        180 => (-ry, -rx),
        270 => (ry, -rx),
        _ => return None,
    };
    Some(([c[0], c[1] + dy], [c[0] + dx, c[1]]))
}

fn turn_figure(fig: &mut file::Figure, f: &dyn Fn(P) -> P, op: Op) {
    let boxed = |a: &mut P, b: &mut P| {
        let r = corners_box(f, corners(*a, *b));
        (*a, *b) = ([r[0], r[1]], [r[2], r[3]]);
    };
    match fig {
        file::Figure::Rect { a, b } | file::Figure::RoundRect { a, b } | file::Figure::Oval { a, b } => boxed(a, b),
        file::Figure::Arrow { from, to } => (*from, *to) = (f(*from), f(*to)),
        file::Figure::Polygon { points } => points.iter_mut().for_each(|p| *p = f(*p)),
        file::Figure::Arc { from, to } => {
            let (r, start) = arc_box(*from, *to);
            let start = match op {
                Op::Rot90 => start - 90,
                Op::Rot180 => start + 180,
                Op::Rot270 => start + 90,
                Op::FlipH => -start - 90,
                Op::FlipV => 90 - start,
            }
            .rem_euclid(360);
            if let Some((a, b)) = arc_of(corners_box(f, r), start) {
                (*from, *to) = (a, b);
            }
        }
    }
}

/// The box of a text: the one it has, else the one a new text of its size gets.
fn text_box(at: P, area: Option<Rect>, text: &str, size: f64) -> Rect {
    area.unwrap_or_else(|| {
        let (w, h) = kxmodel::new_text_box(text, size);
        [at[0], at[1], at[0] + w, at[1] + h]
    })
}

/// Moves a text to where turning puts its box. It keeps its box and reads the way it did when it is mirrored or turned
/// half; a quarter turn turns it.
fn turn_text(at: &mut P, text: &str, look: &mut file::TextLook, area: &mut Option<Rect>, m: &dyn Fn(P) -> P, op: Op) {
    let old = text_box(*at, *area, text, look.size_pt);
    let new = centre_box(m, old);
    // a point of its own (not the corner of the box) moves as it is
    *at = if *at == [old[0], old[1]] { [new[0], new[1]] } else { m(*at) };
    if area.is_some() {
        *area = Some(new);
    }
    let quarter = match op {
        Op::Rot90 => 90.0,
        Op::Rot270 => 270.0,
        _ => 0.0,
    };
    look.turn_deg = (look.turn_deg + quarter).rem_euclid(360.0);
}

/// The box of a free element, `None` for one that cannot be turned here: a form part has only its outline, no shape.
fn free_box(i: &Item) -> Result<Rect, EditError> {
    match i {
        Item::Text { at, text, look, area, .. } | Item::DeviceText { at: Some(at), text, look, area, .. } => Ok(text_box(*at, *area, text, look.size_pt)),
        Item::Wire { a, b, .. } | Item::Line { a, b, .. } => Ok(corners(*a, *b)),
        Item::Junction { at, .. } => Ok([at[0], at[1], at[0], at[1]]),
        Item::Shape { figure, outline: o, .. } => Ok(o.or_else(|| super::outline(&figure_model(figure))).unwrap_or_default()),
        _ => Err(refused("Texte und Formularteile drehen und spiegeln")),
    }
}

fn figure_model(f: &file::Figure) -> kxmodel::edit::Figure {
    use kxmodel::edit::Figure as M;
    match f {
        file::Figure::Rect { a, b } => M::Rect { a: *a, b: *b },
        file::Figure::RoundRect { a, b } => M::RoundRect { a: *a, b: *b },
        file::Figure::Oval { a, b } => M::Oval { a: *a, b: *b },
        file::Figure::Arc { from, to } => M::Arc { from: *from, to: *to },
        file::Figure::Polygon { points } => M::Polygon(points.clone()),
        file::Figure::Arrow { from, to } => M::Arrow { from: *from, to: *to },
    }
}

/// The ends of wires on a pin that moved go with it, each end once, from where it was.
pub(super) fn follow_pins(f: &mut SheetFile, pins: &[(P, P)]) {
    let near = |a: P, b: P| (a[0] - b[0]).abs() < 0.5 && (a[1] - b[1]).abs() < 0.5;
    for i in f.items.iter_mut() {
        let (Item::Wire { a, b, .. } | Item::Line { a, b, .. }) = i else { continue };
        let (a0, b0) = (*a, *b);
        if let Some((_, to)) = pins.iter().find(|(from, _)| near(a0, *from)) {
            *a = *to;
        }
        if let Some((_, to)) = pins.iter().find(|(from, _)| near(b0, *from)) {
            *b = *to;
        }
        if let Item::Line { a, b, outline, .. } = i {
            if (*a, *b) != (a0, b0) {
                *outline = Some(corners(*a, *b));
            }
        }
    }
}

/// Turns the selected devices and graphics about their insertion points, then the other selected elements about their common middle.
pub(super) fn turn(f: &mut SheetFile, ids: &[kxmodel::ElementId], t: Turn) -> Result<(), EditError> {
    let op = op_of(t);
    let items: BTreeSet<usize> = Index::of(f).items(ids)?;
    let (symbols, free): (Vec<usize>, Vec<usize>) = items.into_iter().partition(|k| matches!(f.items[*k], Item::Device(_) | Item::Graphic { .. }));
    // refuse before anything is changed what cannot be turned
    for k in &free {
        free_box(&f.items[*k])?;
    }
    let mut pins: Vec<(P, P)> = Vec::new();
    for k in &symbols {
        match &mut f.items[*k] {
            Item::Device(d) => turn_device(d, op, &mut pins),
            Item::Graphic { at, turn, mirror, frame, .. } => turn_graphic_by(*at, turn, mirror, frame, op),
            _ => {}
        }
    }
    follow_pins(f, &pins);
    if free.is_empty() {
        return Ok(());
    }
    let mut boxed: Option<Rect> = None;
    for k in &free {
        let r = free_box(&f.items[*k])?;
        boxed = Some(boxed.map_or(r, |b| [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[2]), b[3].max(r[3])]));
    }
    let b = boxed.unwrap_or_default();
    let c = [((b[0] + b[2]) / 2.0).round(), ((b[1] + b[3]) / 2.0).round()];
    let m = |p: P| about(op, c, p);
    for k in &free {
        match &mut f.items[*k] {
            Item::Wire { a, b, .. } => (*a, *b) = (m(*a), m(*b)),
            Item::Line { a, b, outline, .. } => {
                (*a, *b) = (m(*a), m(*b));
                *outline = Some(corners(*a, *b));
            }
            Item::Junction { at, .. } => *at = m(*at),
            Item::Text { at, text, look, area, .. } | Item::DeviceText { at: Some(at), text, look, area, .. } => turn_text(at, text, look, area, &m, op),
            Item::Shape { figure, outline: o, .. } => {
                turn_figure(figure, &m, op);
                *o = outline(&figure_model(figure));
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPS: [Op; 5] = [Op::Rot90, Op::Rot180, Op::Rot270, Op::FlipH, Op::FlipV];

    /// The point as the stored orientation puts it: mirrored first, then turned.
    fn oriented(turn: u8, mirror: bool, p: P) -> P {
        let o = [0.0, 0.0];
        let p = if mirror { about(Op::FlipH, o, p) } else { p };
        (0..turn).fold(p, |p, _| about(Op::Rot90, o, p))
    }

    #[test]
    fn the_orientation_follows_every_sequence_of_turns() {
        let start = [3.0, 1.0];
        for a in OPS {
            for b in OPS {
                for c in OPS {
                    let mut direct = start;
                    let (mut turn, mut mirror) = (0, false);
                    for op in [a, b, c] {
                        direct = about(op, [0.0, 0.0], direct);
                        (turn, mirror) = orientation(turn, mirror, op);
                    }
                    assert_eq!(oriented(turn, mirror, start), direct);
                }
            }
        }
    }

    #[test]
    fn a_quarter_circle_keeps_its_start_when_it_is_read_back() {
        for (from, to) in [([10.0, 30.0], [30.0, 10.0]), ([10.0, 10.0], [30.0, 30.0]), ([30.0, 10.0], [10.0, 30.0]), ([30.0, 30.0], [10.0, 10.0])] {
            let (r, start) = arc_box(from, to);
            assert_eq!(arc_of(r, start), Some((from, to)));
        }
    }
}
