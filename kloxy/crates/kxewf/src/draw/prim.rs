//! Drawing primitives and the conversion of EWF styles into strokes and fills.

use crate::style::{Attr, Style};
use kxmodel::draw::shapes::{dot_radius, line_width};

pub use kxmodel::draw::{Color, Fill, Item, Prim, Stroke};
pub use kxmodel::P;

/// An EWF colour (`0`, `&00RRGGBB`); anything else is black.
pub fn parse_color(s: &str) -> Color {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('&') {
        // the last six characters; the cut may fall inside a character of a damaged file
        if let Some(h) = h.len().checked_sub(6).and_then(|from| h.get(from..)) {
            let v = u32::from_str_radix(h, 16).unwrap_or(0);
            return Color((v >> 16) as u8, (v >> 8) as u8, v as u8);
        }
    }
    Color::BLACK
}

pub(crate) fn dash_of(lkind: &str) -> Vec<f64> {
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

pub(super) fn stroke_of(st: &Style) -> Stroke {
    Stroke { width: line_width(st.lsize()), color: st.get(Attr::Lcolor).map(parse_color).unwrap_or(Color::BLACK), dash: dash_of(st.lkind()) }
}

/// Outline of an area (rectangle, oval, arc, polygon): `lsize 0` means "no line" in EWF.
pub(super) fn stroke_shape(st: &Style) -> Option<Stroke> {
    (st.num(Attr::Lsize) != Some(0.0)).then(|| stroke_of(st))
}

pub(super) fn fill_of(st: &Style) -> Option<Fill> {
    let fc = st.get(Attr::Fcolor).map(parse_color).unwrap_or(Color::BLACK);
    match st.get(Attr::Fkind).map(|s| s.trim()) {
        None | Some("0") => None,
        Some("1") | Some("F") => Some(Fill::Solid(fc)),
        Some("8") | Some("Fwh") => Some(Fill::Solid(Color::WHITE)),
        // `F_75`: fill colour at 25 % opacity, i.e. 75 % light on white (measured on EWF's PDF output)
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

pub(super) fn point_radius(st: &Style) -> f64 {
    dot_radius(st.lsize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        assert_eq!(parse_color("&00EC1B24"), Color(0xEC, 0x1B, 0x24));
        assert_eq!(parse_color("0"), Color::BLACK);
    }

    #[test]
    fn a_damaged_colour_is_black_not_a_panic() {
        // the sixth character from the end lies inside a letter with two bytes
        assert_eq!(parse_color("&00707ÄÄÄ070"), Color::BLACK);
        assert_eq!(parse_color("&Ä"), Color::BLACK);
        assert_eq!(parse_color("&12345"), Color::BLACK);
    }
}
