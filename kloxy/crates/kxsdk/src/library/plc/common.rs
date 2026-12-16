//! Shared text boxes and the PLC supply symbol.

use super::*;

/// A text field in Arial Narrow.
pub(super) fn field(f: Field, rect: [f64; 4], size: f64, just: u8) -> TextField {
    sketch::field(f, rect, size, just, NARROW)
}

pub(super) fn pin(name: &str, pt: [f64; 2], label: [f64; 4], just: u8) -> SymbolPin {
    sketch::pin(name, pt, label, 10.0, just, NARROW)
}

/// A device symbol with its frame as given.
#[allow(clippy::too_many_arguments)]
pub(super) fn symbol(id: &str, name: &str, role: Role, family: &str, typ: &str, frame: [f64; 4], s: Sketch, fields: Vec<TextField>, pins: Vec<SymbolPin>) -> SymbolDefinition {
    let mut d = sketch::device(id, name, role, family, typ);
    (d.frame, d.drawing, d.fields, d.pins) = (frame, s.drawing, fields, pins);
    sketch::finish(d)
}

/// PLC supply (group N): neutral power supply 230 V AC / 24 V DC. Inputs L, N, PE at the top, outputs − and + at the bottom
/// (+ on the right, so L+ runs above M without crossing).
pub const SUPPLY: &str = "SPN001";

pub fn supply() -> SymbolDefinition {
    let mut s = Sketch::new();
    s.rect(0.0, -80.0, 100.0, 80.0).width(0.5).line([0.0, -80.0], [100.0, 0.0]);
    s.text([4.0, -34.0, 46.0, 11.0], 10.0, "230 V AC").text([52.0, -66.0, 46.0, 11.0], 10.0, "24 V DC");
    let pins = vec![
        pin("L", [20.0, 0.0], [22.0, -12.0, 14.0, 10.0], 0),
        pin("N", [40.0, 0.0], [42.0, -12.0, 14.0, 10.0], 0),
        pin("PE", [80.0, 0.0], [82.0, -12.0, 18.0, 10.0], 0),
        pin("-", [20.0, -80.0], [22.0, -78.0, 10.0, 10.0], 0),
        pin("+", [40.0, -80.0], [42.0, -78.0, 10.0, 10.0], 0),
    ];
    symbol(SUPPLY, "Netzgerät 230 V AC / 24 V DC", Role::Main, "Ger_T", "", [-2.0, -82.0, 104.0, 84.0], s, vec![field(Field::Tag, [-50.0, -14.0, 46.0, 12.0], 12.0, 2)], pins)
}
