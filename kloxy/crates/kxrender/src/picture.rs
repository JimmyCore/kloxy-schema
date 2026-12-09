//! The picture of a page for the UI: the draw list of a page (list pages with project lists, article data and symbol
//! libraries) and its compact binary encoding.
//!
//! Little endian. Header: `MSP1`, paper[4], frame[4], zero point[2], grid (all f32), number of entries (u32).
//! Entry: kind (u8), object (i32, -1 = form), then per kind:
//! - 0 path: flags (u8: 1 closed, 2 stroke, 4 fill, 8 pattern), points (u32 n, f32 2n),
//!   stroke: width f32, RGB, dash pattern (u8 n, f32 n); fill: RGB
//! - 1 text: origin x/y, width, height, size, line spacing, rotation (f32), justification (i8),
//!   flags (u8: 1 bold, 2 italic), RGB, text, font (each u32 length + UTF-8), letter spacing (f32)
//! - 2 placeholder: rectangle (f32 4), label
//! - 3 image: rectangle (f32 4), width, height (u32), RGBA

use kxewf::doc::PageHeader;
use kxewf::draw::{doc_items, doc_items_with, Color, Fill, Item, Prim};
use kxewf::library::Article;
use kxewf::session::Session;
use std::sync::Arc;

/// The draw list of page `num`. List pages draw the project lists with the article data (pictures and sizes of the
/// cabinet view) from `articles`, which is only called for them, and the symbol libraries of the session.
pub fn page_items(s: &Session, num: i64, articles: impl FnOnce() -> Arc<Vec<Article>>) -> Vec<Item> {
    let Some(d) = s.doc(num) else { return vec![] };
    let lists = s.model(num).is_some_and(|m| !m.tables.is_empty());
    match s.project() {
        Some(p) if lists => {
            let arts = articles();
            let lookup = |id: &str| s.symbol_lookup.as_ref().and_then(|f| f(id));
            doc_items_with(d, &s.logos(), &kxewf::lists::ProjectLists::new(p, &arts).with_symbols(&lookup))
        }
        _ => doc_items(d, &s.logos()),
    }
}

/// The encoded picture of page `num`: its draw list plus `hints`, which only the screen shows (not the PDF).
pub fn page_picture(s: Option<&Session>, num: i64, items: &[Item], hints: Vec<Item>) -> Vec<u8> {
    let header = s.and_then(|s| s.doc(num)).map(|d| d.header()).unwrap_or_default();
    if hints.is_empty() {
        return encode_page(&header, items);
    }
    let mut all = items.to_vec();
    all.extend(hints);
    encode_page(&header, &all)
}

struct W(Vec<u8>);

impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f(&mut self, v: f64) {
        self.0.extend_from_slice(&(v as f32).to_le_bytes());
    }
    fn rgb(&mut self, c: Color) {
        self.0.extend_from_slice(&[c.0, c.1, c.2]);
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
}

/// Encodes the draw list of a page for the UI.
pub fn encode_page(h: &PageHeader, items: &[Item]) -> Vec<u8> {
    let mut w = W(Vec::with_capacity(items.len() * 48 + 64));
    w.0.extend_from_slice(b"MSP1");
    for v in h.paper.iter().chain(h.frame.iter()).chain(h.zero.iter()) {
        w.f(*v);
    }
    w.f(h.grid);
    w.u32(items.len() as u32);
    for it in items {
        let obj = it.obj.map(|o| kxewf::model::handle(o) as i32).unwrap_or(-1);
        match &it.prim {
            Prim::Path { pts, closed, stroke, fill } => {
                w.u8(0);
                w.i32(obj);
                let mut flags = 0u8;
                if *closed {
                    flags |= 1;
                }
                if stroke.is_some() {
                    flags |= 2;
                }
                match fill {
                    Some(Fill::Solid(_)) => flags |= 4,
                    Some(Fill::Pattern(_)) => flags |= 8,
                    None => {}
                }
                w.u8(flags);
                w.u32(pts.len() as u32);
                for p in pts {
                    w.f(p[0]);
                    w.f(p[1]);
                }
                if let Some(s) = stroke {
                    w.f(s.width);
                    w.rgb(s.color);
                    w.u8(s.dash.len().min(255) as u8);
                    for d in s.dash.iter().take(255) {
                        w.f(*d);
                    }
                }
                match fill {
                    Some(Fill::Solid(c)) | Some(Fill::Pattern(c)) => w.rgb(*c),
                    None => {}
                }
            }
            Prim::Text { origin, w: tw, h: th, text, size, just, bold, italic, line, rotate, color, font, kern } => {
                w.u8(1);
                w.i32(obj);
                for v in [origin[0], origin[1], *tw, *th, *size, *line, *rotate] {
                    w.f(v);
                }
                w.u8(*just as i8 as u8);
                w.u8(u8::from(*bold) | (u8::from(*italic) << 1));
                w.rgb(*color);
                w.str(text);
                w.str(font);
                // letter spacing (fraction of the font size), appended at the end
                w.f(*kern);
            }
            Prim::Placeholder { rect, label } => {
                w.u8(2);
                w.i32(obj);
                for v in rect {
                    w.f(*v);
                }
                w.str(label);
            }
            Prim::Image { rect, raster } => {
                w.u8(3);
                w.i32(obj);
                for v in rect {
                    w.f(*v);
                }
                w.u32(raster.w);
                w.u32(raster.h);
                w.0.extend_from_slice(&raster.rgba);
            }
        }
    }
    w.0
}
