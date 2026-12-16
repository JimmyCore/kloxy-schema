//! Text boxes and the symbol frame shared by all symbol families of the library.

use crate::library::sketch::{self, Sketch, NARROW};
use kxmodel::symbol::{SymbolDefinition, SymbolPin, TextField};
use kxmodel::{Field, Role};

pub(super) type P = [f64; 2];

/// Dash pattern of mechanical linkages.
pub(super) const DASH: [f64; 2] = [5.0, 3.0];

pub(super) fn feld(f: Field, rect: [f64; 4], size: f64, just: u8) -> TextField {
    sketch::field(f, rect, size, just, NARROW)
}

pub(super) fn pin(name: &str, pt: P, rect: [f64; 4]) -> SymbolPin {
    sketch::pin(name, pt, rect, 12.0, 0, NARROW)
}

/// Pin with a label to its right (`dy` = bottom edge of the label relative to the point).
pub(super) fn pin_r(name: &str, x: f64, y: f64, dy: f64) -> SymbolPin {
    pin(name, [x, y], [x + 3.0, y + dy, 15.0, 12.0])
}

/// The same pin with its label in `rect`.
pub(super) fn label_at(mut p: SymbolPin, rect: [f64; 4]) -> SymbolPin {
    p.lettering.area = rect;
    p
}

/// A device symbol: role and family say what it is, `typ` is the article group; the frame takes `drawing` and the pins.
#[allow(clippy::too_many_arguments)]
pub(super) fn spec(id: &str, name: &str, role: Role, family: &str, typ: &str, s: Sketch, fields: Vec<TextField>, pins: Vec<SymbolPin>, drawing: [f64; 4]) -> SymbolDefinition {
    let mut d = sketch::device(id, name, role, family, typ);
    d.drawing = s.drawing;
    d.fields = fields;
    d.pins = pins;
    sketch::fit_frame(&mut d, drawing);
    sketch::finish(d)
}
