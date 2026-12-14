//! Primitives of the objects of a document.

use super::lists::list_prims;
use super::prim::{fill_of, point_radius, stroke_of, stroke_shape, Color, Fill, Item, Prim, P};
use super::stream::stream_prims;
use super::texts::text_prim;
use crate::doc::{Doc, Obj};
use crate::num::parse_nums;
use crate::raw::Record;
use crate::style::Style;
use kxmodel::draw::shapes::{arc_pts, arrow_head, ellipse_pts, rect_pts, rrect_pts};

fn frame_of(rec: &Record) -> Option<[f64; 4]> {
    let v = parse_nums(rec.get("frame")?.value());
    (v.len() >= 4).then(|| [v[0], v[1], v[2], v[3]])
}

/// Resolves logos (`Logo_lck sign X`) to a drawing stream (project EXTENSION).
pub trait LogoResolver {
    fn logo(&self, sign: &str) -> Option<&Record>;
}

impl LogoResolver for () {
    fn logo(&self, _: &str) -> Option<&Record> {
        None
    }
}

/// The sign a form gives its logo object when it names no logo of its own: the logo of the project.
pub(crate) const PROJECT_LOGO: &str = "0";

impl LogoResolver for Vec<Record> {
    fn logo(&self, sign: &str) -> Option<&Record> {
        let named = |r: &&Record| r.get_str("symbol").as_deref() == Some(sign);
        let first = || self.iter().find(|r| r.get_str("name").as_deref() == Some("Logo"));
        self.iter().find(named).or_else(|| if sign == PROJECT_LOGO { first() } else { None })
    }
}

/// Draws one object of a document.
pub fn object_prims(doc: &Doc, o: &Obj, logos: &dyn LogoResolver, out: &mut Vec<Prim>) {
    object_prims_with(doc, o, logos, &(), out)
}

/// Like [`object_prims`]; list objects get their cell texts from `lists`.
pub fn object_prims_with(doc: &Doc, o: &Obj, logos: &dyn LogoResolver, lists: &dyn crate::lists::ListSource, out: &mut Vec<Prim>) {
    let kind = o.raw_kind();
    let base = crate::style::base_kind(&kind).to_string();
    let st = &o.style;
    let rect = o.raw_nums("rect").unwrap_or_default();
    match base.as_str() {
        "Line" => {
            if let Some(v) = o.raw_nums("line") {
                if v.len() >= 4 {
                    out.push(Prim::Path { pts: vec![[v[0], v[1]], [v[2], v[3]]], closed: false, stroke: Some(stroke_of(st)), fill: None });
                    if kind.ends_with("_arr") {
                        arrow(&v, st, out);
                    }
                }
            }
        }
        "Rect" | "Oval" | "RRect" if rect.len() >= 4 => {
            let pts = match base.as_str() {
                "Rect" => rect_pts(rect[0], rect[1], rect[2], rect[3]),
                "Oval" => ellipse_pts(rect[0], rect[1], rect[2], rect[3]),
                _ => rrect_pts(rect[0], rect[1], rect[2], rect[3], o.raw_nums("radius").and_then(|v| v.first().copied()).unwrap_or(0.0)),
            };
            out.push(Prim::Path { pts, closed: true, stroke: stroke_shape(st), fill: fill_of(st) });
        }
        "Arc" if rect.len() >= 4 => {
            let ang = o.raw_nums("ang").and_then(|v| v.first().copied()).unwrap_or(0.0);
            let arc = o.raw_nums("arc").and_then(|v| v.first().copied()).unwrap_or(90.0);
            out.push(Prim::Path { pts: arc_pts(rect[0], rect[1], rect[2], rect[3], ang, arc), closed: false, stroke: stroke_shape(st), fill: None });
        }
        "Poly" => {
            let pts: Vec<P> = o.rec.get_all("pt").map(|l| parse_nums(l.value())).filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]).collect();
            let closed = pts.len() > 2 && pts.first() == pts.last();
            let fill = fill_of(st);
            out.push(Prim::Path { closed: closed || fill.is_some(), pts, stroke: stroke_shape(st), fill });
        }
        "Point" => {
            if let Some(v) = o.raw_nums("pt") {
                if v.len() >= 2 {
                    let r = point_radius(st);
                    out.push(Prim::Path { pts: ellipse_pts(v[0] - r, v[1] - r, 2.0 * r, 2.0 * r), closed: true, stroke: None, fill: Some(Fill::Solid(Color::BLACK)) });
                }
            }
        }
        "Symb" | "Pict" => {
            let ext = o.raw_int("ext").and_then(|n| doc.ext(n));
            let pt = o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]);
            match (ext, pt) {
                (Some(e), Some(pt)) if e.get("image").is_none() => stream_prims(&e.lines, pt, out),
                (Some(e), _) if e.get("image").is_some() && rect.len() >= 4 => {
                    let r = [rect[0], rect[1], rect[2], rect[3]];
                    let kind = e.get_str("image").unwrap_or_default();
                    match e.get("data").and_then(|l| l.payload.as_ref()).and_then(|p| crate::image::picture(&kind, p, r[2], r[3])) {
                        Some(raster) => out.push(Prim::Image { rect: r, raster }),
                        None => out.push(Prim::Placeholder { rect: r, label: "Bild".into() }),
                    }
                }
                (Some(e), None) if rect.len() >= 4 => {
                    // no insertion point: align frame with rect
                    if let Some(f) = frame_of(e) {
                        stream_prims(&e.lines, [rect[0] - f[0], rect[1] - f[1]], out)
                    }
                }
                _ => {}
            }
        }
        "Logo" if rect.len() >= 4 => {
            let sign = o.raw_get("sign").unwrap_or_default();
            if let Some(e) = logos.logo(sign.trim()) {
                if let Some(f) = frame_of(e) {
                    let cx = rect[0] + rect[2] / 2.0 - (f[0] + f[2] / 2.0);
                    let cy = rect[1] + rect[3] / 2.0 - (f[1] + f[3] / 2.0);
                    stream_prims(&e.lines, [cx, cy], out);
                }
            }
        }
        "List" if rect.len() >= 4 => list_prims(o, lists, out),
        "Work" if rect.len() >= 4 => match crate::cabview::work_prims(o, lists) {
            Some(v) => out.extend(v),
            None => out.push(Prim::Placeholder { rect: [rect[0], rect[1], rect[2], rect[3]], label: "Schaltschrank-Ansicht".into() }),
        },
        _ => {
            // all text-like objects: Text, Feld, sKen, sAns, ...
            if rect.len() >= 4 {
                if let Some(t) = o.text() {
                    if !t.is_empty() {
                        out.push(text_prim(st, &rect, t));
                    }
                }
            }
        }
    }
}

fn arrow(v: &[f64], st: &Style, out: &mut Vec<Prim>) {
    if let Some(pts) = arrow_head([v[0], v[1]], [v[2], v[3]]) {
        out.push(Prim::Path { pts, closed: true, stroke: Some(stroke_of(st)), fill: Some(Fill::Solid(Color::BLACK)) });
    }
}

/// All primitives of a document, tagged with the fixed id of their object.
pub fn doc_items(doc: &Doc, logos: &dyn LogoResolver) -> Vec<Item> {
    doc_items_with(doc, logos, &())
}

/// Like [`doc_items`], with cell texts for list objects.
///
/// Wires come first, everything else after in object order: a device or terminal drawn later than a wire (or a wire drawn
/// through an existing terminal) still covers it with its fill, as on paper. A terminal (filled circle with one connection
/// in the middle) thus sits *in* the wire instead of the wire running across it.
pub fn doc_items_with(doc: &Doc, logos: &dyn LogoResolver, lists: &dyn crate::lists::ListSource) -> Vec<Item> {
    let mut items = Vec::new();
    let ids = doc.ids();
    for pass in [true, false] {
        for (o, id) in doc.objects.iter().zip(&ids) {
            if crate::session::nets::is_wire(o) != pass {
                continue;
            }
            let mut v = Vec::new();
            object_prims_with(doc, o, logos, lists, &mut v);
            let id = kxmodel::ElementId::from_u32(*id);
            items.extend(v.into_iter().map(|p| Item { prim: p, obj: Some(id) }));
        }
    }
    items
}
