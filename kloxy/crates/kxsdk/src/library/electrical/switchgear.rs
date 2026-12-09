//! Protection and isolating devices: motor protection switch, isolating switch, miniature circuit breaker.

use super::draw::{feld, line, pin_r, rect, spec, DURCH, LEER, STRICH, WEISS};
use kxewf::symwrite::{DrawText, FieldSpec, SymbolSpec};

/// One pole of a switching device between `top` (pin at the top, y = 0) and `bottom`: lead, fixed
/// contact with a sign (cross = circuit breaker, bar = isolator), open moving contact.
fn pol(x: f64, bottom: f64, mark: Mark) -> Vec<String> {
    let mut s = vec![line([x, 0.0], [x, -10.0]), line([x, bottom + 10.0], [x, bottom]), line([x, bottom + 10.0], [x - 6.0, -11.0])];
    match mark {
        Mark::Kreuz => s.extend([line([x - 3.0, -7.0], [x + 3.0, -13.0]), line([x - 3.0, -13.0], [x + 3.0, -7.0])]),
        Mark::Trenner => s.push(line([x - 3.5, -10.0], [x + 3.5, -10.0])),
        Mark::Keins => {}
    }
    s
}
#[derive(Clone, Copy)]
enum Mark {
    Kreuz,
    Trenner,
    Keins,
}

/// Mechanical linkage (dashed) across the poles to the actuator on the left at `x_hand`.
fn wirklinie(y: f64, x_hand: f64, x_end: f64) -> Vec<String> {
    vec![STRICH.into(), line([x_hand + 4.0, y], [x_end, y]), DURCH.into()]
}

/// Manual actuator on the left: small handle (box with lever).
fn handantrieb(x: f64, y: f64) -> Vec<String> {
    vec![line([x, y - 5.0], [x, y + 5.0]), line([x - 5.0, y + 5.0], [x, y + 5.0]), line([x - 5.0, y - 5.0], [x, y - 5.0])]
}

/// Motor protection switch 3-pole: circuit breaker poles, below them the releases (thermal and magnetic).
pub(super) fn motorschutz() -> SymbolSpec {
    let xs = [-20.0, 0.0, 20.0];
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    for x in xs {
        s.extend(pol(x, -32.0, Mark::Kreuz));
        s.push(line([x, -32.0], [x, -44.0]));
        s.push(line([x, -58.0], [x, -70.0]));
    }
    s.extend([WEISS.to_string(), rect(-28.0, -58.0, 56.0, 14.0), LEER.into()]);
    s.extend(wirklinie(-22.0, -40.0, 18.0));
    s.extend(handantrieb(-40.0, -22.0));
    s.extend([STRICH.into(), line([-34.0, -51.0], [-28.0, -51.0]), line([-34.0, -51.0], [-34.0, -22.0]), DURCH.into()]);
    let texts = vec![DrawText { rect: [-26.0, -57.0, 52.0, 12.0], size: 9.0, text: "I>   ϑ".into() }];
    let fields = vec![
        feld("sKen", [-105.0, -32.0, 50.0, 18.0], 18.0, 2),
        feld("sTyp", [-100.0, -59.0, 55.0, 12.0], 12.0, 2),
        FieldSpec { sample: "A".into(), ..feld("sTx1", [-100.0, -47.0, 45.0, 15.0], 15.0, 2) },
    ];
    let mut pins = Vec::new();
    for (k, x) in xs.iter().enumerate() {
        pins.push(pin_r(&format!("{}", 2 * k + 1), *x, 0.0, -12.0));
        pins.push(pin_r(&format!("{}", 2 * k + 2), *x, -70.0, -4.0));
    }
    pins.sort_by_key(|p| p.name.parse::<u32>().unwrap_or(0));
    spec("FEQ001", "Motorschutzschalter", "MKon_Q", "<QMS3L>", s, texts, fields, pins, [-46.0, -70.0, 74.0, 70.0])
}

/// Isolating switch 3-pole: switching elements with isolating function, manual actuator.
pub(super) fn trennschalter() -> SymbolSpec {
    let xs = [-20.0, 0.0, 20.0];
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    for x in xs {
        s.extend(pol(x, -40.0, Mark::Trenner));
    }
    s.extend(wirklinie(-20.0, -36.0, 18.0));
    s.extend(handantrieb(-36.0, -20.0));
    let fields = vec![feld("sKen", [-95.0, -32.0, 50.0, 18.0], 18.0, 2), feld("sOrt", [-90.0, -47.0, 45.0, 15.0], 15.0, 2), feld("sTyp", [-85.0, -59.0, 55.0, 12.0], 12.0, 2)];
    let mut pins = Vec::new();
    for (k, x) in xs.iter().enumerate() {
        pins.push(pin_r(&format!("{}", 2 * k + 1), *x, 0.0, -11.0));
    }
    for (k, x) in xs.iter().enumerate() {
        pins.push(pin_r(&format!("{}", 2 * k + 2), *x, -40.0, -4.0));
    }
    spec("FEQ002", "Trennschalter", "MGer_Q", "<QT3L>", s, vec![], fields, pins, [-42.0, -40.0, 64.0, 40.0])
}

/// Miniature circuit breaker: `pole` circuit breaker poles at x = 0, 20 … (with 1L only x = 0), plus
/// optionally a switched neutral on the right (1LN).
pub(super) fn ls(id: &str, name: &str, typ: &str, xs: &[f64], n_bei: Option<f64>, fields: Vec<FieldSpec>) -> SymbolSpec {
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    for &x in xs {
        s.extend(pol(x, -40.0, Mark::Kreuz));
    }
    if let Some(x) = n_bei {
        s.extend(pol(x, -40.0, Mark::Keins));
    }
    let rechts = n_bei.unwrap_or(*xs.last().unwrap()) - 2.0;
    let links = xs[0];
    s.extend(wirklinie(-20.0, links - 16.0, rechts));
    s.extend(handantrieb(links - 16.0, -20.0));
    let mut pins = Vec::new();
    let mut nr = 1;
    for &x in xs.iter().chain(n_bei.iter()) {
        pins.push(pin_r(&nr.to_string(), x, 0.0, -12.0));
        pins.push(pin_r(&(nr + 1).to_string(), x, -40.0, -3.0));
        nr += 2;
    }
    let right = n_bei.unwrap_or(*xs.last().unwrap());
    spec(id, name, "MGer_F", typ, s, vec![], fields, pins, [links - 22.0, -40.0, right - links + 24.0, 40.0])
}
