//! Turns documents into simple drawing primitives (polylines and texts)
//! in page coordinates (points, y up). GUI independent.

use crate::doc::{Doc, Obj};
use crate::num::parse_nums;
use crate::raw::{Line, Record};
use crate::style::{Attr, Style};
use crate::text;

pub type P = [f64; 2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub u8, pub u8, pub u8);

impl Color {
    pub const BLACK: Color = Color(0, 0, 0);
    pub const WHITE: Color = Color(255, 255, 255);

    /// `0`, `&00RRGGBB`
    pub fn parse(s: &str) -> Color {
        let s = s.trim();
        if let Some(h) = s.strip_prefix('&') {
            if h.len() >= 6 {
                let h = &h[h.len() - 6..];
                let v = u32::from_str_radix(h, 16).unwrap_or(0);
                return Color((v >> 16) as u8, (v >> 8) as u8, v as u8);
            }
        }
        Color::BLACK
    }
}

#[derive(Clone, Debug)]
pub struct Stroke {
    pub width: f64,
    pub color: Color,
    /// dash, gap, dash, gap ... (empty = solid)
    pub dash: Vec<f64>,
}

#[derive(Clone, Debug)]
pub enum Fill {
    Solid(Color),
    /// hatch / pattern: drawn as a light tint
    Pattern(Color),
}

#[derive(Clone, Debug)]
pub enum Prim {
    Path { pts: Vec<P>, closed: bool, stroke: Option<Stroke>, fill: Option<Fill> },
    Text {
        /// bottom left of the text box (before rotation)
        origin: P,
        w: f64,
        h: f64,
        text: String,
        size: f64,
        just: i32,
        bold: bool,
        italic: bool,
        line: f64,
        /// degrees, counter clockwise around `origin`
        rotate: f64,
        color: Color,
        font: String,
        /// Zeichenabstand als Bruchteil der Schriftgrösse (EWF `tkern`, negativ = enger)
        kern: f64,
    },
    /// Unsupported content (embedded PDF images, lists): outline + label
    Placeholder { rect: [f64; 4], label: String },
    /// Raster picture (decoded from a kloxy.ai picture PDF) filling `rect`
    Image { rect: [f64; 4], raster: crate::image::SharedRaster },
}

#[derive(Clone, Debug)]
pub struct Item {
    pub prim: Prim,
    /// Index of the owning object in `Doc::objects` (None for form/extension graphics).
    pub obj: Option<usize>,
}

fn dash_of(lkind: &str) -> Vec<f64> {
    if lkind.trim() == "0" {
        return vec![];
    }
    let v: Vec<f64> = lkind.split('_').filter_map(|s| s.trim().parse().ok()).collect();
    if v.len() >= 2 && v.iter().all(|x| *x > 0.0) {
        v
    } else {
        vec![]
    }
}

fn stroke_of(st: &Style) -> Stroke {
    let w = st.lsize();
    Stroke {
        width: if w <= 0.0 { 0.25 } else { w },
        color: st.get(Attr::Lcolor).map(Color::parse).unwrap_or(Color::BLACK),
        dash: dash_of(st.lkind()),
    }
}

/// Umriss einer Fläche (Rechteck, Oval, Bogen, Vieleck): `lsize 0` heisst in EWF „ohne Linie“.
fn stroke_shape(st: &Style) -> Option<Stroke> {
    (st.num(Attr::Lsize) != Some(0.0)).then(|| stroke_of(st))
}

fn fill_of(st: &Style) -> Option<Fill> {
    let fc = st.get(Attr::Fcolor).map(Color::parse).unwrap_or(Color::BLACK);
    match st.get(Attr::Fkind).map(|s| s.trim()) {
        None | Some("0") => None,
        Some("1") | Some("F") => Some(Fill::Solid(fc)),
        Some("8") | Some("Fwh") => Some(Fill::Solid(Color::WHITE)),
        // `F_75`: Füllfarbe mit 25 % Deckung, also auf Weiss 75 % hell (gemessen an EWF PDF-Ausgabe)
        Some(k) if k.starts_with("F_") => match k[2..].parse::<f64>() {
            Ok(light) => {
                let l = (light / 100.0).clamp(0.0, 1.0);
                let mix = |c: u8| (c as f64 * (1.0 - l) + 255.0 * l).round() as u8;
                Some(Fill::Solid(Color(mix(fc.0), mix(fc.1), mix(fc.2))))
            }
            Err(_) => Some(Fill::Pattern(fc)),
        },
        Some(_) => Some(Fill::Pattern(fc)),
    }
}

pub(crate) fn rect_pts(x: f64, y: f64, w: f64, h: f64) -> Vec<P> {
    vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}

fn ellipse_pts(x: f64, y: f64, w: f64, h: f64) -> Vec<P> {
    let (cx, cy, rx, ry) = (x + w / 2.0, y + h / 2.0, w.abs() / 2.0, h.abs() / 2.0);
    let n = ((rx.max(ry) * 1.5) as usize).clamp(16, 96);
    (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            [cx + rx * a.cos(), cy + ry * a.sin()]
        })
        .collect()
}

/// QuickDraw arc convention: 0° = 12 o'clock, positive = clockwise.
fn arc_pts(x: f64, y: f64, w: f64, h: f64, start: f64, sweep: f64) -> Vec<P> {
    let (cx, cy, rx, ry) = (x + w / 2.0, y + h / 2.0, w.abs() / 2.0, h.abs() / 2.0);
    let n = ((sweep.abs() / 6.0) as usize).clamp(4, 90);
    (0..=n)
        .map(|i| {
            let deg = start + sweep * i as f64 / n as f64;
            let a = deg.to_radians();
            [cx + rx * a.sin(), cy + ry * a.cos()]
        })
        .collect()
}

fn rrect_pts(x: f64, y: f64, w: f64, h: f64, r: f64) -> Vec<P> {
    let (x0, x1) = (x.min(x + w), x.max(x + w));
    let (y0, y1) = (y.min(y + h), y.max(y + h));
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    let mut out = Vec::new();
    let corners = [(x1 - r, y0 + r, 270.0), (x1 - r, y1 - r, 0.0), (x0 + r, y1 - r, 90.0), (x0 + r, y0 + r, 180.0)];
    for (cx, cy, a0) in corners {
        for i in 0..=6 {
            let a = (a0 + 90.0 * i as f64 / 6.0).to_radians();
            out.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    out
}

fn bezier_pts(pts: &[P]) -> Vec<P> {
    if pts.len() < 4 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    let mut i = 0;
    while i + 3 < pts.len() {
        let (p0, p1, p2, p3) = (pts[i], pts[i + 1], pts[i + 2], pts[i + 3]);
        for k in 1..=8 {
            let t = k as f64 / 8.0;
            let u = 1.0 - t;
            let b = |a: f64, b: f64, c: f64, d: f64| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
            out.push([b(p0[0], p1[0], p2[0], p3[0]), b(p0[1], p1[1], p2[1], p3[1])]);
        }
        i += 3;
    }
    out
}

/// Closed quadratic spline through midpoints (TrueType style).
fn qpath_pts(pts: &[P]) -> Vec<P> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mid = |a: P, b: P| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let mut out = Vec::new();
    for i in 0..n {
        let (a, c, b) = (mid(pts[i], pts[(i + 1) % n]), pts[(i + 1) % n], mid(pts[(i + 1) % n], pts[(i + 2) % n]));
        for k in 0..6 {
            let t = k as f64 / 6.0;
            let u = 1.0 - t;
            out.push([u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1]]);
        }
    }
    out
}

/// Approximate Helvetica advance width (em units).
fn char_em(c: char) -> f64 {
    match c {
        ' ' | 'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' | 'I' => 0.278,
        'f' | 't' | 'r' | '(' | ')' | '-' | '/' | '[' | ']' => 0.333,
        'W' => 0.944,
        'k' | 'v' | 'x' | 'y' | 'z' | 'c' | 's' => 0.5,
        'm' | 'M' | 'w' => 0.833,
        c if c.is_ascii_uppercase() => 0.667,
        _ => 0.556,
    }
}

/// Grosszügig geschätzte Breite (für die Grösse neuer Textfelder: lieber etwas zu breit).
pub fn text_width(s: &str, size: f64) -> f64 {
    s.chars().map(char_em).sum::<f64>() * size
}

/// Helvetica-Breiten (AFM, Tausendstel der Schriftgrösse) für die Zeichen 32 bis 126.
const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, //
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, //
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const HELV_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, //
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, //
    333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// Echte Helvetica-Breite eines Zeichens (em). Umlaute und Akzente wie ihr Grundbuchstabe.
fn helv_em(c: char, bold: bool) -> f64 {
    let base = match c {
        'ä' | 'à' | 'á' | 'â' | 'å' => 'a',
        'Ä' | 'À' | 'Á' | 'Â' | 'Å' => 'A',
        'ö' | 'ò' | 'ó' | 'ô' => 'o',
        'Ö' | 'Ò' | 'Ó' | 'Ô' => 'O',
        'ü' | 'ù' | 'ú' | 'û' => 'u',
        'Ü' | 'Ù' | 'Ú' | 'Û' => 'U',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'É' | 'È' | 'Ê' => 'E',
        'ç' => 'c',
        'î' | 'ï' | 'í' | 'ì' => 'i',
        'ñ' => 'n',
        '–' | '‘' | '’' | '‚' => '-',
        c => c,
    };
    let em = match base {
        'ß' => 611,
        '°' => 400,
        '±' | '×' => 584,
        '²' | '³' => 333,
        '…' | '—' => 1000,
        '€' => 556,
        '„' | '“' | '”' => if bold { 500 } else { 333 },
        c if (' '..='~').contains(&c) => (if bold { HELV_BOLD } else { HELV })[c as usize - 32],
        _ => 556,
    };
    em as f64 / 1000.0
}

/// Breite, wie Helvetica sie wirklich setzt, mit Zeichenabstand `kern` (Bruchteil der Schriftgrösse je Zeichen).
/// Entscheidet, ob ein Text in sein Feld passt, und richtet ihn aus.
pub fn text_width_set(s: &str, size: f64, bold: bool, kern: f64) -> f64 {
    let n = s.chars().count() as f64;
    s.chars().map(|c| helv_em(c, bold)).sum::<f64>() * size + kern * size * (n - 1.0).max(0.0)
}

/// Word wrap like EWF: lines longer than the box width break at spaces.
pub fn wrap_text(s: &str, size: f64, width: f64) -> String {
    wrap_text_set(s, size, width, false, 0.0)
}

/// Wie [`wrap_text`], mit Schriftschnitt und Zeichenabstand `kern`.
pub fn wrap_text_set(s: &str, size: f64, width: f64, bold: bool, kern: f64) -> String {
    if width <= 0.0 {
        return s.to_string();
    }
    let text_width = |t: &str, size: f64| text_width_set(t, size, bold, kern);
    let limit = width + 0.5;
    let mut out = Vec::new();
    for para in s.split('\n') {
        if text_width(para, size) <= limit || !para.trim().contains(' ') {
            out.push(para.to_string());
            continue;
        }
        let mut cur = String::new();
        for (wi, word) in para.split(' ').enumerate() {
            // leading spaces count for the width (EWF measures them)
            let cand = if wi == 0 { word.to_string() } else { format!("{cur} {word}") };
            if !cur.trim().is_empty() && text_width(&cand, size) > limit {
                out.push(cur);
                cur = word.to_string();
            } else {
                cur = cand;
            }
        }
        out.push(cur);
    }
    out.join("\n")
}

/// Rotated texts: the rotated box is anchored with its lower left corner
/// at the rect origin (verified against EWF's PDF output).
fn rotated_origin(x: f64, y: f64, w: f64, h: f64, deg: f64) -> P {
    if deg == 0.0 {
        return [x, y];
    }
    let (s, c) = deg.to_radians().sin_cos();
    let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    let (mut mx, mut my) = (f64::MAX, f64::MAX);
    for p in corners {
        mx = mx.min(p[0] * c - p[1] * s);
        my = my.min(p[0] * s + p[1] * c);
    }
    [x - mx, y - my]
}

/// Screen hint for an empty field (what belongs there): grey and italic at the field's place. Never part of
/// [`doc_items`] (the hints are not printed and not exported).
pub fn hint_prim(o: &Obj, label: &str) -> Option<Prim> {
    let mut rect = o.nums("rect").filter(|r| r.len() >= 4)?;
    // an empty field may have been shrunk to nothing: give the hint room (the justified edge stays)
    let need = label.chars().count() as f64 * o.style.tsize() * 0.55;
    if rect[2].abs() < need {
        let grow = need - rect[2].abs();
        match o.style.tjust() {
            2 => rect[0] -= grow,
            1 => rect[0] -= grow / 2.0,
            _ => {}
        }
        rect[2] = need;
    }
    let mut p = text_prim(&o.style, &rect, label.to_string());
    if let Prim::Text { italic, color, .. } = &mut p {
        *italic = true;
        *color = Color(150, 150, 150);
    }
    Some(p)
}

fn text_prim(st: &Style, rect: &[f64], s: String) -> Prim {
    let face = st.tface();
    let w = rect.get(2).copied().unwrap_or(0.0);
    let h = rect.get(3).copied().unwrap_or(st.tsize());
    let rot = st.rotate();
    Prim::Text {
        origin: rotated_origin(rect[0], rect[1], w.abs(), h.abs(), rot),
        w,
        h,
        text: wrap_text_set(&s, st.tsize(), w.abs(), face & 1 != 0, st.tkern()),
        size: st.tsize(),
        // Rotated texts are drawn with mirrored justification (left <-> right),
        // checked against EWF's PDF output (terminal labels).
        just: if rot != 0.0 { 2 - st.tjust().clamp(0, 2) } else { st.tjust() },
        bold: face & 1 != 0,
        italic: face & 2 != 0,
        line: st.tline(),
        rotate: st.rotate(),
        color: st.get(Attr::Tcolor).map(Color::parse).unwrap_or(Color::BLACK),
        font: st.get(Attr::Tfont).unwrap_or("Helvetica").to_string(),
        kern: st.tkern(),
    }
}

fn payload_text(l: &Line) -> String {
    l.payload.as_ref().map(|p| text::payload_to_display(&text::decode(p))).unwrap_or_default()
}

/// Draws an Ext / GRAPHIC drawing stream with origin `at`.
pub fn stream_prims(rec_lines: &[Line], at: P, out: &mut Vec<Prim>) {
    let mut st = Style::default();
    st.set(Attr::Lkind, "0");
    st.set(Attr::Tjust, "0");
    st.set(Attr::Tface, "0");
    let mut started = false;
    let mut rect: Vec<f64> = vec![0.0; 4];
    let mut radius = 0.0;
    // Art des nächsten Bilds (`type png|jpg|pdf`), gilt für die folgende Zeile `Pict N`
    let mut pict_kind = String::new();
    let off = |p: P| [p[0] + at[0], p[1] + at[1]];
    let mut i = 0;
    let lines = rec_lines;
    while i < lines.len() {
        let l = &lines[i];
        i += 1;
        let k = l.key();
        if k == b"stream" {
            started = true;
            continue;
        }
        if !started {
            continue;
        }
        let v = parse_nums(l.value());
        if let Some(a) = Attr::from_key(k) {
            st.set(a, &l.value_str());
            continue;
        }
        match k {
            b"rect" => rect = v,
            b"radius" => radius = v.first().copied().unwrap_or(0.0),
            b"type" => pict_kind = l.value_str().trim().to_string(),
            b"Pict" if rect.len() >= 4 => {
                // Bild im Symbol (Logo, Adressblock, Gerätefoto): füllt `rect`
                let r = [rect[0] + at[0], rect[1] + at[1], rect[2], rect[3]];
                match l.payload.as_deref().and_then(|p| crate::image::picture(&pict_kind, p, r[2], r[3])) {
                    Some(raster) => out.push(Prim::Image { rect: r, raster }),
                    None => out.push(Prim::Placeholder { rect: r, label: "Bild".into() }),
                }
            }
            b"Line" if v.len() >= 4 => out.push(Prim::Path {
                pts: vec![off([v[0], v[1]]), off([v[2], v[3]])],
                closed: false,
                stroke: Some(stroke_of(&st)),
                fill: None,
            }),
            b"Rect" if v.len() >= 4 => out.push(Prim::Path {
                pts: rect_pts(v[0], v[1], v[2], v[3]).into_iter().map(off).collect(),
                closed: true,
                stroke: stroke_shape(&st),
                fill: fill_of(&st),
            }),
            b"RRect" if v.len() >= 4 => out.push(Prim::Path {
                pts: rrect_pts(v[0], v[1], v[2], v[3], radius).into_iter().map(off).collect(),
                closed: true,
                stroke: stroke_shape(&st),
                fill: fill_of(&st),
            }),
            b"Oval" if v.len() >= 4 => out.push(Prim::Path {
                pts: ellipse_pts(v[0], v[1], v[2], v[3]).into_iter().map(off).collect(),
                closed: true,
                stroke: stroke_shape(&st),
                fill: fill_of(&st),
            }),
            b"Arc" if v.len() >= 6 => out.push(Prim::Path {
                pts: arc_pts(v[0], v[1], v[2], v[3], v[4], v[5]).into_iter().map(off).collect(),
                closed: false,
                stroke: stroke_shape(&st),
                fill: None,
            }),
            b"Point" if v.len() >= 2 => {
                let r = point_radius(&st);
                out.push(Prim::Path {
                    pts: ellipse_pts(v[0] - r, v[1] - r, 2.0 * r, 2.0 * r).into_iter().map(off).collect(),
                    closed: true,
                    stroke: None,
                    fill: Some(Fill::Solid(Color::BLACK)),
                })
            }
            b"Poly" | b"CPath" | b"QPath" => {
                let mut pts = Vec::new();
                while i < lines.len() && lines[i].key() == b"pt" {
                    let p = parse_nums(lines[i].value());
                    if p.len() >= 2 {
                        pts.push([p[0], p[1]]);
                    }
                    i += 1;
                }
                if i < lines.len() && lines[i].is("end") {
                    i += 1;
                }
                let closed_flag = pts.len() > 2 && pts.first() == pts.last();
                let pts = match k {
                    b"CPath" => bezier_pts(&pts),
                    b"QPath" => qpath_pts(&pts),
                    _ => pts,
                };
                let fill = fill_of(&st);
                out.push(Prim::Path {
                    pts: pts.into_iter().map(off).collect(),
                    closed: closed_flag || k == b"QPath" || fill.is_some(),
                    stroke: stroke_shape(&st),
                    fill,
                });
            }
            b"Text" => {
                let s = payload_text(l);
                let r = [rect.first().copied().unwrap_or(0.0) + at[0], rect.get(1).copied().unwrap_or(0.0) + at[1], rect.get(2).copied().unwrap_or(0.0), rect.get(3).copied().unwrap_or(st.tsize())];
                out.push(text_prim(&st, &r, s));
            }
            b"Comp" => {
                if rect.len() >= 4 {
                    out.push(Prim::Path {
                        pts: rect_pts(rect[0], rect[1], rect[2], rect[3]).into_iter().map(off).collect(),
                        closed: true,
                        stroke: Some(Stroke { width: 0.5, color: Color(120, 120, 120), dash: vec![] }),
                        fill: None,
                    });
                }
            }
            _ => {}
        }
    }
}

fn point_radius(st: &Style) -> f64 {
    let w = st.lsize();
    (w * 0.75).max(2.0)
}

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

impl LogoResolver for Vec<Record> {
    fn logo(&self, sign: &str) -> Option<&Record> {
        self.iter().find(|r| r.get_str("symbol").as_deref() == Some(sign))
    }
}

/// Draws one object of a document.
pub fn object_prims(doc: &Doc, o: &Obj, logos: &dyn LogoResolver, out: &mut Vec<Prim>) {
    object_prims_with(doc, o, logos, &(), out)
}

/// Like [`object_prims`]; list objects get their cell texts from `lists`.
pub fn object_prims_with(doc: &Doc, o: &Obj, logos: &dyn LogoResolver, lists: &dyn crate::lists::ListSource, out: &mut Vec<Prim>) {
    let kind = o.kind();
    let base = crate::style::base_kind(&kind).to_string();
    let st = &o.style;
    let rect = o.nums("rect").unwrap_or_default();
    match base.as_str() {
        "Line" => {
            if let Some(v) = o.nums("line") {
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
                _ => rrect_pts(rect[0], rect[1], rect[2], rect[3], o.nums("radius").and_then(|v| v.first().copied()).unwrap_or(0.0)),
            };
            out.push(Prim::Path { pts, closed: true, stroke: stroke_shape(st), fill: fill_of(st) });
        }
        "Arc" if rect.len() >= 4 => {
            let ang = o.nums("ang").and_then(|v| v.first().copied()).unwrap_or(0.0);
            let arc = o.nums("arc").and_then(|v| v.first().copied()).unwrap_or(90.0);
            out.push(Prim::Path { pts: arc_pts(rect[0], rect[1], rect[2], rect[3], ang, arc), closed: false, stroke: stroke_shape(st), fill: None });
        }
        "Poly" => {
            let pts: Vec<P> = o.rec.get_all("pt").map(|l| parse_nums(l.value())).filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]).collect();
            let closed = pts.len() > 2 && pts.first() == pts.last();
            let fill = fill_of(st);
            out.push(Prim::Path { closed: closed || fill.is_some(), pts, stroke: stroke_shape(st), fill });
        }
        "Point" => {
            if let Some(v) = o.nums("pt") {
                if v.len() >= 2 {
                    let r = point_radius(st);
                    out.push(Prim::Path { pts: ellipse_pts(v[0] - r, v[1] - r, 2.0 * r, 2.0 * r), closed: true, stroke: None, fill: Some(Fill::Solid(Color::BLACK)) });
                }
            }
        }
        "Symb" | "Pict" => {
            let ext = o.int("ext").and_then(|n| doc.ext(n));
            let pt = o.nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]);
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
            let sign = o.get("sign").unwrap_or_default();
            if let Some(e) = logos.logo(sign.trim()) {
                if let Some(f) = frame_of(e) {
                    let cx = rect[0] + rect[2] / 2.0 - (f[0] + f[2] / 2.0);
                    let cy = rect[1] + rect[3] / 2.0 - (f[1] + f[3] / 2.0);
                    stream_prims(&e.lines, [cx, cy], out);
                }
            }
        }
        "List" if rect.len() >= 4 => list_prims(o, lists, out),
        "Work" if rect.len() >= 4 => {
            match crate::cabview::work_prims(o, lists) {
                Some(v) => out.extend(v),
                None => out.push(Prim::Placeholder { rect: [rect[0], rect[1], rect[2], rect[3]], label: "Schaltschrank-Ansicht".into() }),
            }
        }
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
    let (dx, dy) = (v[2] - v[0], v[3] - v[1]);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-6 {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let (l, w) = (8.0, 3.0);
    let tip = [v[2], v[3]];
    let base = [tip[0] - ux * l, tip[1] - uy * l];
    out.push(Prim::Path {
        pts: vec![tip, [base[0] - uy * w, base[1] + ux * w], [base[0] + uy * w, base[1] - ux * w]],
        closed: true,
        stroke: Some(stroke_of(st)),
        fill: Some(Fill::Solid(Color::BLACK)),
    });
}

/// Preview of a library symbol (drawing + texts) at `at`.
pub fn symbol_prims(sym: &crate::library::SymbolFile, at: P) -> Vec<Prim> {
    let mut out = Vec::new();
    stream_prims(&sym.graphic, at, &mut out);
    let mut st = Style::initial();
    for r in &sym.objects {
        let k = r.head_value();
        crate::style::apply(r, &k, &mut st);
        let rect = r.get("rect").map(|l| parse_nums(l.value())).unwrap_or_default();
        if rect.len() < 4 {
            continue;
        }
        let t = match r.get("text").and_then(|l| l.payload.as_ref()) {
            Some(p) => text::payload_to_display(&text::decode(p)),
            None if k == "sKen" => "-?".to_string(),
            None => continue,
        };
        out.push(text_prim(&st, &[rect[0] + at[0], rect[1] + at[1], rect[2], rect[3]], t));
    }
    out
}

/// Like [`symbol_prims`], with the symbol turned and mirrored by `ops` (see `session::ops_of`) around the insertion point: the
/// picture a symbol will have after it is placed and rotated (ghost image of placing).
pub fn symbol_prims_ops(sym: &crate::library::SymbolFile, at: P, ops: &[crate::session::Transform]) -> Vec<Prim> {
    if ops.is_empty() {
        return symbol_prims(sym, at);
    }
    let mut out = Vec::new();
    stream_prims(&crate::session::graphic_ops(&sym.graphic, ops), at, &mut out);
    let mut st = Style::initial();
    for r in &sym.objects {
        let k = r.head_value();
        crate::style::apply(r, &k, &mut st);
        let rect = r.get("rect").map(|l| parse_nums(l.value())).unwrap_or_default();
        if rect.len() < 4 {
            continue;
        }
        let t = match r.get("text").and_then(|l| l.payload.as_ref()) {
            Some(p) => text::payload_to_display(&text::decode(p)),
            None if k == "sKen" => "-?".to_string(),
            None => continue,
        };
        let b = crate::session::box_centre_ops(ops, &rect);
        out.push(text_prim(&st, &[b[0] + at[0], b[1] + at[1], b[2], b[3]], t));
    }
    out
}

/// All primitives of a document, tagged with their object index.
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
    for pass in [true, false] {
        for (i, o) in doc.objects.iter().enumerate() {
            if crate::session::nets::is_wire(o) != pass {
                continue;
            }
            let mut v = Vec::new();
            object_prims_with(doc, o, logos, lists, &mut v);
            items.extend(v.into_iter().map(|p| Item { prim: p, obj: Some(i) }));
        }
    }
    items
}

/// Draws a EWF list (`Obj List`): frame, header with column titles,
/// column/row lines (kind suffixes `box`, `col`, `row`) and cell texts from
/// `lists`. Rotated lists (`rotate 90`) turn counter clockwise around the
/// upper left corner of their rect (measured on EWF's PDF output).
fn list_prims(o: &Obj, lists: &dyn crate::lists::ListSource, out: &mut Vec<Prim>) {
    let num = |k: &str| o.nums(k).and_then(|v| v.first().copied());
    let Some(r) = o.nums("rect").filter(|v| v.len() >= 4) else { return };
    let kind = o.get("kind").unwrap_or_default().trim().to_string();
    let header = num("header").unwrap_or(40.0);
    let height = num("height").unwrap_or(16.0);
    let count = num("count").unwrap_or(0.0).max(0.0) as usize;
    let parts: Vec<&str> = kind.split('_').collect();
    let (boxed, col_lines, row_lines) = (parts.contains(&"box"), parts.contains(&"col"), parts.contains(&"row"));

    struct Col {
        name: String,
        width: f64,
        cell: Style,
        title: Style,
        text: String,
    }
    // rows and columns; styles are sticky through the column blocks:
    // cell style = state at `title`, title style = state at `end`
    let mut rows: Vec<i64> = Vec::new();
    let mut cols: Vec<Col> = Vec::new();
    let mut st = o.style.clone();
    let mut in_rows = false;
    let mut cur: Option<Col> = None;
    let mut in_title = false;
    for l in &o.rec.lines {
        let k = l.key();
        if in_rows {
            match k {
                b"row" => rows.push(l.value_str().trim().parse().unwrap_or(0)),
                b"end" => in_rows = false,
                _ => {}
            }
            continue;
        }
        if cur.is_some() {
            match k {
                b"width" => cur.as_mut().unwrap().width = parse_nums(l.value()).first().copied().unwrap_or(0.0),
                b"title" => {
                    cur.as_mut().unwrap().cell = st.clone();
                    in_title = true;
                }
                b"text" => cur.as_mut().unwrap().text = payload_text(l),
                b"end" => {
                    let mut c = cur.take().unwrap();
                    c.title = st.clone();
                    if !in_title {
                        c.cell = st.clone();
                    }
                    cols.push(c);
                    in_title = false;
                }
                _ => {
                    if let Some(a) = Attr::from_key(k) {
                        st.set(a, &l.value_str());
                    }
                }
            }
            continue;
        }
        match k {
            b"row" => {
                rows.push(l.value_str().trim().parse().unwrap_or(0));
                in_rows = true;
            }
            b"column" => cur = Some(Col { name: l.value_str().trim().to_string(), width: 0.0, cell: st.clone(), title: st.clone(), text: String::new() }),
            _ => {}
        }
    }

    // unrotated frame: x0..x0+w, top = y0+h, header at the top, rows below
    let (x0, y0, w, h) = (r[0], r[1], r[2], r[3]);
    let top = y0 + h;
    let rot = o.style.rotate();
    let (sn, cs) = rot.to_radians().sin_cos();
    let piv = [x0, top];
    let tf = move |p: P| -> P {
        if rot == 0.0 {
            return p;
        }
        let (dx, dy) = (p[0] - piv[0], p[1] - piv[1]);
        [piv[0] + dx * cs - dy * sn, piv[1] + dx * sn + dy * cs]
    };
    let stroke = Stroke { width: o.style.lsize().max(0.25), color: Color::BLACK, dash: vec![] };
    let thin = Stroke { width: (o.style.lsize() * 0.5).max(0.25), color: Color::BLACK, dash: vec![] };
    let line = |a: P, b: P, s: &Stroke, out: &mut Vec<Prim>| out.push(Prim::Path { pts: vec![tf(a), tf(b)], closed: false, stroke: Some(s.clone()), fill: None });
    if boxed {
        line([x0, y0], [x0 + w, y0], &stroke, out);
        line([x0 + w, y0], [x0 + w, top], &stroke, out);
        line([x0 + w, top], [x0, top], &stroke, out);
        line([x0, top], [x0, y0], &stroke, out);
    }
    line([x0, top - header], [x0 + w, top - header], &stroke, out);
    // column x positions (the last column takes the rest)
    let mut xs = vec![x0];
    for c in &cols {
        let nx = xs.last().unwrap() + c.width;
        xs.push(nx.min(x0 + w));
    }
    if let Some(last) = xs.last_mut() {
        *last = x0 + w;
    }
    if col_lines {
        for x in xs.iter().skip(1).take(cols.len().saturating_sub(1)) {
            line([*x, top], [*x, y0], &stroke, out);
        }
    }
    let n_rows = count.max(rows.len());
    if row_lines {
        for i in 1..n_rows {
            let y = top - header - i as f64 * height;
            if y > y0 {
                line([x0, y], [x0 + w, y], &thin, out);
            }
        }
    }
    let text = |st: &Style, x: f64, y: f64, cw: f64, ch: f64, s: String, out: &mut Vec<Prim>| {
        if s.is_empty() {
            return;
        }
        let size = st.tsize();
        let n = s.split('\n').count() as f64;
        let th = size * n * st.tline().max(1.0);
        let by = y + (ch - th) / 2.0;
        let pad = 3.0;
        let face = st.tface();
        out.push(Prim::Text {
            origin: tf([x + pad, by]),
            w: cw - 2.0 * pad,
            h: th,
            text: s,
            size,
            just: st.tjust(),
            bold: face & 1 != 0,
            italic: face & 2 != 0,
            line: st.tline(),
            rotate: rot,
            color: st.get(Attr::Tcolor).map(Color::parse).unwrap_or(Color::BLACK),
            font: st.get(Attr::Tfont).unwrap_or("Helvetica").to_string(),
            kern: st.tkern(),
        });
    };
    for (ci, c) in cols.iter().enumerate() {
        let (cx, cw) = (xs[ci], xs[ci + 1] - xs[ci]);
        if cw <= 0.0 {
            continue;
        }
        let mut title_style = c.title.clone();
        title_style.set(Attr::Tjust, "1");
        text(&title_style, cx, top - header, cw, header, c.text.clone(), out);
        for (ri, rv) in rows.iter().enumerate().take(n_rows) {
            if *rv == 0 {
                continue;
            }
            let y = top - header - (ri as f64 + 1.0) * height;
            if y < y0 - 0.5 {
                break;
            }
            if let Some(v) = lists.cell(&kind, *rv, &c.name) {
                text(&c.cell, cx, y, cw, height, v, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colors() {
        assert_eq!(Color::parse("&00EC1B24"), Color(0xEC, 0x1B, 0x24));
        assert_eq!(Color::parse("0"), Color::BLACK);
    }
    #[test]
    fn arc_quickdraw() {
        // 0° = top, 90° sweep clockwise ends at the right
        let p = arc_pts(-1.0, -1.0, 2.0, 2.0, 0.0, 90.0);
        let (a, b) = (p[0], *p.last().unwrap());
        assert!((a[0]).abs() < 1e-9 && (a[1] - 1.0).abs() < 1e-9);
        assert!((b[0] - 1.0).abs() < 1e-9 && b[1].abs() < 1e-9);
    }
}
