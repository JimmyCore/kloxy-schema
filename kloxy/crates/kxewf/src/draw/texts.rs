//! Text metrics, word wrapping and text primitives.

use super::prim::{Color, Prim, P};
use crate::doc::Obj;
use crate::raw::Line;
use crate::style::{Attr, Style};
use crate::text;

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

/// Generously estimated width (for sizing new text fields: better a little too wide).
pub fn text_width(s: &str, size: f64) -> f64 {
    s.chars().map(char_em).sum::<f64>() * size
}

/// Helvetica widths (AFM, thousandths of the font size) for the characters 32 to 126.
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

/// Real Helvetica width of a character (em). Umlauts and accents count like their base letter.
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
        '„' | '“' | '”' => {
            if bold {
                500
            } else {
                333
            }
        }
        c if (' '..='~').contains(&c) => (if bold { HELV_BOLD } else { HELV })[c as usize - 32],
        _ => 556,
    };
    em as f64 / 1000.0
}

/// Width as Helvetica really sets it, with character spacing `kern` (fraction of the font size per character).
/// Decides whether a text fits its field and aligns it.
pub fn text_width_set(s: &str, size: f64, bold: bool, kern: f64) -> f64 {
    let n = s.chars().count() as f64;
    s.chars().map(|c| helv_em(c, bold)).sum::<f64>() * size + kern * size * (n - 1.0).max(0.0)
}

/// Word wrap like EWF: lines longer than the box width break at spaces.
pub fn wrap_text(s: &str, size: f64, width: f64) -> String {
    wrap_text_set(s, size, width, false, 0.0)
}

/// Like [`wrap_text`], with font face and character spacing `kern`.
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
    let mut rect = o.raw_nums("rect").filter(|r| r.len() >= 4)?;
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

pub(super) fn text_prim(st: &Style, rect: &[f64], s: String) -> Prim {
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

pub(super) fn payload_text(l: &Line) -> String {
    l.payload.as_ref().map(|p| text::payload_to_display(&text::decode(p))).unwrap_or_default()
}
