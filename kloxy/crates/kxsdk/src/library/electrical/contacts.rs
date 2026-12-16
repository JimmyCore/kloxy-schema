//! Contacts and push buttons: make, break, changeover, main contact, overcurrent contact, push button, emergency stop.

use super::draw::{feld, pin_r, spec, DASH, P};
use crate::library::sketch::Sketch;
use kxmodel::symbol::{SymbolDefinition, TextField};
use kxmodel::{Field, Role};

/// Kind of a switching element.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Glied {
    /// make contact (EWF `NC`)
    Schliesser,
    /// break contact (EWF `NO`)
    Oeffner,
}

/// A vertical switching element at `x` between y = 0 and −40: leads, moving contact, for the break contact the
/// stop. Returns the middle of the moving contact (for the linkage).
fn glied(s: &mut Sketch, x: f64, art: Glied) -> P {
    s.line([x, 0.0], [x, -10.0]).line([x, -30.0], [x, -40.0]);
    match art {
        Glied::Schliesser => {
            s.line([x, -30.0], [x - 7.0, -12.0]);
            [x - 3.5, -21.0]
        }
        Glied::Oeffner => {
            // stop on the left so the number on the right stays free
            s.line([x, -10.0], [x - 6.0, -10.0]).line([x, -30.0], [x - 8.0, -8.0]);
            [x - 4.0, -19.0]
        }
    }
}

fn kontakt_felder(x: f64) -> Vec<TextField> {
    vec![feld(Field::Tag, [x - 57.0, -32.0, 50.0, 18.0], 18.0, 2), feld(Field::Location, [x - 52.0, -47.0, 45.0, 15.0], 15.0, 2)]
}

/// Auxiliary or relay contact (make or break, family `Kon_NC` or `Kon_NO`) with the numbers `a` at the top, `b` at the
/// bottom.
pub(super) fn kontakt(id: &str, name: &str, family: &str, art: Glied, a: &str, b: &str) -> SymbolDefinition {
    let mut s = Sketch::new();
    glied(&mut s, 0.0, art);
    spec(id, name, Role::Linked, family, "", s, kontakt_felder(0.0), vec![pin_r(a, 0.0, 0.0, -12.0), pin_r(b, 0.0, -40.0, -3.0)], [-8.0, -40.0, 17.0, 40.0])
}

/// Changeover: common pin 11 at the top, break 12 at the bottom, make 14 bottom right.
pub(super) fn umschalter() -> SymbolDefinition {
    let mut s = Sketch::new();
    s.line([0.0, 0.0], [0.0, -10.0])
        .line([0.0, -10.0], [7.0, -28.0])
        .line([0.0, -40.0], [0.0, -28.0])
        .line([0.0, -28.0], [6.0, -28.0])
        .line([20.0, -40.0], [20.0, -24.0])
        .line([20.0, -24.0], [13.0, -24.0]);
    let pins = vec![pin_r("11", 0.0, 0.0, -12.0), pin_r("12", 0.0, -40.0, -3.0), pin_r("14", 20.0, -40.0, -3.0)];
    spec("FE1003", "Umschalter", Role::Linked, "Kon_NS", "", s, kontakt_felder(0.0), pins, [-2.0, -40.0, 24.0, 40.0])
}

/// Main contact 3-pole (contactor): three make contacts at x = −20, 0, 20, linkage across.
pub(super) fn hauptkontakt() -> SymbolDefinition {
    let mut s = Sketch::new();
    let mitten: Vec<P> = [-20.0, 0.0, 20.0].into_iter().map(|x| glied(&mut s, x, Glied::Schliesser)).collect();
    s.dashed(&DASH).line(mitten[0], mitten[2]).solid();
    let mut pins = Vec::new();
    for (k, x) in [-20.0, 0.0, 20.0].iter().enumerate() {
        pins.push(pin_r(&format!("{}", 2 * k + 1), *x, 0.0, -12.0));
        pins.push(pin_r(&format!("{}", 2 * k + 2), *x, -40.0, -3.0));
    }
    spec("FE1004", "Hauptkontakt 3-pol.", Role::Linked, "Kon_3L", "", s, kontakt_felder(-20.0), pins, [-28.0, -40.0, 50.0, 40.0])
}

/// Auxiliary contact of the motor protection (overcurrent, make 97/98): make contact with a release sign on the left.
pub(super) fn ueberstrom_schliesser() -> SymbolDefinition {
    let mut s = Sketch::new();
    let m = glied(&mut s, 0.0, Glied::Schliesser);
    // thermal release: small bracket, linked to the moving contact by a dashed line
    s.path(&[[-20.0, -21.0], [-16.0, -21.0], [-16.0, -16.0], [-11.0, -16.0], [-11.0, -21.0]]);
    s.dashed(&DASH).line([-11.0, -21.0], m).solid();
    spec("FE1005", "Überstrom Schliesser", Role::Linked, "Kon_SC", "", s, kontakt_felder(-14.0), vec![pin_r("97", 0.0, 0.0, -12.0), pin_r("98", 0.0, -40.0, -3.0)], [-21.0, -40.0, 30.0, 40.0])
}

/// Push button (make or break): switching element with a push button on the left, dashed link.
pub(super) fn taster(id: &str, name: &str, typ: &str, art: Glied, a: &str, b: &str) -> SymbolDefinition {
    let mut s = Sketch::new();
    let m = glied(&mut s, 0.0, art);
    let y = m[1];
    s.line([-20.0, y - 5.0], [-20.0, y + 5.0]).line([-20.0, y - 5.0], [-23.0, y - 5.0]).line([-20.0, y + 5.0], [-23.0, y + 5.0]);
    s.dashed(&DASH).line([-20.0, y], m).solid();
    let fields = vec![feld(Field::Tag, [-77.0, -32.0, 50.0, 18.0], 18.0, 2), feld(Field::Place, [-72.0, -47.0, 45.0, 15.0], 15.0, 2), feld(Field::Type, [-82.0, -59.0, 55.0, 12.0], 12.0, 2)];
    spec(id, name, Role::Main, "Kon_S", typ, s, fields, vec![pin_r(a, 0.0, 0.0, -12.0), pin_r(b, 0.0, -40.0, -3.0)], [-24.0, -40.0, 33.0, 40.0])
}

/// Emergency stop (IEC 60417-5638, graphical symbol after IEC 60617): break 11/12 with a mushroom button on the left (half circle) and
/// latching (notch on the linkage), dashed link to the moving contact.
pub(super) fn not_halt() -> SymbolDefinition {
    let mut s = Sketch::new();
    let m = glied(&mut s, 0.0, Glied::Oeffner);
    let y = m[1];
    // mushroom head: flat side towards the switching element, rounded outwards
    let r = 7.0;
    let arc: Vec<P> = (0..=8).map(|k| std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * k as f64 / 8.0).map(|a| [-20.0 + r * a.cos(), y + r * a.sin()]).collect();
    s.line([-20.0, y + r], [-20.0, y - r]);
    s.path(&arc);
    // latching: small notch under the linkage
    s.line([-15.0, y], [-13.0, y - 3.0]).line([-13.0, y - 3.0], [-11.0, y]);
    s.dashed(&DASH).line([-20.0, y], m).solid();
    let fields = vec![feld(Field::Tag, [-82.0, -32.0, 50.0, 18.0], 18.0, 2), feld(Field::Place, [-77.0, -47.0, 45.0, 15.0], 15.0, 2), feld(Field::Type, [-87.0, -59.0, 55.0, 12.0], 12.0, 2)];
    spec("FES003", "Not-Halt", Role::Main, "Kon_S", "<SNH>", s, fields, vec![pin_r("11", 0.0, 0.0, -12.0), pin_r("12", 0.0, -40.0, -3.0)], [-28.0, -40.0, 37.0, 40.0])
}
