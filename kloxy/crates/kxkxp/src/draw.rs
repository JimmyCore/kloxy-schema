//! The picture of a kloxy sheet: the drawing primitives of its elements, set as EWF sets the same elements, so both
//! stores give the same picture. Symbol and form drawings come from the caller, who reads the definitions.

use crate::file::{self, Device, Figure, Item, Part, SheetFile};
use crate::map;
use kxmodel::draw::shapes::{arc_pts, arrow_head, dot_radius, ellipse_pts, line_width, rect_pts, rrect_pts};
use kxmodel::draw::{text_prim, Color, Fill, Item as Drawn, Prim, Stroke, TextStyle};
use kxmodel::{ElementId, P};
use std::collections::HashMap;

/// The primitives of the wires, lines, junctions, figures, symbols and texts of a sheet, tagged with their element:
/// wires first, then the rest in drawing order, so a device drawn later covers a wire with its fill. `symbol` draws a
/// symbol (name, insertion point, quarter turns, mirrored) where it stands, for a device and for a graphic; `form`
/// holds the primitives of each part of the sheet's form by position.
pub fn sheet_items(f: &SheetFile, symbol: &dyn Fn(&str, P, u8, bool) -> Vec<Prim>, form: &[Vec<Prim>]) -> Vec<Drawn> {
    let mut items: HashMap<u32, &Item> = HashMap::new();
    let mut parts: HashMap<u32, (&Part, &Device)> = HashMap::new();
    for i in &f.items {
        items.insert(i.id(), i);
        if let Item::Device(d) = i {
            parts.extend(d.parts.iter().map(|p| (p.id(), (p, d))));
        }
    }
    let mut out = Vec::new();
    for wires in [true, false] {
        for id in &f.head.order {
            let mut prims = Vec::new();
            match (items.get(id), parts.get(id)) {
                (Some(i @ Item::Wire { .. }), _) if wires => item_prims(i, &mut prims),
                (Some(Item::Wire { .. }), _) => {}
                (Some(Item::Form { part: Some(k), .. }), _) if !wires => prims = form.get(*k as usize).cloned().unwrap_or_default(),
                (Some(Item::Graphic { symbol: name, at, turn, mirror, .. }), _) if !wires => prims = symbol(name, *at, *turn, *mirror),
                (Some(i), _) if !wires => item_prims(i, &mut prims),
                (_, Some((Part::Symbol { .. }, d))) if !wires => prims = symbol(&d.symbol, d.at, d.turn, d.mirror),
                (_, Some((p, _))) if !wires => part_prims(p, &mut prims),
                _ => {}
            }
            out.extend(prims.into_iter().map(|prim| Drawn { prim, obj: Some(ElementId::from_u32(*id)) }));
        }
    }
    out
}

/// Screen hints for empty device texts: the label of each text in `labels` set grey and italic in the place of the field.
/// Never part of [`sheet_items`] (hints are not printed and not exported).
pub fn hint_items(f: &SheetFile, labels: &HashMap<ElementId, &str>) -> Vec<Drawn> {
    let mut out = Vec::new();
    for i in &f.items {
        let Item::Device(d) = i else { continue };
        for p in &d.parts {
            let Part::Text { id, text, at, look, outline, .. } = p else { continue };
            let Some(label) = labels.get(&ElementId::from_u32(*id)).filter(|_| text.trim().is_empty()) else { continue };
            let mut rect = match (outline, at) {
                (Some(a), _) => [a[0], a[1], a[2] - a[0], a[3] - a[1]],
                (None, Some(p)) => [p[0], p[1], 0.0, look.size_pt],
                (None, None) => continue,
            };
            // an empty field may have been shrunk to nothing: give the hint room (the justified edge stays)
            let need = label.chars().count() as f64 * look.size_pt * 0.55;
            if rect[2].abs() < need {
                let grow = need - rect[2].abs();
                match look.align {
                    Some(file::Align::Right) => rect[0] -= grow,
                    Some(file::Align::Center) => rect[0] -= grow / 2.0,
                    _ => {}
                }
                rect[2] = need;
            }
            let mut prim = text_prim(&style(look), &rect, label.to_string());
            if let Prim::Text { italic, color, .. } = &mut prim {
                *italic = true;
                *color = Color(150, 150, 150);
            }
            out.push(Drawn { prim, obj: Some(ElementId::from_u32(*id)) });
        }
    }
    out.sort_by_key(|it| it.obj);
    out
}

/// The texts of the fields of a sheet by their position in its form, as a form reader takes them. A fixed text of the
/// form is listed when the sheet has its own text for it (a translation).
pub fn field_texts(f: &SheetFile) -> Vec<(usize, String)> {
    f.items
        .iter()
        .filter_map(|i| match i {
            Item::Form { form: file::FormKind::Field(_), part: Some(k), text, .. } => Some((*k as usize, text.clone().unwrap_or_default())),
            Item::Form { form: file::FormKind::Other, part: Some(k), text: Some(text), .. } => Some((*k as usize, text.clone())),
            _ => None,
        })
        .collect()
}

fn color(hex: &str) -> Color {
    let c = map::color(hex);
    Color(c.0, c.1, c.2)
}

/// A line as drawn: a width of 0 is the thinnest line.
fn line(s: &file::Stroke) -> Stroke {
    Stroke { width: line_width(s.width_pt), color: color(&s.color), dash: s.dash_pt.clone() }
}

/// The outline of an area: a width of 0 draws none.
fn outline(s: &file::Stroke) -> Option<Stroke> {
    (s.width_pt != 0.0).then(|| line(s))
}

fn fill(f: &file::Fill) -> Option<Fill> {
    match f {
        file::Fill::None => None,
        file::Fill::Paper => Some(Fill::Solid(Color::WHITE)),
        file::Fill::Color(c) => Some(Fill::Solid(color(c))),
    }
}

fn style(t: &file::TextLook) -> TextStyle {
    TextStyle {
        size: t.size_pt,
        bold: t.bold,
        italic: t.italic,
        font: if t.font.is_empty() { "Helvetica".into() } else { t.font.clone() },
        color: color(&t.color),
        just: match t.align {
            Some(file::Align::Center) => 1,
            Some(file::Align::Right) => 2,
            _ => 0,
        },
        line: t.line_spacing,
        rotate: t.turn_deg,
        kern: t.char_spacing,
    }
}

/// A text set in its box (x0, y0, x1, y1); without one it starts at `at` and does not wrap.
fn text(text: &str, look: &file::TextLook, area: Option<file::Rect>, at: Option<P>, out: &mut Vec<Prim>) {
    if text.is_empty() {
        return;
    }
    let rect = match (area, at) {
        (Some(a), _) => [a[0], a[1], a[2] - a[0], a[3] - a[1]],
        (None, Some(p)) => [p[0], p[1], 0.0, look.size_pt],
        (None, None) => return,
    };
    out.push(text_prim(&style(look), &rect, text.to_string()));
}

fn item_prims(i: &Item, out: &mut Vec<Prim>) {
    match i {
        Item::Wire { a, b, stroke, .. } | Item::Line { a, b, stroke, .. } => out.push(Prim::Path { pts: vec![*a, *b], closed: false, stroke: Some(line(stroke)), fill: None }),
        Item::Junction { at, .. } => {
            // a junction keeps no line width: the dot of a thin line
            let r = dot_radius(0.0);
            out.push(Prim::Path { pts: ellipse_pts(at[0] - r, at[1] - r, 2.0 * r, 2.0 * r), closed: true, stroke: None, fill: Some(Fill::Solid(Color::BLACK)) });
        }
        Item::Shape { figure, stroke, fill: f, .. } => figure_prims(figure, stroke, fill(f), out),
        Item::Text { at, text: t, look, area, .. } => text(t, look, *area, Some(*at), out),
        Item::DeviceText { at, text: t, look, area, .. } => text(t, look, *area, *at, out),
        Item::Form { part: None, form, text: t, outline: Some(r), look, .. } => {
            // a field or logo of a form being edited: its box, and the field's key where it shows no text yet
            out.push(Prim::Path {
                pts: rect_pts(r[0], r[1], r[2] - r[0], r[3] - r[1]),
                closed: true,
                stroke: Some(Stroke { width: line_width(0.0), color: Color::BLACK, dash: vec![2.0, 2.0] }),
                fill: None,
            });
            let shown = match (form, t) {
                (_, Some(t)) if !t.is_empty() => t.clone(),
                (file::FormKind::Field(k), _) => format!("«{k}»"),
                (file::FormKind::Logo, _) => "Logo".into(),
                _ => String::new(),
            };
            let look = look.clone().unwrap_or_else(|| file::TextLook {
                size_pt: 9.0,
                font: String::new(),
                bold: false,
                italic: false,
                color: "#000000".into(),
                align: None,
                turn_deg: 0.0,
                line_spacing: 1.0,
                char_spacing: 0.0,
            });
            text(&shown, &look, Some(*r), None, out);
        }
        Item::Device(_) | Item::Graphic { .. } | Item::Form { .. } | Item::Table { .. } | Item::Other { .. } => {}
    }
}

fn part_prims(p: &Part, out: &mut Vec<Prim>) {
    match p {
        Part::Text { text: t, look, outline, at, .. } => text(t, look, *outline, *at, out),
        Part::Pin { label: Some(l), outline, .. } | Part::Port { label: Some(l), outline, .. } => text(&l.text, &l.look, l.area.or(*outline), l.at, out),
        _ => {}
    }
}

fn figure_prims(figure: &Figure, s: &file::Stroke, fill: Option<Fill>, out: &mut Vec<Prim>) {
    let size = |a: &P, b: &P| (a[0], a[1], b[0] - a[0], b[1] - a[1]);
    match figure {
        Figure::Rect { a, b } => {
            let (x, y, w, h) = size(a, b);
            out.push(Prim::Path { pts: rect_pts(x, y, w, h), closed: true, stroke: outline(s), fill });
        }
        // the corner radius is not kept: drawn with square corners
        Figure::RoundRect { a, b } => {
            let (x, y, w, h) = size(a, b);
            out.push(Prim::Path { pts: rrect_pts(x, y, w, h, 0.0), closed: true, stroke: outline(s), fill });
        }
        Figure::Oval { a, b } => {
            let (x, y, w, h) = size(a, b);
            out.push(Prim::Path { pts: ellipse_pts(x, y, w, h), closed: true, stroke: outline(s), fill });
        }
        Figure::Arc { from, to } => {
            let (x, y, w, h, start) = quarter(*from, *to);
            out.push(Prim::Path { pts: arc_pts(x, y, w, h, start, 90.0), closed: false, stroke: outline(s), fill: None });
        }
        Figure::Polygon { points } => {
            let closed = points.len() > 2 && points.first() == points.last();
            out.push(Prim::Path { pts: points.clone(), closed: closed || fill.is_some(), stroke: outline(s), fill });
        }
        Figure::Arrow { from, to } => {
            out.push(Prim::Path { pts: vec![*from, *to], closed: false, stroke: Some(line(s)), fill: None });
            if let Some(pts) = arrow_head(*from, *to) {
                out.push(Prim::Path { pts, closed: true, stroke: Some(line(s)), fill: Some(Fill::Solid(Color::BLACK)) });
            }
        }
    }
}

/// The ellipse box and start angle (0° at 12 o'clock, clockwise) of a quarter circle from `from` to `to`: its centre is
/// below or above `from` on the height of `to`.
fn quarter(from: P, to: P) -> (f64, f64, f64, f64, f64) {
    let c = [from[0], to[1]];
    let (dx, dy) = (to[0] - c[0], from[1] - c[1]);
    let (rx, ry) = (dx.abs(), dy.abs());
    let start = match (dy >= 0.0, dx >= 0.0) {
        (true, true) => 0.0,
        (false, true) => 90.0,
        (false, false) => 180.0,
        (true, false) => 270.0,
    };
    (c[0] - rx, c[1] - ry, 2.0 * rx, 2.0 * ry, start)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> file::TextLook {
        file::TextLook { size_pt: 10.0, font: String::new(), bold: false, italic: false, color: "#000000".into(), align: Some(file::Align::Left), turn_deg: 90.0, line_spacing: 1.5, char_spacing: 0.0 }
    }

    fn stroke(w: f64) -> file::Stroke {
        file::Stroke { width_pt: w, color: "#ff0000".into(), dash_pt: vec![] }
    }

    fn prims(i: Item) -> Vec<Prim> {
        let mut out = Vec::new();
        item_prims(&i, &mut out);
        out
    }

    #[test]
    fn a_text_is_set_in_its_box_with_its_turn_and_line_spacing() {
        let p = prims(Item::Text { id: 1, at: [10.0, 20.0], text: "Pumpe".into(), look: look(), area: Some([10.0, 20.0, 50.0, 32.0]), placement: None, user_lock: false });
        let [Prim::Text { w, h, rotate, line, just, font, .. }] = p.as_slice() else { panic!("{p:?}") };
        assert_eq!((*w, *h, *rotate, *line), (40.0, 12.0, 90.0, 1.5));
        assert_eq!(*just, 2, "a turned text mirrors its justification");
        assert_eq!(font, "Helvetica", "no font is the font EWF sets");
        assert!(prims(Item::Text { id: 1, at: [0.0, 0.0], text: String::new(), look: look(), area: None, placement: None, user_lock: false }).is_empty(), "an empty text draws nothing");
    }

    #[test]
    fn lines_figures_and_arrows_draw_with_their_strokes() {
        let p = prims(Item::Line { id: 1, a: [0.0, 0.0], b: [10.0, 0.0], stroke: stroke(0.0), outline: None, user_lock: false });
        assert!(matches!(&p[..], [Prim::Path { stroke: Some(s), .. }] if s.width == 0.25 && s.color == Color(255, 0, 0)), "a line of width 0 is the thinnest line");
        let rect =
            |w| prims(Item::Shape { id: 1, figure: Figure::Rect { a: [0.0, 0.0], b: [10.0, 5.0] }, stroke: stroke(w), fill: file::Fill::Paper, fill_color: None, outline: None, user_lock: false });
        assert!(matches!(&rect(0.0)[..], [Prim::Path { stroke: None, fill: Some(Fill::Solid(Color::WHITE)), closed: true, .. }]), "an outline of width 0 is none");
        let arrow =
            prims(Item::Shape { id: 1, figure: Figure::Arrow { from: [0.0, 0.0], to: [20.0, 0.0] }, stroke: stroke(1.0), fill: file::Fill::None, fill_color: None, outline: None, user_lock: false });
        assert_eq!(arrow.len(), 2, "shaft and head");
        let poly = |fill| {
            prims(Item::Shape { id: 1, figure: Figure::Polygon { points: vec![[0.0, 0.0], [10.0, 0.0], [5.0, 5.0]] }, stroke: stroke(1.0), fill, fill_color: None, outline: None, user_lock: false })
        };
        assert!(matches!(&poly(file::Fill::None)[..], [Prim::Path { closed: false, .. }]));
        assert!(matches!(&poly(file::Fill::Color("#00ff00".into()))[..], [Prim::Path { closed: true, fill: Some(Fill::Solid(Color(0, 255, 0))), .. }]), "a filled polygon closes");
    }

    #[test]
    fn a_quarter_circle_starts_where_its_figure_starts() {
        // centre at the origin: from above to the right is the arc from 12 to 3 o'clock
        assert_eq!(quarter([0.0, 10.0], [10.0, 0.0]), (-10.0, -10.0, 20.0, 20.0, 0.0));
        assert_eq!(quarter([0.0, -10.0], [10.0, 0.0]).4, 90.0);
        assert_eq!(quarter([0.0, -10.0], [-10.0, 0.0]).4, 180.0);
        assert_eq!(quarter([0.0, 10.0], [-10.0, 0.0]).4, 270.0);
        let pts = arc_pts(-10.0, -10.0, 20.0, 20.0, 0.0, 90.0);
        let (a, b) = (pts[0], pts[pts.len() - 1]);
        assert!((a[0] - 0.0).abs() < 1e-9 && (a[1] - 10.0).abs() < 1e-9 && (b[0] - 10.0).abs() < 1e-9 && b[1].abs() < 1e-9);
    }
}
