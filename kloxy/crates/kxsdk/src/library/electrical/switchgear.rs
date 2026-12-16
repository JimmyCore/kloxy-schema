//! Protection and isolating devices: motor protection switch, isolating switch, miniature circuit breaker.

use super::draw::{feld, pin_r, spec, DASH};
use crate::library::sketch::{sample, Sketch, WHITE};
use kxmodel::symbol::{Filling, SymbolDefinition, TextField};
use kxmodel::{Field, Role};

/// One pole of a switching device between `top` (pin at the top, y = 0) and `bottom`: lead, fixed
/// contact with a sign (cross = circuit breaker, bar = isolator), open moving contact.
fn pol(s: &mut Sketch, x: f64, bottom: f64, mark: Mark) {
    s.line([x, 0.0], [x, -10.0]).line([x, bottom + 10.0], [x, bottom]).line([x, bottom + 10.0], [x - 6.0, -11.0]);
    match mark {
        Mark::Kreuz => {
            s.line([x - 3.0, -7.0], [x + 3.0, -13.0]).line([x - 3.0, -13.0], [x + 3.0, -7.0]);
        }
        Mark::Trenner => {
            s.line([x - 3.5, -10.0], [x + 3.5, -10.0]);
        }
        Mark::Keins => {}
    }
}
#[derive(Clone, Copy)]
enum Mark {
    Kreuz,
    Trenner,
    Keins,
}

/// Mechanical linkage (dashed) across the poles to the actuator on the left at `x_hand`.
fn wirklinie(s: &mut Sketch, y: f64, x_hand: f64, x_end: f64) {
    s.dashed(&DASH).line([x_hand + 4.0, y], [x_end, y]).solid();
}

/// Manual actuator on the left: small handle (box with lever).
fn handantrieb(s: &mut Sketch, x: f64, y: f64) {
    s.line([x, y - 5.0], [x, y + 5.0]).line([x - 5.0, y + 5.0], [x, y + 5.0]).line([x - 5.0, y - 5.0], [x, y - 5.0]);
}

/// Motor protection switch 3-pole: circuit breaker poles, below them the releases (thermal and magnetic).
pub(super) fn motorschutz() -> SymbolDefinition {
    let xs = [-20.0, 0.0, 20.0];
    let mut s = Sketch::new();
    for x in xs {
        pol(&mut s, x, -32.0, Mark::Kreuz);
        s.line([x, -32.0], [x, -44.0]).line([x, -58.0], [x, -70.0]);
    }
    s.fill(WHITE).rect(-28.0, -58.0, 56.0, 14.0).fill(Filling::Clear);
    wirklinie(&mut s, -22.0, -40.0, 18.0);
    handantrieb(&mut s, -40.0, -22.0);
    s.dashed(&DASH).line([-34.0, -51.0], [-28.0, -51.0]).line([-34.0, -51.0], [-34.0, -22.0]).solid();
    s.text([-26.0, -57.0, 52.0, 12.0], 9.0, "I>   ϑ");
    let fields =
        vec![feld(Field::Tag, [-105.0, -32.0, 50.0, 18.0], 18.0, 2), feld(Field::Type, [-100.0, -59.0, 55.0, 12.0], 12.0, 2), sample(feld(Field::Text(1), [-100.0, -47.0, 45.0, 15.0], 15.0, 2), "A")];
    let mut pins = Vec::new();
    for (k, x) in xs.iter().enumerate() {
        pins.push(pin_r(&format!("{}", 2 * k + 1), *x, 0.0, -12.0));
        pins.push(pin_r(&format!("{}", 2 * k + 2), *x, -70.0, -4.0));
    }
    pins.sort_by_key(|p| p.name.parse::<u32>().unwrap_or(0));
    spec("FEQ001", "Motorschutzschalter", Role::Main, "Kon_Q", "<QMS3L>", s, fields, pins, [-46.0, -70.0, 74.0, 70.0])
}

/// Isolating switch 3-pole: switching elements with isolating function, manual actuator.
pub(super) fn trennschalter() -> SymbolDefinition {
    let xs = [-20.0, 0.0, 20.0];
    let mut s = Sketch::new();
    for x in xs {
        pol(&mut s, x, -40.0, Mark::Trenner);
    }
    wirklinie(&mut s, -20.0, -36.0, 18.0);
    handantrieb(&mut s, -36.0, -20.0);
    let fields = vec![feld(Field::Tag, [-95.0, -32.0, 50.0, 18.0], 18.0, 2), feld(Field::Place, [-90.0, -47.0, 45.0, 15.0], 15.0, 2), feld(Field::Type, [-85.0, -59.0, 55.0, 12.0], 12.0, 2)];
    let mut pins = Vec::new();
    for (k, x) in xs.iter().enumerate() {
        pins.push(pin_r(&format!("{}", 2 * k + 1), *x, 0.0, -11.0));
    }
    for (k, x) in xs.iter().enumerate() {
        pins.push(pin_r(&format!("{}", 2 * k + 2), *x, -40.0, -4.0));
    }
    spec("FEQ002", "Trennschalter", Role::Main, "Ger_Q", "<QT3L>", s, fields, pins, [-42.0, -40.0, 64.0, 40.0])
}

/// Miniature circuit breaker: `pole` circuit breaker poles at x = 0, 20 … (with 1L only x = 0), plus
/// optionally a switched neutral on the right (1LN).
pub(super) fn ls(id: &str, name: &str, typ: &str, xs: &[f64], n_bei: Option<f64>, fields: Vec<TextField>) -> SymbolDefinition {
    let mut s = Sketch::new();
    for &x in xs {
        pol(&mut s, x, -40.0, Mark::Kreuz);
    }
    if let Some(x) = n_bei {
        pol(&mut s, x, -40.0, Mark::Keins);
    }
    let rechts = n_bei.unwrap_or(*xs.last().unwrap()) - 2.0;
    let links = xs[0];
    wirklinie(&mut s, -20.0, links - 16.0, rechts);
    handantrieb(&mut s, links - 16.0, -20.0);
    let mut pins = Vec::new();
    let mut nr = 1;
    for &x in xs.iter().chain(n_bei.iter()) {
        pins.push(pin_r(&nr.to_string(), x, 0.0, -12.0));
        pins.push(pin_r(&(nr + 1).to_string(), x, -40.0, -3.0));
        nr += 2;
    }
    let right = n_bei.unwrap_or(*xs.last().unwrap());
    spec(id, name, Role::Main, "Ger_F", typ, s, fields, pins, [links - 22.0, -40.0, right - links + 24.0, 40.0])
}
