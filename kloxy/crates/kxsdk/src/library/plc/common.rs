//! Shared drawing helpers and the PLC supply symbol.

use super::*;

pub(super) fn n(v: f64) -> String {
    kxmodel::num::fmt_num(v)
}

pub(super) fn field(kind: &str, rect: [f64; 4], size: f64, just: i32) -> FieldSpec {
    FieldSpec { kind: kind.into(), rect, size, just, ..Default::default() }
}

pub(super) fn text(rect: [f64; 4], size: f64, t: &str) -> DrawText {
    DrawText { rect, size, text: t.to_string() }
}

/// A raw object for `SymbolSpec::extra` (contact slots and their terminal numbers).
pub(super) fn obj(head: &str, lines: &[String], payload: Option<&str>) -> Record {
    let mut r = Record::new(format!("Obj {head}"));
    for l in lines {
        r.lines.push(Line::new(l.as_str()));
    }
    if let Some(t) = payload {
        let b = kxewf::text::display_to_payload(t).into_bytes();
        r.lines.push(Line { text: format!("text {}", b.len()).into_bytes(), payload: Some(b) });
    }
    r
}

pub(super) fn pin(name: &str, pt: [f64; 2], label: [f64; 4], just: i32) -> PinSpec {
    PinSpec { name: name.into(), pt, rect: label, size: 10.0, just, ..Default::default() }
}

/// PLC supply (group N): neutral power supply 230 V AC / 24 V DC. Inputs L, N, PE at the top, outputs − and + at the bottom
/// (+ on the right, so L+ runs above M without crossing).
pub const SUPPLY: &str = "SPN001";

pub fn supply() -> SymbolSpec {
    SymbolSpec {
        id: SUPPLY.into(),
        name: "Netzgerät 230 V AC / 24 V DC".into(),
        kind: "MGer_T".into(),
        frame: [-2.0, -82.0, 104.0, 84.0],
        stream: vec!["lsize 1".into(), "Rect 0-80 100 80".into(), "lsize 0.5".into(), "Line 0-80 100 0".into()],
        texts: vec![text([4.0, -34.0, 46.0, 11.0], 10.0, "230 V AC"), text([52.0, -66.0, 46.0, 11.0], 10.0, "24 V DC")],
        fields: vec![field("sKen", [-50.0, -14.0, 46.0, 12.0], 12.0, 2)],
        pins: vec![
            pin("L", [20.0, 0.0], [22.0, -12.0, 14.0, 10.0], 0),
            pin("N", [40.0, 0.0], [42.0, -12.0, 14.0, 10.0], 0),
            pin("PE", [80.0, 0.0], [82.0, -12.0, 18.0, 10.0], 0),
            pin("-", [20.0, -80.0], [22.0, -78.0, 10.0, 10.0], 0),
            pin("+", [40.0, -80.0], [42.0, -78.0, 10.0, 10.0], 0),
        ],
        ..Default::default()
    }
}
