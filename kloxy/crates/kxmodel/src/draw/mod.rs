//! The picture of a sheet as simple primitives (paths, texts, pictures) in page coordinates (points, y up), tagged with
//! the element they belong to. Every store builds the same list; screen, PDF and SVG draw it.

pub mod shapes;
mod text;

pub use text::{text_prim, text_width_set, wrap_text, wrap_text_set, TextStyle};

use crate::P;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub u8, pub u8, pub u8);

impl Color {
    pub const BLACK: Color = Color(0, 0, 0);
    pub const WHITE: Color = Color(255, 255, 255);
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub width: f64,
    pub color: Color,
    /// dash, gap, dash, gap ... (empty = solid)
    pub dash: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Solid(Color),
    /// hatch / pattern: drawn as a light tint
    Pattern(Color),
}

/// A raster picture, RGBA with 8 bit per channel, row major.
#[derive(Clone, Debug, PartialEq)]
pub struct Raster {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub type SharedRaster = Arc<Raster>;

#[derive(Clone, Debug, PartialEq)]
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
        /// character spacing as a fraction of the font size (negative = tighter)
        kern: f64,
    },
    /// Content that cannot be drawn (foreign embedded pictures): outline + label
    Placeholder {
        rect: [f64; 4],
        label: String,
    },
    /// Raster picture filling `rect`
    Image {
        rect: [f64; 4],
        raster: SharedRaster,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub prim: Prim,
    /// Stable id of the element the graphic belongs to (None for form and extra graphics).
    pub obj: Option<crate::ElementId>,
}
