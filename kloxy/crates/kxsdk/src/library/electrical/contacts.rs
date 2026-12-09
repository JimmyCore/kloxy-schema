//! Contacts and push buttons: make, break, changeover, main contact, overcurrent contact, push button, emergency stop.

use super::draw::{feld, line, pin_r, spec, DURCH, P, STRICH};
use kxewf::symwrite::{FieldSpec, SymbolSpec};

/// Kind of a switching element.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Glied {
    /// make contact (EWF `NC`)
    Schliesser,
    /// break contact (EWF `NO`)
    Oeffner,
}

/// A vertical switching element at `x` between y = 0 and −40: leads, moving contact, for the break contact the
/// stop. Returns the drawing and the middle of the moving contact (for the linkage).
fn glied(x: f64, art: Glied) -> (Vec<String>, P) {
    let mut s = vec![line([x, 0.0], [x, -10.0]), line([x, -30.0], [x, -40.0])];
    match art {
        Glied::Schliesser => {
            s.push(line([x, -30.0], [x - 7.0, -12.0]));
            (s, [x - 3.5, -21.0])
        }
        Glied::Oeffner => {
            // stop on the left so the number on the right stays free
            s.push(line([x, -10.0], [x - 6.0, -10.0]));
            s.push(line([x, -30.0], [x - 8.0, -8.0]));
            (s, [x - 4.0, -19.0])
        }
    }
}

fn kontakt_felder(x: f64) -> Vec<FieldSpec> {
    vec![feld("sKen", [x - 57.0, -32.0, 50.0, 18.0], 18.0, 2), feld("sLge", [x - 52.0, -47.0, 45.0, 15.0], 15.0, 2)]
}

/// Auxiliary or relay contact (make or break) with the numbers `a` at the top, `b` at the bottom.
pub(super) fn kontakt(id: &str, name: &str, kind: &str, art: Glied, a: &str, b: &str) -> SymbolSpec {
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    s.extend(glied(0.0, art).0);
    spec(id, name, kind, "", s, vec![], kontakt_felder(0.0), vec![pin_r(a, 0.0, 0.0, -12.0), pin_r(b, 0.0, -40.0, -3.0)], [-8.0, -40.0, 17.0, 40.0])
}

/// Changeover: common pin 11 at the top, break 12 at the bottom, make 14 bottom right.
pub(super) fn umschalter() -> SymbolSpec {
    let s = vec![
        "lcaps 1".to_string(),
        "ljoin 1".into(),
        "lsize 1".into(),
        line([0.0, 0.0], [0.0, -10.0]),
        line([0.0, -10.0], [7.0, -28.0]),
        line([0.0, -40.0], [0.0, -28.0]),
        line([0.0, -28.0], [6.0, -28.0]),
        line([20.0, -40.0], [20.0, -24.0]),
        line([20.0, -24.0], [13.0, -24.0]),
    ];
    let pins = vec![pin_r("11", 0.0, 0.0, -12.0), pin_r("12", 0.0, -40.0, -3.0), pin_r("14", 20.0, -40.0, -3.0)];
    spec("FE1003", "Umschalter", "LKon_NS", "", s, vec![], kontakt_felder(0.0), pins, [-2.0, -40.0, 24.0, 40.0])
}

/// Main contact 3-pole (contactor): three make contacts at x = −20, 0, 20, linkage across.
pub(super) fn hauptkontakt() -> SymbolSpec {
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    let mut mitten = Vec::new();
    for x in [-20.0, 0.0, 20.0] {
        let (g, m) = glied(x, Glied::Schliesser);
        s.extend(g);
        mitten.push(m);
    }
    s.extend([STRICH.into(), line(mitten[0], mitten[2]), DURCH.into()]);
    let mut pins = Vec::new();
    for (k, x) in [-20.0, 0.0, 20.0].iter().enumerate() {
        pins.push(pin_r(&format!("{}", 2 * k + 1), *x, 0.0, -12.0));
        pins.push(pin_r(&format!("{}", 2 * k + 2), *x, -40.0, -3.0));
    }
    spec("FE1004", "Hauptkontakt 3-pol.", "LKon_3L", "", s, vec![], kontakt_felder(-20.0), pins, [-28.0, -40.0, 50.0, 40.0])
}

/// Auxiliary contact of the motor protection (overcurrent, make 97/98): make contact with a release sign on the left.
pub(super) fn ueberstrom_schliesser() -> SymbolSpec {
    let (g, m) = glied(0.0, Glied::Schliesser);
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    s.extend(g);
    // thermal release: small bracket, linked to the moving contact by a dashed line
    s.extend([line([-20.0, -21.0], [-16.0, -21.0]), line([-16.0, -21.0], [-16.0, -16.0]), line([-16.0, -16.0], [-11.0, -16.0]), line([-11.0, -16.0], [-11.0, -21.0])]);
    s.extend([STRICH.into(), line([-11.0, -21.0], m), DURCH.into()]);
    spec("FE1005", "Überstrom Schliesser", "LKon_SC", "", s, vec![], kontakt_felder(-14.0), vec![pin_r("97", 0.0, 0.0, -12.0), pin_r("98", 0.0, -40.0, -3.0)], [-21.0, -40.0, 30.0, 40.0])
}

/// Push button (make or break): switching element with a push button on the left, dashed link.
pub(super) fn taster(id: &str, name: &str, typ: &str, art: Glied, a: &str, b: &str) -> SymbolSpec {
    let (g, m) = glied(0.0, art);
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    s.extend(g);
    let y = m[1];
    s.extend([line([-20.0, y - 5.0], [-20.0, y + 5.0]), line([-20.0, y - 5.0], [-23.0, y - 5.0]), line([-20.0, y + 5.0], [-23.0, y + 5.0])]);
    s.extend([STRICH.into(), line([-20.0, y], m), DURCH.into()]);
    let fields = vec![feld("sKen", [-77.0, -32.0, 50.0, 18.0], 18.0, 2), feld("sOrt", [-72.0, -47.0, 45.0, 15.0], 15.0, 2), feld("sTyp", [-82.0, -59.0, 55.0, 12.0], 12.0, 2)];
    spec(id, name, "MKon_S", typ, s, vec![], fields, vec![pin_r(a, 0.0, 0.0, -12.0), pin_r(b, 0.0, -40.0, -3.0)], [-24.0, -40.0, 33.0, 40.0])
}

/// Emergency stop (IEC 60417-5638, graphical symbol after IEC 60617): break 11/12 with a mushroom button on the left (half circle) and
/// latching (notch on the linkage), dashed link to the moving contact.
pub(super) fn not_halt() -> SymbolSpec {
    let (g, m) = glied(0.0, Glied::Oeffner);
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    s.extend(g);
    let y = m[1];
    // mushroom head: flat side towards the switching element, rounded outwards
    let r = 7.0;
    let arc: Vec<P> = (0..=8).map(|k| std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * k as f64 / 8.0).map(|a| [-20.0 + r * a.cos(), y + r * a.sin()]).collect();
    s.push(line([-20.0, y + r], [-20.0, y - r]));
    for w in arc.windows(2) {
        s.push(line(w[0], w[1]));
    }
    // latching: small notch under the linkage
    s.extend([line([-15.0, y], [-13.0, y - 3.0]), line([-13.0, y - 3.0], [-11.0, y])]);
    s.extend([STRICH.into(), line([-20.0, y], m), DURCH.into()]);
    let fields = vec![feld("sKen", [-82.0, -32.0, 50.0, 18.0], 18.0, 2), feld("sOrt", [-77.0, -47.0, 45.0, 15.0], 15.0, 2), feld("sTyp", [-87.0, -59.0, 55.0, 12.0], 12.0, 2)];
    spec("FES003", "Not-Halt", "MKon_S", "<SNH>", s, vec![], fields, vec![pin_r("11", 0.0, 0.0, -12.0), pin_r("12", 0.0, -40.0, -3.0)], [-28.0, -40.0, 37.0, 40.0])
}
