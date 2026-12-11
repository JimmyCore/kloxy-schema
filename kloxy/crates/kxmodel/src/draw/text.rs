//! Text layout as EWF sets it: Helvetica widths, word wrap, the box of rotated texts.

use super::{Color, Prim};
use crate::P;

/// How a text is set: what a store knows about the look of a text, in drawing terms.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
    pub font: String,
    pub color: Color,
    /// 0 left, 1 centre, 2 right
    pub just: i32,
    /// line spacing
    pub line: f64,
    /// degrees, counter clockwise
    pub rotate: f64,
    /// character spacing as a fraction of the font size
    pub kern: f64,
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
    let limit = width + 0.5;
    let mut out = Vec::new();
    for para in s.split('\n') {
        if text_width_set(para, size, bold, kern) <= limit || !para.trim().contains(' ') {
            out.push(para.to_string());
            continue;
        }
        // the width of the line so far is kept, summed in the order the text is read: every word costs its own length
        let em_sum = |t: &str, from: f64| t.chars().fold(from, |acc, c| acc + helv_em(c, bold));
        let width_of = |sum: f64, chars: usize| sum * size + kern * size * (chars as f64 - 1.0).max(0.0);
        let mut cur = String::new();
        let (mut sum, mut chars, mut blank) = (0.0, 0usize, true);
        for (wi, word) in para.split(' ').enumerate() {
            // leading spaces count for the width (EWF measures them)
            let (cand_sum, cand_chars) = if wi == 0 { (em_sum(word, 0.0), word.chars().count()) } else { (em_sum(word, sum + helv_em(' ', bold)), chars + 1 + word.chars().count()) };
            if !blank && width_of(cand_sum, cand_chars) > limit {
                out.push(std::mem::take(&mut cur));
                cur.push_str(word);
                (sum, chars, blank) = (em_sum(word, 0.0), word.chars().count(), word.trim().is_empty());
            } else {
                if wi > 0 {
                    cur.push(' ');
                }
                cur.push_str(word);
                (sum, chars, blank) = (cand_sum, cand_chars, blank && word.trim().is_empty());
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

/// A text set in `rect` (x, y, width, height): wrapped to the width; a rotated box is anchored with its lower left
/// corner at the rect origin.
pub fn text_prim(st: &TextStyle, rect: &[f64; 4], s: String) -> Prim {
    let (w, h) = (rect[2], rect[3]);
    Prim::Text {
        origin: rotated_origin(rect[0], rect[1], w.abs(), h.abs(), st.rotate),
        w,
        h,
        text: wrap_text_set(&s, st.size, w.abs(), st.bold, st.kern),
        size: st.size,
        // rotated texts are drawn with mirrored justification (left <-> right), as EWF prints terminal labels
        just: if st.rotate != 0.0 { 2 - st.just.clamp(0, 2) } else { st.just },
        bold: st.bold,
        italic: st.italic,
        line: st.line,
        rotate: st.rotate,
        color: st.color,
        font: st.font.clone(),
        kern: st.kern,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(rotate: f64, just: i32) -> TextStyle {
        TextStyle { size: 10.0, bold: false, italic: false, font: "Helvetica".into(), color: Color::BLACK, just, line: 0.0, rotate, kern: 0.0 }
    }

    #[test]
    fn a_text_wraps_at_spaces_to_the_width_of_its_box() {
        assert_eq!(wrap_text("Motor Pumpe Nord", 10.0, 40.0), "Motor\nPumpe\nNord");
        assert_eq!(wrap_text("Motor Pumpe Nord", 10.0, 200.0), "Motor Pumpe Nord");
        assert_eq!(wrap_text("Motorschutzschalter", 10.0, 20.0), "Motorschutzschalter", "a word without spaces is not broken");
        assert!(text_width_set("bold", 10.0, true, 0.0) > text_width_set("bold", 10.0, false, 0.0));
        assert!(text_width_set("WW", 10.0, false, -0.1) < text_width_set("WW", 10.0, false, 0.0), "negative spacing sets tighter");
    }

    /// The plain way to wrap, which sets every candidate line anew (slow for long texts).
    fn wrap_reference(s: &str, size: f64, width: f64, bold: bool, kern: f64) -> String {
        let limit = width + 0.5;
        let mut out = Vec::new();
        for para in s.split('\n') {
            if text_width_set(para, size, bold, kern) <= limit || !para.trim().contains(' ') {
                out.push(para.to_string());
                continue;
            }
            let mut cur = String::new();
            for (wi, word) in para.split(' ').enumerate() {
                let cand = if wi == 0 { word.to_string() } else { format!("{cur} {word}") };
                if !cur.trim().is_empty() && text_width_set(&cand, size, bold, kern) > limit {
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

    #[test]
    fn wrapping_gives_what_setting_every_candidate_anew_gives_and_a_huge_text_is_fast() {
        let words = ["Motor", "", "Pumpe", " ", "Nord", "Halle", "WWWW", "i", "Zuleitung", "\t", "ä"];
        let mut seed = 12345u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for _ in 0..300 {
            let text: Vec<String> = (0..1 + next(30)).map(|_| words[next(words.len())].to_string()).collect();
            let text = text.join(if next(4) == 0 { "  " } else { " " });
            let (size, width, bold, kern) = (6.0 + next(10) as f64, 10.0 + next(120) as f64, next(2) == 1, [0.0, 0.05, -0.05][next(3)]);
            assert_eq!(wrap_text_set(&text, size, width, bold, kern), wrap_reference(&text, size, width, bold, kern), "{text:?} {size} {width} {bold} {kern}");
        }
        // a hundred thousand words and spaces in a small box
        let long = "ab ".repeat(100_000);
        let t = std::time::Instant::now();
        assert!(wrap_text_set(&long, 10.0, 40.0, false, 0.0).lines().count() > 1000);
        assert!(wrap_text_set(&" ".repeat(100_000), 10.0, 40.0, false, 0.0).len() >= 100_000);
        assert!(t.elapsed().as_secs() < 2, "{:?}", t.elapsed());
    }

    #[test]
    fn a_rotated_text_keeps_its_lower_left_corner_and_mirrors_its_justification() {
        let Prim::Text { origin, just, .. } = text_prim(&style(0.0, 0), &[10.0, 20.0, 30.0, 8.0], "A".into()) else { panic!() };
        assert_eq!((origin, just), ([10.0, 20.0], 0));
        let Prim::Text { origin, just, rotate, .. } = text_prim(&style(90.0, 0), &[10.0, 20.0, 30.0, 8.0], "A".into()) else { panic!() };
        assert_eq!(rotate, 90.0);
        assert_eq!(just, 2, "left becomes right when turned");
        // turned a quarter counter-clockwise the box reaches 8 pt to the left of its origin: the origin moves right
        assert!((origin[0] - 18.0).abs() < 1e-9 && (origin[1] - 20.0).abs() < 1e-9, "{origin:?}");
    }
}
