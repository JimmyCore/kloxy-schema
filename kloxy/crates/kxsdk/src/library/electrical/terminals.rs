//! Terminals, conductor markings and page references.

use super::draw::{feld, pin, spec};
use crate::library::sketch::{sample, Sketch, WHITE};
use kxmodel::symbol::{Filling, SymbolDefinition, SymbolPin, TextField};
use kxmodel::{Field, Role};

/// Drawing, fields and pin of a terminal: circle around the pin, filled white.
fn terminal_parts(pname: &str, mit_kennz: bool) -> (Sketch, Vec<TextField>, Vec<SymbolPin>) {
    let mut s = Sketch::new();
    s.fill(WHITE).oval(-3.5, -3.5, 7.0, 7.0).fill(Filling::Clear);
    let fields = if mit_kennz { vec![feld(Field::Tag, [-58.0, -11.0, 50.0, 18.0], 18.0, 2), feld(Field::Type, [-43.0, -23.0, 35.0, 12.0], 12.0, 2)] } else { vec![] };
    let w = if pname == "PE" { 16.0 } else { 15.0 };
    (s, fields, vec![pin(pname, [0.0, 0.0], [5.0, -7.0, w, 12.0])])
}

/// Terminal: circle around the pin, filled white; the first of a strip (`Role::Main`) carries the tag.
pub(super) fn klemme(id: &str, name: &str, role: Role, typ: &str, pname: &str, mit_kennz: bool) -> SymbolDefinition {
    let (s, fields, pins) = terminal_parts(pname, mit_kennz);
    spec(id, name, role, "Kle_X", typ, s, fields, pins, [-4.0, -4.0, 8.0, 8.0])
}

/// Device terminal: one terminal of a device drawn elsewhere (fault contact of a heat pump, extra terminal of a pump).
/// Placed with the device's tag it becomes a view of the device; its field shows where the device is.
pub(crate) fn geraeteklemme() -> SymbolDefinition {
    let mut s = Sketch::new();
    s.fill(WHITE).rect(-3.5, -3.5, 7.0, 7.0).fill(Filling::Clear);
    let fields = vec![feld(Field::Tag, [-58.0, -11.0, 50.0, 18.0], 18.0, 2), feld(Field::Location, [-58.0, -26.0, 50.0, 15.0], 15.0, 2)];
    spec(super::DEVICE_TERMINAL, "Geräteklemme", Role::Linked, "Ger", "", s, fields, vec![pin("1", [0.0, 0.0], [5.0, -7.0, 15.0, 12.0])], [-4.0, -4.0, 8.0, 8.0])
}

/// Device name: only the tag, set at the corner of a dashed device frame. Linked to the device it shows its tag and
/// follows a rename like any other view.
pub(crate) fn geraetename() -> SymbolDefinition {
    let fields = vec![feld(Field::Tag, [0.0, 2.0, 80.0, 18.0], 18.0, 0)];
    spec(super::DEVICE_NAME, "Gerätename", Role::Linked, "Ger", "", Sketch::new(), fields, vec![], [0.0, 2.0, 80.0, 18.0])
}

/// Disconnect terminal: terminal with a bar across the circle.
pub(super) fn trennklemme() -> SymbolDefinition {
    let (mut s, fields, pins) = terminal_parts("00", false);
    s.line([-6.0, -6.0], [6.0, 6.0]);
    spec("FEX005", "Trennklemme", Role::Part, "Kle_X", "<XT>", s, fields, pins, [-7.0, -7.0, 14.0, 14.0])
}

/// Fuse terminal: fuse (rectangle, the wire runs through) on the wire.
pub(super) fn sicherungsklemme() -> SymbolDefinition {
    let mut s = Sketch::new();
    s.fill(WHITE).rect(-3.5, -8.0, 7.0, 16.0).fill(Filling::Clear).line([0.0, -8.0], [0.0, 8.0]);
    spec("FEX006", "Sicherungsklemme", Role::Part, "Kle_X", "<XS>", s, vec![], vec![pin("00", [0.0, 0.0], [6.0, -7.0, 15.0, 12.0])], [-4.0, -9.0, 8.0, 18.0])
}

/// Conductor marking: short slash over the core; the conductor with the tag (`Role::Main`) names the cable.
pub(super) fn leiter(id: &str, name: &str, role: Role, mit_kennz: bool) -> SymbolDefinition {
    let mut s = Sketch::new();
    s.width(0.75).line([1.0, -5.0], [7.0, 5.0]).width(1.0);
    let fields = if mit_kennz {
        vec![feld(Field::Tag, [-55.0, -4.0, 50.0, 18.0], 18.0, 2), feld(Field::Type, [-53.0, -28.0, 48.0, 12.0], 12.0, 2), sample(feld(Field::Text(1), [-50.0, -16.0, 45.0, 12.0], 12.0, 2), "mm²")]
    } else {
        vec![]
    };
    spec(id, name, role, "Kab_W", "<WL>", s, fields, vec![pin("00", [0.0, 0.0], [3.0, -4.0, 15.0, 12.0])], [0.0, -6.0, 8.0, 12.0])
}

/// Reference to the next (`>`) or previous (`<`) page: core with an open arrow.
pub(super) fn verweis(id: &str, rechts: bool) -> SymbolDefinition {
    let d = if rechts { 1.0 } else { -1.0 };
    let mut s = Sketch::new();
    s.line([0.0, 0.0], [d * 15.0, 0.0]).line([d * 10.0, 4.0], [d * 15.0, 0.0]).line([d * 15.0, 0.0], [d * 10.0, -4.0]);
    let (name, family, lge, mut p) = if rechts {
        ("Verweis >", "Abb_nxt", feld(Field::Location, [18.0, -9.0, 45.0, 15.0], 15.0, 0), pin("", [0.0, 0.0], [-2.0, 0.0, 15.0, 12.0]))
    } else {
        ("Verweis <", "Abb_prv", feld(Field::Location, [-63.0, -9.0, 45.0, 15.0], 15.0, 2), pin("", [0.0, 0.0], [-13.0, 0.0, 15.0, 12.0]))
    };
    p.lettering.look.just = Some(if rechts { 2 } else { 0 });
    let frame = if rechts { [0.0, -5.0, 16.0, 10.0] } else { [-16.0, -5.0, 16.0, 10.0] };
    spec(id, name, Role::LinkedPart, family, "", s, vec![lge], vec![p], frame)
}
