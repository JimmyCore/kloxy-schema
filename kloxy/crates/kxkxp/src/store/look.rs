//! How the elements of a sheet are drawn, in the terms of the operations.

use super::Project;
use crate::file::{self, Item, Part, SheetFile};
use crate::map;
use kxmodel::edit::{Appearance, EditError};
use kxmodel::{ElementId, Rect, SheetId, P};
use std::collections::HashMap;

impl Project {
    /// The look of every element of sheet `id` that has one, by id: stroke and fill of wires, lines and figures, the
    /// figure, the look of texts with the box they are set in.
    pub fn appearances(&self, id: SheetId) -> HashMap<ElementId, Appearance> {
        let Some(f) = self.folder.loaded(id.as_u32()) else { return HashMap::new() };
        let mut looks = HashMap::new();
        let mut put = |id: u32, a: Appearance| {
            looks.insert(ElementId::from_u32(id), a);
        };
        let text = |look: &file::TextLook, area: Option<Rect>| Appearance { text: Some(map::text_look(look)), text_box: area, ..Default::default() };
        for item in &f.items {
            match item {
                Item::Wire { id, stroke, .. } => put(*id, Appearance { stroke: Some(map::stroke(stroke)), ..Default::default() }),
                Item::Line { id, stroke, outline, .. } => put(*id, Appearance { stroke: Some(map::stroke(stroke)), outline: *outline, ..Default::default() }),
                Item::Shape { id, figure, stroke, fill, outline, .. } => {
                    put(*id, Appearance { stroke: Some(map::stroke(stroke)), fill: map::fill(fill), figure: Some(map::figure(figure)), outline: *outline, ..Default::default() })
                }
                Item::Text { id, look, area, .. } | Item::DeviceText { id, look, area, .. } => put(*id, text(look, *area)),
                Item::Device(d) => {
                    for p in &d.parts {
                        match p {
                            Part::Text { id, look, outline, .. } => put(*id, text(look, *outline)),
                            Part::Pin { id, label: Some(l), .. } | Part::Port { id, label: Some(l), .. } => put(*id, text(&l.look, l.area)),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        looks
    }

    /// The look of element `el` of sheet `id` (see [`Project::appearances`]).
    pub fn appearance(&self, id: SheetId, el: ElementId) -> Option<Appearance> {
        self.appearances(id).remove(&el)
    }

    /// The frame (x, y, width, height) of a rectangle, rounded rectangle, oval or quarter arc, or the box of a free
    /// text, on sheet `id`; `None` for other elements.
    pub fn frame(&self, id: SheetId, el: ElementId) -> Option<[f64; 4]> {
        self.folder.loaded(id.as_u32())?.items.iter().find(|i| i.id() == el.as_u32()).and_then(frame_of)
    }
}

impl kxmodel::edit::Looks for Project {
    fn appearances(&self, sheet: SheetId) -> HashMap<ElementId, Appearance> {
        Project::appearances(self, sheet)
    }
}

/// The frame of an item (see [`Project::frame`]).
fn frame_of(item: &Item) -> Option<[f64; 4]> {
    let of = |r: Rect| [r[0], r[1], r[2] - r[0], r[3] - r[1]];
    match item {
        Item::Text { area, .. } => area.map(|a| of(normal(a))),
        Item::Shape { figure, .. } => match figure {
            file::Figure::Rect { a, b } | file::Figure::RoundRect { a, b } | file::Figure::Oval { a, b } => Some(of(corners(*a, *b))),
            file::Figure::Arc { from, to } => {
                let (c, r) = arc_circle(*from, *to);
                Some([c[0] - r[0], c[1] - r[1], 2.0 * r[0], 2.0 * r[1]])
            }
            _ => None,
        },
        _ => None,
    }
}

/// Gives the frame of element `id` the width and height `size` (at least 1 pt each); its corner `x`, `y` stays.
pub(super) fn resize(f: &mut SheetFile, id: ElementId, size: [f64; 2]) -> Result<(), EditError> {
    let item = f.items.iter_mut().find(|i| i.id() == id.as_u32()).ok_or(EditError::NoElement(id))?;
    let r = frame_of(item).ok_or(EditError::WrongElement(id, "ohne Rahmen"))?;
    let (w, h) = (size[0].max(1.0), size[1].max(1.0));
    let (a, b) = ([r[0], r[1]], [r[0] + w, r[1] + h]);
    match item {
        Item::Text { area, .. } => *area = Some([a[0], a[1], b[0], b[1]]),
        Item::Shape { figure, outline, .. } => {
            let new = match &*figure {
                file::Figure::Rect { .. } => file::Figure::Rect { a, b },
                file::Figure::RoundRect { .. } => file::Figure::RoundRect { a, b },
                file::Figure::Oval { .. } => file::Figure::Oval { a, b },
                file::Figure::Arc { from, to } => {
                    // the same quarter, on the new circle
                    let (c, _) = arc_circle(*from, *to);
                    let (sx, sy) = ((to[0] - c[0]).signum(), (from[1] - c[1]).signum());
                    let (rx, ry) = (w / 2.0, h / 2.0);
                    let c = [a[0] + rx, a[1] + ry];
                    file::Figure::Arc { from: [c[0], c[1] + sy * ry], to: [c[0] + sx * rx, c[1]] }
                }
                other => other.clone(),
            };
            *figure = new;
            *outline = super::outline(&map::figure(figure));
        }
        _ => return Err(EditError::WrongElement(id, "ohne Rahmen")),
    }
    Ok(())
}

/// Centre and radii of a quarter arc: `from` above or below the centre, `to` beside it.
fn arc_circle(from: P, to: P) -> (P, [f64; 2]) {
    ([from[0], to[1]], [(to[0] - from[0]).abs(), (from[1] - to[1]).abs()])
}

/// The box of two corners, x0, y0, x1, y1.
fn corners(a: P, b: P) -> Rect {
    [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]
}

/// A box with x0 <= x1 and y0 <= y1.
fn normal(r: Rect) -> Rect {
    corners([r[0], r[1]], [r[2], r[3]])
}
