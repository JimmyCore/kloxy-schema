//! Drawing primitives and spec builders shared by all symbol families of the library.

use kxewf::symwrite::{DrawText, FieldSpec, PinSpec, SymbolSpec};
use kxmodel::num::{fmt_nums, key_nums};

pub(super) type P = [f64; 2];

pub(super) fn line(a: P, b: P) -> String {
    key_nums("Line", &[a[0], a[1], b[0], b[1]])
}
pub(super) fn rect(x: f64, y: f64, w: f64, h: f64) -> String {
    key_nums("Rect", &[x, y, w, h])
}
pub(super) fn oval(x: f64, y: f64, w: f64, h: f64) -> String {
    key_nums("Oval", &[x, y, w, h])
}
pub(super) fn poly(pts: &[P]) -> Vec<String> {
    let mut out = vec![format!("Poly {}", pts.len() + 1)];
    for p in pts.iter().chain(pts.first()) {
        out.push(format!("pt {}", fmt_nums(p)));
    }
    out.push("end".into());
    out
}
pub(super) const WEISS: &str = "fkind  8";
pub(super) const LEER: &str = "fkind  0";
pub(super) const VOLL: &str = "fkind  1";
pub(super) const STRICH: &str = "lkind 5_3";
pub(super) const DURCH: &str = "lkind 0";

pub(super) fn feld(kind: &str, rect: [f64; 4], size: f64, just: i32) -> FieldSpec {
    FieldSpec { kind: kind.into(), rect, size, just, ..Default::default() }
}
pub(super) fn pin(name: &str, pt: P, rect: [f64; 4]) -> PinSpec {
    PinSpec { name: name.into(), pt, rect, ..Default::default() }
}
/// Pin with a label to its right (`dy` = bottom edge of the label relative to the point).
pub(super) fn pin_r(name: &str, x: f64, y: f64, dy: f64) -> PinSpec {
    pin(name, [x, y], [x + 3.0, y + dy, 15.0, 12.0])
}

#[allow(clippy::too_many_arguments)]
pub(super) fn spec(id: &str, name: &str, kind: &str, typ: &str, stream: Vec<String>, texts: Vec<DrawText>, fields: Vec<FieldSpec>, pins: Vec<PinSpec>, drawing: [f64; 4]) -> SymbolSpec {
    let mut s = SymbolSpec { id: id.into(), name: name.into(), kind: kind.into(), typ: typ.into(), stream, texts, fields, pins, ..Default::default() };
    s.fit_frame(drawing);
    s
}
