//! Vector PDF export (print, hand-over, preview) from drawing primitives.
//! Uses the PDF base fonts (Helvetica family, Times, Courier) with
//! WinAnsi encoding, so no font files are embedded.

use kxmodel::draw::{Color, Fill, Item, Prim, Raster, SharedRaster};
use pdf_writer::types::{LineCapStyle, LineJoinStyle};
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};

/// One page: paper width, height (points) and its primitives.
pub struct PdfPage {
    pub width: f64,
    pub height: f64,
    pub items: Vec<Item>,
}

const FONTS: [(&[u8], &str); 7] =
    [(b"F1", "Helvetica"), (b"F2", "Helvetica-Bold"), (b"F3", "Helvetica-Oblique"), (b"F4", "Helvetica-BoldOblique"), (b"F5", "Times-Roman"), (b"F6", "Courier"), (b"F7", "Symbol")];

fn font_for(font: &str, bold: bool, italic: bool) -> (&'static [u8], f32) {
    let l = font.to_ascii_lowercase();
    // (resource name, horizontal scaling %)
    if l.contains("courier") || l.contains("menlo") || l.contains("monaco") {
        return (b"F6", 100.0);
    }
    if l.contains("times") || l.contains("palatino") {
        return (b"F5", 100.0);
    }
    let scale = if l.contains("narrow") { 82.0 } else { 100.0 };
    let f: &'static [u8] = match (bold, italic) {
        (true, true) => b"F4",
        (true, false) => b"F2",
        (false, true) => b"F3",
        _ => b"F1",
    };
    (f, scale)
}

/// Zeichen ausserhalb von cp1252 mit einer lesbaren Umschreibung (Pfeile in alten Verweistexten, Vergleichszeichen,
/// griechische Formelzeichen): im PDF steht dann „->“ statt „?“.
fn spelled(c: char) -> Option<&'static str> {
    Some(match c {
        '→' | '⟶' | '➔' => "->",
        '←' | '⟵' => "<-",
        '↔' => "<->",
        '↑' => "^",
        '↓' => "v",
        '≤' => "<=",
        '≥' => ">=",
        '≠' => "!=",
        '≈' => "~",
        '−' => "-",
        'Δ' | 'δ' => "d",
        'ϑ' | 'θ' => "T",
        'φ' => "phi",
        '√' => "V",
        '∞' => "oo",
        _ => return None,
    })
}

/// Unicode -> WinAnsi (cp1252); unknown characters become '?'.
pub(crate) fn win_ansi(s: &str) -> Vec<u8> {
    let s: String = s.chars().map(|c| spelled(c).map(str::to_string).unwrap_or_else(|| c.to_string())).collect();
    s.chars()
        .map(|c| {
            let u = c as u32;
            match u {
                0x20..=0x7e | 0xa0..=0xff => u as u8,
                0x20ac => 0x80,
                0x2026 => 0x85,
                0x2013 => 0x96,
                0x2014 => 0x97,
                0x2018 => 0x91,
                0x2019 => 0x92,
                0x201a => 0x82,
                0x201e => 0x84,
                0x2020 => 0x86,
                0x2021 => 0x87,
                0x2030 => 0x89,
                0x2039 => 0x8b,
                0x203a => 0x9b,
                0x201c => 0x93,
                0x201d => 0x94,
                0x2022 => 0x95,
                0x2122 => 0x99,
                0x0152 => 0x8c,
                0x0153 => 0x9c,
                // Greek capitals used in symbols (Symbol font texts) -> look-alikes
                0x0399 => b'I',
                0x03a9 => b'O',
                _ => b'?',
            }
        })
        .collect()
}

fn rgb(c: Color) -> (f32, f32, f32) {
    (c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0)
}

/// Conservative text box in page points, including overflow beyond the authored frame.
/// Alignment, rotation and horizontal font scaling follow the PDF text matrix.
pub fn printed_text_box(prim: &Prim) -> Option<([f64; 2], [f64; 2], f64)> {
    let Prim::Text { origin, w, h, text, size, just, bold, italic, line, rotate, font, kern, .. } = prim else { return None };
    if text.trim().is_empty() || *size <= 0. || !size.is_finite() || !kern.is_finite() || !line.is_finite() || *w == 0. || *h <= 0. {
        return None;
    }
    let (_, scale) = font_for(font, *bold, *italic);
    let mut width = w.abs();
    let mut depth = *h;
    for (i, l) in text.split('\n').enumerate() {
        if l.is_empty() {
            continue;
        }
        let measure = |s: &str| kxmodel::draw::text_width_set(s, *size, *bold, *kern) * f64::from(scale) / 100.;
        width = width.max(measure(l));
        if !l.is_ascii() {
            let encoded = win_ansi(l);
            if encoded.len() > l.chars().count() {
                width = width.max(measure(&encoded.into_iter().map(char::from).collect::<String>()))
            }
        }
        depth = depth.max(*size * (1. + i as f64 * line.max(1.) * 1.15));
    }
    let dx = match just {
        1 => (w.abs() - width) * 0.5,
        2 => w.abs() - width,
        _ => 0.,
    };
    let dy = h - depth;
    let (sin, cos) = rotate.to_radians().sin_cos();
    Some(([origin[0] + dx * cos - dy * sin, origin[1] + dx * sin + dy * cos], [width, depth], *rotate))
}

fn page_content(page: &PdfPage) -> Vec<u8> {
    let mut c = Content::new();
    let mut img_no = 0;
    c.set_line_cap(LineCapStyle::RoundCap);
    c.set_line_join(LineJoinStyle::RoundJoin);
    for it in &page.items {
        match &it.prim {
            Prim::Path { pts, closed, stroke, fill } => {
                if pts.is_empty() {
                    continue;
                }
                let path = |c: &mut Content| {
                    c.move_to(pts[0][0] as f32, pts[0][1] as f32);
                    for p in &pts[1..] {
                        c.line_to(p[0] as f32, p[1] as f32);
                    }
                    if *closed {
                        c.close_path();
                    }
                };
                if let Some(f) = fill {
                    let col = match f {
                        Fill::Solid(c) => *c,
                        Fill::Pattern(_) => Color(216, 216, 216),
                    };
                    let (r, g, b) = rgb(col);
                    c.set_fill_rgb(r, g, b);
                    path(&mut c);
                    c.fill_nonzero();
                }
                if let Some(s) = stroke {
                    let (r, g, b) = rgb(s.color);
                    c.set_stroke_rgb(r, g, b);
                    c.set_line_width(s.width.max(0.1) as f32);
                    if s.dash.is_empty() {
                        c.set_dash_pattern(std::iter::empty::<f32>(), 0.0);
                    } else {
                        c.set_dash_pattern(s.dash.iter().map(|d| *d as f32), 0.0);
                    }
                    path(&mut c);
                    c.stroke();
                }
            }
            Prim::Text { origin, w, h, text, size, just, bold, italic, line, rotate, color, font, kern } => {
                let (fname, scale) = font_for(font, *bold, *italic);
                let (r, g, b) = rgb(*color);
                let th = rotate.to_radians();
                let (sn, cs) = th.sin_cos();
                let top = *h;
                c.begin_text();
                c.set_fill_rgb(r, g, b);
                c.set_font(Name(fname), *size as f32);
                c.set_horizontal_scaling(scale);
                // EWF `tkern`: Abstand je Zeichen als Bruchteil der Schriftgrösse
                c.set_char_spacing((*kern * *size) as f32);
                for (i, l) in text.split('\n').enumerate() {
                    if l.is_empty() {
                        continue;
                    }
                    let tw = kxmodel::draw::text_width_set(l, *size, *bold, *kern) * scale as f64 / 100.0;
                    let dx = match just {
                        1 => (w.abs() - tw) / 2.0,
                        2 => w.abs() - tw,
                        _ => 0.0,
                    };
                    let dy = top - size * 0.8 - i as f64 * size * line.max(1.0) * 1.15;
                    let x = origin[0] + dx * cs - dy * sn;
                    let y = origin[1] + dx * sn + dy * cs;
                    c.set_text_matrix([cs as f32, sn as f32, -sn as f32, cs as f32, x as f32, y as f32]);
                    c.show(Str(&win_ansi(l)));
                }
                c.end_text();
            }
            Prim::Image { rect, .. } => {
                img_no += 1;
                c.save_state();
                c.transform([rect[2] as f32, 0.0, 0.0, rect[3] as f32, rect[0] as f32, rect[1] as f32]);
                c.x_object(Name(format!("Im{img_no}").as_bytes()));
                c.restore_state();
            }
            Prim::Placeholder { rect, .. } => {
                c.set_stroke_rgb(0.6, 0.6, 0.6);
                c.set_line_width(0.5);
                c.set_dash_pattern([4.0f32, 3.0], 0.0);
                c.rect(rect[0] as f32, rect[1] as f32, rect[2] as f32, rect[3] as f32);
                c.stroke();
            }
        }
    }
    c.finish()
}

/// Builds a PDF with one page per entry.
pub fn to_pdf(pages: &[PdfPage]) -> Vec<u8> {
    to_pdf_linked(pages, &[])
}

/// A clickable area of a PDF page: `rect` (x0, y0, x1, y1, y up) jumps to
/// page `page` (index into the pages) at point `at`, or opens the web
/// address `uri` (then `page`/`at` are not used).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PdfLink {
    pub rect: [f64; 4],
    pub page: usize,
    pub at: [f64; 2],
    pub uri: Option<String>,
}

/// Like [`to_pdf`]; `links[i]` are the clickable references of page `i`
/// (cross references to other sheets).
pub fn to_pdf_linked(pages: &[PdfPage], links: &[Vec<PdfLink>]) -> Vec<u8> {
    let mut pdf = Pdf::new();
    let catalog = Ref::new(1);
    let tree = Ref::new(2);
    let font_base = 3;
    let mut next = font_base + FONTS.len() as i32;
    let mut page_ids = Vec::new();
    let mut content_ids = Vec::new();
    // per page: (image ref, mask ref, raster); the same picture (the logo
    // on every page) is embedded once and shared by all pages
    let mut images: Vec<Vec<(Ref, Ref, SharedRaster)>> = Vec::new();
    let mut unique: Vec<(Ref, Ref, SharedRaster, u64)> = Vec::new();
    let key = |r: &Raster| {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (r.w, r.h, &r.rgba).hash(&mut h);
        Hasher::finish(&h)
    };
    for pg in pages {
        page_ids.push(Ref::new(next));
        content_ids.push(Ref::new(next + 1));
        next += 2;
        let mut v = Vec::new();
        for it in &pg.items {
            if let Prim::Image { raster, .. } = &it.prim {
                let found = unique.iter().find(|u| std::sync::Arc::ptr_eq(&u.2, raster)).map(|u| (u.0, u.1)).or_else(|| {
                    let k = key(raster);
                    unique.iter().find(|u| u.3 == k && u.2.w == raster.w && u.2.h == raster.h && u.2.rgba == raster.rgba).map(|u| (u.0, u.1))
                });
                let (r, m) = match found {
                    Some(rm) => rm,
                    None => {
                        let rm = (Ref::new(next), Ref::new(next + 1));
                        next += 2;
                        unique.push((rm.0, rm.1, raster.clone(), key(raster)));
                        rm
                    }
                };
                v.push((r, m, raster.clone()));
            }
        }
        images.push(v);
    }
    // link annotations get their numbers after everything else
    let mut annot_ids: Vec<Vec<(Ref, &PdfLink)>> = Vec::new();
    for i in 0..pages.len() {
        let mut v = Vec::new();
        for l in links.get(i).map(|v| v.as_slice()).unwrap_or(&[]) {
            if l.uri.is_some() || l.page < pages.len() {
                v.push((Ref::new(next), l));
                next += 1;
            }
        }
        annot_ids.push(v);
    }
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree).kids(page_ids.iter().copied()).count(pages.len() as i32);
    for (i, (_, base)) in FONTS.iter().enumerate() {
        pdf.type1_font(Ref::new(font_base + i as i32)).base_font(Name(base.as_bytes())).encoding_predefined(Name(b"WinAnsiEncoding"));
    }
    for (i, pg) in pages.iter().enumerate() {
        let mut page = pdf.page(page_ids[i]);
        page.media_box(Rect::new(0.0, 0.0, pg.width as f32, pg.height as f32));
        page.parent(tree);
        page.contents(content_ids[i]);
        if !annot_ids[i].is_empty() {
            page.annotations(annot_ids[i].iter().map(|(r, _)| *r));
        }
        {
            let mut res = page.resources();
            let mut fonts = res.fonts();
            for (k, (name, _)) in FONTS.iter().enumerate() {
                fonts.pair(Name(name), Ref::new(font_base + k as i32));
            }
            fonts.finish();
            if !images[i].is_empty() {
                let mut xo = res.x_objects();
                for (k, (r, _, _)) in images[i].iter().enumerate() {
                    xo.pair(Name(format!("Im{}", k + 1).as_bytes()), *r);
                }
                xo.finish();
            }
        }
        page.finish();
        // compressed: a schema page is ~50 KB of drawing operators, ~8 KB packed
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(&page_content(pg), 1);
        pdf.stream(content_ids[i], &packed).filter(pdf_writer::Filter::FlateDecode);
        for (r, l) in &annot_ids[i] {
            let mut a = pdf.annotation(*r);
            a.subtype(pdf_writer::types::AnnotationType::Link);
            a.rect(Rect::new(l.rect[0] as f32, l.rect[1] as f32, l.rect[2] as f32, l.rect[3] as f32));
            a.border(0.0, 0.0, 0.0, None);
            match &l.uri {
                Some(u) => {
                    a.action().action_type(pdf_writer::types::ActionType::Uri).uri(pdf_writer::Str(u.as_bytes()));
                }
                None => {
                    let th = pages[l.page].height as f32;
                    a.action().action_type(pdf_writer::types::ActionType::GoTo).destination().page(page_ids[l.page]).xyz((l.at[0] as f32 - 150.0).max(0.0), (l.at[1] as f32 + 120.0).min(th), None);
                }
            }
        }
    }
    for (r, m, raster, _) in &unique {
        {
            let rgb: Vec<u8> = raster.rgba.chunks(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
            let alpha: Vec<u8> = raster.rgba.chunks(4).map(|c| c[3]).collect();
            let rz = miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6);
            let mut x = pdf.image_xobject(*r, &rz);
            x.filter(pdf_writer::Filter::FlateDecode);
            x.width(raster.w as i32);
            x.height(raster.h as i32);
            x.bits_per_component(8);
            x.s_mask(*m);
            x.color_space().device_rgb();
            x.finish();
            let az = miniz_oxide::deflate::compress_to_vec_zlib(&alpha, 6);
            let mut x = pdf.image_xobject(*m, &az);
            x.filter(pdf_writer::Filter::FlateDecode);
            x.width(raster.w as i32);
            x.height(raster.h as i32);
            x.bits_per_component(8);
            x.color_space().device_gray();
            x.finish();
        }
    }
    pdf.finish()
}

/// For tests of other crates' output: the byte mapping of a text.
#[doc(hidden)]
pub fn win_ansi_for_test(s: &str) -> Vec<u8> {
    win_ansi(s)
}

#[cfg(test)]
mod spell_tests {
    use super::win_ansi;

    /// Verweistexte und Formelzeichen erscheinen im PDF lesbar, nie als „?“.
    #[test]
    fn arrows_and_signs_are_spelled_not_questioned() {
        assert_eq!(win_ansi("→ 12.3"), b"-> 12.3".to_vec());
        assert_eq!(win_ansi("ϑ ≥ 5 °C"), b"T >= 5 \xb0C".to_vec());
        assert_eq!(win_ansi("/12.3 äöü"), b"/12.3 \xe4\xf6\xfc".to_vec());
    }
}

#[test]
fn issued_reference_matches_rotated_text_on_the_page() {
    let item = Item {
        obj: None,
        prim: Prim::Text {
            origin: [25., 30.],
            w: 8.,
            h: 10.,
            text: "-> 107.2".into(),
            size: 10.,
            just: 0,
            bold: false,
            italic: false,
            line: 1.,
            rotate: 90.,
            color: Color(0, 0, 0),
            font: "Arial Narrow".into(),
            kern: 0.,
        },
    };
    let (origin, size, rotation) = printed_text_box(&item.prim).unwrap();
    assert_eq!((origin, rotation), ([25., 30.], 90.));
    assert!(size[0] > 8.);
    let bytes = to_pdf(&[PdfPage { width: 100., height: 120., items: vec![item] }]);
    let start = bytes.windows(7).position(|b| b == b"stream\n").unwrap() + 7;
    let commands = String::from_utf8(miniz_oxide::inflate::decompress_to_vec_zlib(&bytes[start..]).unwrap()).unwrap();
    for token in ["/F1 10 Tf", "82 Tz", "23 30 Tm", "(-> 107.2) Tj"] {
        assert!(commands.contains(token), "{commands}")
    }
}
