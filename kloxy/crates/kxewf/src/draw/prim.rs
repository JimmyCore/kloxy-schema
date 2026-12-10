//! Drawing primitives and the conversion of EWF styles into strokes and fills.

use crate::style::{Attr, Style};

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
    Path {
        pts: Vec<P>,
        closed: bool,
        stroke: Option<Stroke>,
        fill: Option<Fill>,
    },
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
        /// character spacing as a fraction of the font size (EWF `tkern`, negative = tighter)
        kern: f64,
    },
    /// Unsupported content (embedded PDF images, lists): outline + label
    Placeholder {
        rect: [f64; 4],
        label: String,
    },
    /// Raster picture (decoded from a kloxy.ai picture PDF) filling `rect`
    Image {
        rect: [f64; 4],
        raster: crate::image::SharedRaster,
    },
}

#[derive(Clone, Debug)]
pub struct Item {
    pub prim: Prim,
    /// Stable id of the object the graphic belongs to (None for form and extra graphics). The position in
    /// `Doc::objects` is given by `Doc::slot_of`.
    pub obj: Option<kxmodel::ElementId>,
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
    let w = st.lsize();
    Stroke { width: if w <= 0.0 { 0.25 } else { w }, color: st.get(Attr::Lcolor).map(Color::parse).unwrap_or(Color::BLACK), dash: dash_of(st.lkind()) }
}

/// Outline of an area (rectangle, oval, arc, polygon): `lsize 0` means "no line" in EWF.
pub(super) fn stroke_shape(st: &Style) -> Option<Stroke> {
    (st.num(Attr::Lsize) != Some(0.0)).then(|| stroke_of(st))
}

pub(super) fn fill_of(st: &Style) -> Option<Fill> {
    let fc = st.get(Attr::Fcolor).map(Color::parse).unwrap_or(Color::BLACK);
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
    let w = st.lsize();
    (w * 0.75).max(2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        assert_eq!(Color::parse("&00EC1B24"), Color(0xEC, 0x1B, 0x24));
        assert_eq!(Color::parse("0"), Color::BLACK);
    }
}
