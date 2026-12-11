//! The definition of a symbol: what is drawn, where its pins and text fields are, what it is (role and family), the
//! contact slots of a coil. Independent of any file format: a format reads its symbols into it and writes them from it.
//!
//! Boxes are `[x, y, width, height]` and points `[x, y]` in pt, relative to the insertion point, y up. Where a value
//! may be left open the type says so (`Option`): an open value takes what the drawing context gives it.

use crate::{Family, Field, Role, P};

/// A box as `[x, y, width, height]`.
pub type Area = [f64; 4];

/// A colour: the default of the context (black) or a fixed one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Paint {
    #[default]
    Auto,
    Rgb(u8, u8, u8),
}

/// What the area of a shape is filled with.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Filling {
    /// not filled
    Clear,
    /// filled with the fill colour
    Solid,
    /// a pattern of the format, by its number
    Pattern(u32),
    /// a hatching of the format, by its name
    Hatch(String),
}

/// How a shape or a text is drawn. Only what applies to the shape is set: lines the stroke, areas also the filling and
/// the turn, texts the lettering.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Look {
    /// lengths of dash and gap in pt, alternating; empty: solid
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub dash: Option<Vec<f64>>,
    /// end of a line: 0 flat, 1 round, 2 square
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub cap: Option<u8>,
    /// corner of a line: 1 round
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub join: Option<u8>,
    /// line width in pt; 0 is the thinnest line
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub width: Option<f64>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub stroke: Option<Paint>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub fill: Option<Filling>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub fill_color: Option<Paint>,
    /// degrees counter-clockwise
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub rotate: Option<f64>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub font: Option<String>,
    /// bits of the format: bold, italic, underlined …
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub face: Option<u32>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub size: Option<f64>,
    /// 0 left, 1 centre, 2 right
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub just: Option<u8>,
    /// line spacing as a multiple of the size
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub spacing: Option<f64>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub color: Option<Paint>,
    /// character spacing as a fraction of the size; negative is tighter
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub kern: Option<f64>,
}

/// A part of a cabinet drawn as a component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Component {
    /// mounting rail
    Rail,
    /// cable duct
    Conduit,
}

/// What a drawing command draws.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Form {
    Line {
        from: P,
        to: P,
    },
    Rect {
        area: Area,
    },
    /// rectangle with round corners of the radius of the shape
    RoundRect {
        area: Area,
    },
    Oval {
        area: Area,
    },
    /// part of the ellipse in `area`, from `start` degrees clockwise from twelve o'clock, `sweep` degrees
    Arc {
        area: Area,
        start: f64,
        sweep: f64,
    },
    /// a polygon or a polyline: the points in order
    Poly {
        points: Vec<P>,
    },
    /// a closed Bezier path: anchor and control points in turn
    Bezier {
        points: Vec<P>,
    },
    /// a smooth closed curve between the midpoints of the segments through the points
    Spline {
        points: Vec<P>,
    },
    Dot {
        at: P,
    },
    /// text drawn into `area`
    Text {
        area: Area,
        text: String,
    },
    /// a cabinet component in `area`
    Component {
        component: Component,
        area: Area,
    },
}

/// One drawing command with the look it is drawn in.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Graphic {
    pub form: Form,
    /// corner radius of a `RoundRect` (and a `Rect` that carries one)
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub radius: Option<f64>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub look: Look,
}

/// A text box of the symbol: where it stands and how its text is set.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Lettering {
    pub area: Area,
    #[cfg_attr(feature = "serde", serde(default))]
    pub look: Look,
}

/// A text field of the device the symbol makes (tag, type, description, text 1 …) with the text shown until it is
/// filled.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct TextField {
    pub field: Field,
    pub lettering: Lettering,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub sample: String,
}

/// A pin: where a wire ends, with the name written beside it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct SymbolPin {
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub name: String,
    pub at: P,
    pub lettering: Lettering,
}

/// A text of a contact slot, with its place in the slot.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct SlotText {
    /// its number among the texts of this kind in the slot
    pub index: u32,
    pub lettering: Lettering,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub text: String,
}

/// What a slot shows beside the contact.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum SlotPart {
    /// the pin number of the contact
    Pin(SlotText),
    /// a label
    Label(SlotText),
}

/// A place on a coil (or a PLC card) where a contact (or a channel) of the same device is shown: its kind (`L1_0`,
/// `DI_3`), the box it stands in, and the texts beside it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Slot {
    pub contact: String,
    pub lettering: Lettering,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub parts: Vec<SlotPart>,
}

/// A part of the symbol the model has no type for, kept as the format wrote it (one text per line) so the symbol is not
/// damaged by being read and written. The cabinet view of a PLC card is one.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Unmodelled {
    /// what the format calls it
    pub kind: String,
    pub lines: Vec<String>,
}

/// The definition of a symbol.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct SymbolDefinition {
    /// the name in the libraries (`ETM017`): library sector, group and number
    pub id: String,
    /// what the user reads
    pub name: String,
    /// what the symbol is in its device; `Other` for a plain graphic
    pub role: Role,
    /// the symbols that make up one device together
    pub family: Family,
    /// a device comes out of it when it is placed; a plain graphic makes none
    pub device: bool,
    /// the time stamp of the format the symbol was made in (EWF: seconds since 1904-01-01); 0 when it has none
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_zero"))]
    pub stamp: u64,
    pub frame: Area,
    /// the article group a device of this symbol takes its articles from (`<B-AKTIV>`), empty: none
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub article_group: String,
    pub drawing: Vec<Graphic>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub fields: Vec<TextField>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub pins: Vec<SymbolPin>,
    /// connection points of pipes and ducts (principle symbols)
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub ports: Vec<P>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub slots: Vec<Slot>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub unmodelled: Vec<Unmodelled>,
}

#[cfg(feature = "serde")]
fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl SymbolDefinition {
    /// Pins as (name, point), like the index of the libraries lists them.
    pub fn pin_list(&self) -> Vec<(String, P)> {
        self.pins.iter().map(|p| (p.name.clone(), p.at)).collect()
    }
}
