//! Terminals, conductor markings and page references.

use super::draw::{feld, line, oval, pin, rect, spec, LEER, WEISS};
use kxewf::symwrite::{FieldSpec, SymbolSpec};

/// Terminal: circle around the pin, filled white.
pub(super) fn klemme(id: &str, name: &str, kind: &str, typ: &str, pname: &str, mit_kennz: bool) -> SymbolSpec {
    let stream = vec!["lcaps 1".into(), "lsize 1".into(), WEISS.into(), oval(-3.5, -3.5, 7.0, 7.0), LEER.into()];
    let fields = if mit_kennz { vec![feld("sKen", [-58.0, -11.0, 50.0, 18.0], 18.0, 2), feld("sTyp", [-43.0, -23.0, 35.0, 12.0], 12.0, 2)] } else { vec![] };
    let w = if pname == "PE" { 16.0 } else { 15.0 };
    spec(id, name, kind, typ, stream, vec![], fields, vec![pin(pname, [0.0, 0.0], [5.0, -7.0, w, 12.0])], [-4.0, -4.0, 8.0, 8.0])
}

/// Device terminal: one terminal of a device drawn elsewhere (fault contact of a heat pump, extra terminal of a pump).
/// Placed with the device's tag it becomes a view of the device; its field shows where the device is.
pub(crate) fn geraeteklemme() -> SymbolSpec {
    let stream = vec!["lcaps 1".into(), "lsize 1".into(), WEISS.into(), rect(-3.5, -3.5, 7.0, 7.0), LEER.into()];
    let fields = vec![feld("sKen", [-58.0, -11.0, 50.0, 18.0], 18.0, 2), feld("sLge", [-58.0, -26.0, 50.0, 15.0], 15.0, 2)];
    spec(super::DEVICE_TERMINAL, "Geräteklemme", "LGer", "", stream, vec![], fields, vec![pin("1", [0.0, 0.0], [5.0, -7.0, 15.0, 12.0])], [-4.0, -4.0, 8.0, 8.0])
}

/// Device name: only the tag, set at the corner of a dashed device frame. Linked to the device it shows its tag and
/// follows a rename like any other view.
pub(crate) fn geraetename() -> SymbolSpec {
    let fields = vec![feld("sKen", [0.0, 2.0, 80.0, 18.0], 18.0, 0)];
    spec(super::DEVICE_NAME, "Gerätename", "LGer", "", vec![], vec![], fields, vec![], [0.0, 2.0, 80.0, 18.0])
}

/// Disconnect terminal: terminal with a bar across the circle.
pub(super) fn trennklemme() -> SymbolSpec {
    let mut s = klemme("FEX005", "Trennklemme", "mKle_X", "<XT>", "00", false);
    s.stream.extend([line([-6.0, -6.0], [6.0, 6.0])]);
    s.fit_frame([-7.0, -7.0, 14.0, 14.0]);
    s
}

/// Fuse terminal: fuse (rectangle, the wire runs through) on the wire.
pub(super) fn sicherungsklemme() -> SymbolSpec {
    let stream = vec!["lcaps 1".into(), "lsize 1".into(), WEISS.into(), rect(-3.5, -8.0, 7.0, 16.0), LEER.into(), line([0.0, -8.0], [0.0, 8.0])];
    spec("FEX006", "Sicherungsklemme", "mKle_X", "<XS>", stream, vec![], vec![], vec![pin("00", [0.0, 0.0], [6.0, -7.0, 15.0, 12.0])], [-4.0, -9.0, 8.0, 18.0])
}

/// Conductor marking: short slash over the core.
pub(super) fn leiter(id: &str, name: &str, kind: &str, mit_kennz: bool) -> SymbolSpec {
    let stream = vec!["lcaps 1".into(), "lsize 0.75".into(), line([1.0, -5.0], [7.0, 5.0]), "lsize 1".into()];
    let fields = if mit_kennz {
        vec![
            feld("sKen", [-55.0, -4.0, 50.0, 18.0], 18.0, 2),
            feld("sTyp", [-53.0, -28.0, 48.0, 12.0], 12.0, 2),
            FieldSpec { sample: "mm²".into(), ..feld("sTx1", [-50.0, -16.0, 45.0, 12.0], 12.0, 2) },
        ]
    } else {
        vec![]
    };
    spec(id, name, kind, "<WL>", stream, vec![], fields, vec![pin("00", [0.0, 0.0], [3.0, -4.0, 15.0, 12.0])], [0.0, -6.0, 8.0, 12.0])
}

/// Reference to the next (`>`) or previous (`<`) page: core with an open arrow.
pub(super) fn verweis(id: &str, rechts: bool) -> SymbolSpec {
    let s = if rechts { 1.0 } else { -1.0 };
    let stream = vec!["lcaps 1".into(), "ljoin 1".into(), "lsize 1".into(), line([0.0, 0.0], [s * 15.0, 0.0]), line([s * 10.0, 4.0], [s * 15.0, 0.0]), line([s * 15.0, 0.0], [s * 10.0, -4.0])];
    let (name, kind, lge, pr) = if rechts {
        ("Verweis >", "lAbb_nxt", feld("sLge", [18.0, -9.0, 45.0, 15.0], 15.0, 0), pin("", [0.0, 0.0], [-2.0, 0.0, 15.0, 12.0]))
    } else {
        ("Verweis <", "lAbb_prv", feld("sLge", [-63.0, -9.0, 45.0, 15.0], 15.0, 2), pin("", [0.0, 0.0], [-13.0, 0.0, 15.0, 12.0]))
    };
    let mut p = pr;
    p.just = if rechts { 2 } else { 0 };
    let d = if rechts { [0.0, -5.0, 16.0, 10.0] } else { [-16.0, -5.0, 16.0, 10.0] };
    spec(id, name, kind, "", stream, vec![], vec![lge], vec![p], d)
}
