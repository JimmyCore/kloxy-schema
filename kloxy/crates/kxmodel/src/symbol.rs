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

/// A connection point of pipes and ducts. Some symbols state a text look with it, which the texts after it go on with
/// and which gives the placed device an empty text of its own.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct SymbolPort {
    pub at: P,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub look: Option<Look>,
}

/// A part of a symbol by its place in the lists of the definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Member {
    Port(u32),
    Field(u32),
    Pin(u32),
    Slot(u32),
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
    pub ports: Vec<SymbolPort>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub slots: Vec<Slot>,
    /// the order of ports, fields, pins and slots in the symbol; it decides the order of the texts of a placed
    /// device. Empty: ports, fields, pins, slots.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub order: Vec<Member>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub unmodelled: Vec<Unmodelled>,
}

#[cfg(feature = "serde")]
fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl Graphic {
    /// The box `[x0, y0, x1, y1]` the graphic covers: an area by its box (an arc by its ellipse), lines and paths by
    /// their points, a dot as a small square around it. `[0; 4]` for a path without points.
    pub fn bounds(&self) -> [f64; 4] {
        let of_area = |a: &Area| [a[0], a[1], a[0] + a[2], a[1] + a[3]];
        let of_points = |pts: &[P]| {
            if pts.is_empty() {
                return [0.0; 4];
            }
            pts.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
        };
        match &self.form {
            Form::Line { from, to } => of_points(&[*from, *to]),
            Form::Rect { area } | Form::RoundRect { area } | Form::Oval { area } | Form::Arc { area, .. } | Form::Text { area, .. } | Form::Component { area, .. } => of_area(area),
            Form::Poly { points } | Form::Bezier { points } | Form::Spline { points } => of_points(points),
            Form::Dot { at } => [at[0] - 1.5, at[1] - 1.5, at[0] + 1.5, at[1] + 1.5],
        }
    }

    /// Moves the graphic by `dx`, `dy`.
    pub fn translate(&mut self, dx: f64, dy: f64) {
        let mv = |p: &mut P| {
            p[0] += dx;
            p[1] += dy;
        };
        let mv_area = |a: &mut Area| {
            a[0] += dx;
            a[1] += dy;
        };
        match &mut self.form {
            Form::Line { from, to } => {
                mv(from);
                mv(to);
            }
            Form::Rect { area } | Form::RoundRect { area } | Form::Oval { area } | Form::Arc { area, .. } | Form::Text { area, .. } | Form::Component { area, .. } => mv_area(area),
            Form::Poly { points } | Form::Bezier { points } | Form::Spline { points } => points.iter_mut().for_each(mv),
            Form::Dot { at } => mv(at),
        }
    }
}

impl SymbolDefinition {
    /// The parts in the order the symbol states them: `order` when it names every part once, else ports, fields, pins,
    /// slots.
    pub fn members(&self) -> Vec<Member> {
        let all = || {
            let n = |v: usize| 0..v as u32;
            n(self.ports.len()).map(Member::Port).chain(n(self.fields.len()).map(Member::Field)).chain(n(self.pins.len()).map(Member::Pin)).chain(n(self.slots.len()).map(Member::Slot))
        };
        let mut sorted: Vec<Member> = all().collect();
        let mut stated = self.order.clone();
        let key = |m: &Member| match m {
            Member::Port(i) => (0, *i),
            Member::Field(i) => (1, *i),
            Member::Pin(i) => (2, *i),
            Member::Slot(i) => (3, *i),
        };
        sorted.sort_by_key(key);
        stated.sort_by_key(key);
        if stated == sorted {
            self.order.clone()
        } else {
            all().collect()
        }
    }

    /// The article group without its brackets (`<K3L-10>` is `K3L-10`); `None` when the symbol names none.
    pub fn article_group_name(&self) -> Option<String> {
        self.article_group.trim().strip_prefix('<').and_then(|x| x.strip_suffix('>')).map(str::to_string)
    }

    /// Pins as (name, point), like the index of the libraries lists them.
    pub fn pin_list(&self) -> Vec<(String, P)> {
        self.pins.iter().map(|p| (p.name.clone(), p.at)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(name: &str) -> SymbolPin {
        SymbolPin { name: name.into(), at: [0.0, 0.0], lettering: Lettering { area: [0.0, 0.0, 10.0, 10.0], look: Look::default() } }
    }

    #[test]
    fn the_parts_come_in_the_stated_order_or_by_kind() {
        let mut def = SymbolDefinition { pins: vec![pin("1"), pin("2")], ports: vec![SymbolPort { at: [1.0, 2.0], look: None }], ..Default::default() };
        assert_eq!(def.members(), vec![Member::Port(0), Member::Pin(0), Member::Pin(1)]);
        def.order = vec![Member::Pin(1), Member::Port(0), Member::Pin(0)];
        assert_eq!(def.members(), def.order);
        // an order that misses a part or names one twice is not followed
        def.order = vec![Member::Pin(1), Member::Port(0)];
        assert_eq!(def.members(), vec![Member::Port(0), Member::Pin(0), Member::Pin(1)]);
        def.order = vec![Member::Pin(1), Member::Pin(1), Member::Port(0)];
        assert_eq!(def.members(), vec![Member::Port(0), Member::Pin(0), Member::Pin(1)]);
    }

    #[test]
    fn a_graphic_tells_its_box_and_moves() {
        let g = |form: Form| Graphic { form, radius: None, look: Look::default() };
        let mut line = g(Form::Line { from: [10.0, 0.0], to: [0.0, -5.0] });
        assert_eq!(line.bounds(), [0.0, -5.0, 10.0, 0.0]);
        line.translate(1.0, 2.0);
        assert_eq!(line.form, Form::Line { from: [11.0, 2.0], to: [1.0, -3.0] });
        let mut arc = g(Form::Arc { area: [-5.0, -5.0, 10.0, 10.0], start: 90.0, sweep: 180.0 });
        assert_eq!(arc.bounds(), [-5.0, -5.0, 5.0, 5.0]);
        arc.translate(5.0, 0.0);
        assert_eq!(arc.form, Form::Arc { area: [0.0, -5.0, 10.0, 10.0], start: 90.0, sweep: 180.0 });
        assert_eq!(g(Form::Dot { at: [0.0, 0.0] }).bounds(), [-1.5, -1.5, 1.5, 1.5]);
        assert_eq!(g(Form::Poly { points: vec![] }).bounds(), [0.0; 4]);
        assert_eq!(g(Form::Spline { points: vec![[1.0, 2.0], [3.0, -1.0]] }).bounds(), [1.0, -1.0, 3.0, 2.0]);
    }

    #[test]
    fn pins_are_listed_with_their_points() {
        let mut def = SymbolDefinition { pins: vec![pin("A1")], ..Default::default() };
        def.pins[0].at = [3.0, 4.0];
        assert_eq!(def.pin_list(), vec![("A1".to_string(), [3.0, 4.0])]);
    }
}
