//! Principle symbols of the company library: pump, valves,
//! damper and expansion vessel as they are drawn in heating and ventilation principle diagrams, with
//! named connection points.
//!
//! Made like EWF's own HLVAC symbols (`HLK-Technik.ewl`): a device without role and family, no text
//! fields, a port for every pipe/duct connection. Pipes are thick lines (2 pt), outlines 1 pt,
//! white filled bodies. Flow runs from left to right where a symbol has a direction.
//!
//! The names of the points are not in the symbol file (the format has none), they are in the port
//! table ([`crate::principle::ports`], [`principle_ports`]). Texts (AKS, designation, article) are not part of
//! these symbols: they come as a text group beside the placed symbol (plan E4).

use super::sketch::{self, port, Sketch, WHITE};
use crate::principle::ports::PortName;
use kxmodel::symbol::{Area, Filling, SymbolDefinition};
use kxmodel::{Role, P};

/// A text of the drawing: where, how big, what.
pub(crate) type Label = (Area, f64, &'static str);

/// Thick pipe lines (2 pt, square ends), then the pen for outlines and white fills.
pub(crate) fn pipes(segments: &[(P, P)]) -> Sketch {
    let mut s = Sketch::new();
    s.cap(2).width(2.0);
    for (a, b) in segments {
        s.line(*a, *b);
    }
    s.cap(1).width(1.0).fill(WHITE);
    s
}

/// Two triangles meeting at the origin, left and right (the body of a valve).
pub(crate) fn bowtie(s: &mut Sketch) {
    s.polygon(&[[0.0, 0.0], [-12.0, 8.0], [-12.0, -8.0]]).polygon(&[[0.0, 0.0], [12.0, 8.0], [12.0, -8.0]]);
}

/// Actuator on top of a valve or damper: stem from `base` upward, a box with "M" (the label).
pub(crate) fn actuator(s: &mut Sketch, base: f64) -> Label {
    s.line([0.0, base], [0.0, base + 8.0]).rect(-9.0, base + 8.0, 18.0, 12.0);
    ([-3.5, base + 8.0, 9.0, 12.0], 11.0, "M")
}

/// A principle symbol: the drawing with its texts after it, the frame as given, a port at every connection point.
pub(crate) fn symbol(id: &str, name: &str, mut s: Sketch, texts: Vec<Label>, frame: [f64; 4], ports: Vec<P>) -> SymbolDefinition {
    for (area, size, t) in texts {
        s.text(area, size, t);
    }
    let mut d = sketch::device(id, name, Role::Other, "", "");
    (d.frame, d.drawing, d.ports) = (frame, s.drawing, ports.into_iter().map(port).collect());
    sketch::finish(d)
}

/// The principle symbols: (item number, symbol).
pub fn symbols() -> Vec<(&'static str, SymbolDefinition)> {
    let mut v: Vec<(&'static str, SymbolDefinition)> = Vec::new();

    // pump: circle with a triangle towards the discharge
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    s.oval(-12.0, -12.0, 24.0, 24.0);
    s.polygon(&[[-7.0, -7.0], [7.0, 0.0], [-7.0, 7.0]]);
    v.push(("001", symbol("FHP001", "Pumpe", s, vec![], [-21.0, -13.0, 42.0, 26.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // shut-off valve
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    bowtie(&mut s);
    v.push(("002", symbol("FHP002", "Absperrarmatur", s, vec![], [-21.0, -9.0, 42.0, 18.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // check valve: triangle towards the flow with a bar
    let mut s = pipes(&[([-20.0, 0.0], [-8.0, 0.0]), ([8.0, 0.0], [20.0, 0.0]), ([8.0, -8.0], [8.0, 8.0])]);
    s.polygon(&[[-8.0, -8.0], [8.0, 0.0], [-8.0, 8.0]]);
    v.push(("003", symbol("FHP003", "Rückschlagventil", s, vec![], [-21.0, -9.0, 42.0, 18.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // balancing valve: shut-off valve with an arrow across
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    bowtie(&mut s);
    s.line([-9.0, -13.0], [9.0, 13.0]);
    s.line([9.0, 13.0], [3.0, 11.0]);
    s.line([9.0, 13.0], [8.0, 7.0]);
    v.push(("004", symbol("FHP004", "Strangregulierventil", s, vec![], [-21.0, -14.0, 42.0, 28.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // control valve, 2-way, with actuator
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    bowtie(&mut s);
    let m = actuator(&mut s, 0.0);
    v.push(("005", symbol("FHP005", "Regelventil 2-Weg mit Stellantrieb", s, vec![m], [-21.0, -9.0, 42.0, 38.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // control valve, 3-way, with actuator: A left, B right, AB below
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0]), ([0.0, -13.0], [0.0, -20.0])]);
    bowtie(&mut s);
    s.polygon(&[[0.0, 0.0], [-8.0, -12.0], [8.0, -12.0]]);
    let m = actuator(&mut s, 0.0);
    v.push(("006", symbol("FHP006", "Dreiwegventil mit Stellantrieb", s, vec![m], [-21.0, -21.0, 42.0, 50.0], vec![[-20.0, 0.0], [20.0, 0.0], [0.0, -20.0]])));

    // expansion vessel: circle with membrane, connection below
    let mut s = pipes(&[([0.0, 0.0], [0.0, -8.0])]);
    s.oval(-12.0, 0.0, 24.0, 24.0);
    s.line([-12.0, 12.0], [12.0, 12.0]);
    v.push(("007", symbol("FHP007", "Ausdehnungsgefäss", s, vec![], [-13.0, -9.0, 26.0, 34.0], vec![[0.0, -8.0]])));

    // damper with actuator: duct connections left and right
    let mut s = pipes(&[([-20.0, 0.0], [-8.0, 0.0]), ([8.0, 0.0], [20.0, 0.0])]);
    s.rect(-8.0, -10.0, 16.0, 20.0);
    s.line([-6.0, -8.0], [6.0, 8.0]);
    let m = actuator(&mut s, 10.0);
    v.push(("008", symbol("FHP008", "Luftklappe mit Antrieb", s, vec![m], [-21.0, -11.0, 42.0, 50.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // double pump (twin pump): one casing, two triangles towards the discharge, one above the other
    let mut s = pipes(&[([-20.0, 0.0], [-16.0, 0.0]), ([16.0, 0.0], [20.0, 0.0])]);
    s.oval(-16.0, -16.0, 32.0, 32.0);
    s.polygon(&[[-6.0, 2.0], [6.0, 7.5], [-6.0, 13.0]]);
    s.polygon(&[[-6.0, -13.0], [6.0, -7.5], [-6.0, -2.0]]);
    v.push(("009", symbol("FHP009", "Doppelpumpe", s, vec![], [-21.0, -17.0, 42.0, 34.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // safety valve: inlet below, spring above, outlet to the right
    let mut s = pipes(&[([0.0, -20.0], [0.0, -12.0]), ([6.0, 0.0], [20.0, 0.0])]);
    s.polygon(&[[0.0, 0.0], [-8.0, -12.0], [8.0, -12.0]]);
    s.line([0.0, 0.0], [0.0, 3.0]);
    for seg in [([0.0, 3.0], [-4.0, 6.0]), ([-4.0, 6.0], [4.0, 10.0]), ([4.0, 10.0], [-4.0, 14.0]), ([-4.0, 14.0], [4.0, 18.0]), ([4.0, 18.0], [0.0, 21.0])] {
        s.line(seg.0, seg.1);
    }
    s.line([-6.0, 21.0], [6.0, 21.0]);
    v.push(("010", symbol("FHP010", "Sicherheitsventil", s, vec![], [-9.0, -21.0, 30.0, 43.0], vec![[0.0, -20.0], [20.0, 0.0]])));

    // heat pump: box with "WP", source on the left, heating on the right
    let mut s = pipes(&[([-30.0, 10.0], [-20.0, 10.0]), ([-30.0, -10.0], [-20.0, -10.0]), ([20.0, 10.0], [30.0, 10.0]), ([20.0, -10.0], [30.0, -10.0])]);
    s.rect(-20.0, -20.0, 40.0, 40.0);
    let wp = ([-9.0, -6.0, 18.0, 12.0], 12.0, "WP");
    v.push(("011", symbol("FHP011", "Wärmepumpe", s, vec![wp], [-31.0, -21.0, 62.0, 42.0], vec![[-30.0, 10.0], [-30.0, -10.0], [30.0, 10.0], [30.0, -10.0]])));

    // fire damper: damper with actuator and "BSK" below
    let mut s = pipes(&[([-20.0, 0.0], [-8.0, 0.0]), ([8.0, 0.0], [20.0, 0.0])]);
    s.rect(-8.0, -10.0, 16.0, 20.0);
    s.line([-6.0, -8.0], [6.0, 8.0]);
    s.line([-8.0, 0.0], [8.0, 0.0]);
    let m = actuator(&mut s, 10.0);
    let bsk = ([-10.0, -23.0, 20.0, 11.0], 10.0, "BSK");
    v.push(("012", symbol("FHP012", "Brandschutzklappe", s, vec![m, bsk], [-21.0, -24.0, 42.0, 63.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // heat recovery, plate type: crossed square, two air streams (supply on top, exhaust below)
    let mut s = pipes(&[([-25.0, 8.0], [-15.0, 8.0]), ([15.0, 8.0], [25.0, 8.0]), ([-25.0, -8.0], [-15.0, -8.0]), ([15.0, -8.0], [25.0, -8.0])]);
    s.rect(-15.0, -15.0, 30.0, 30.0);
    s.line([-15.0, -15.0], [15.0, 15.0]);
    s.line([-15.0, 15.0], [15.0, -15.0]);
    v.push(("013", symbol("FHP013", "Wärmerückgewinnung Plattentauscher", s, vec![], [-26.0, -16.0, 52.0, 32.0], vec![[-25.0, 8.0], [25.0, 8.0], [25.0, -8.0], [-25.0, -8.0]])));

    // heat recovery, rotary: wheel with hub, same connections
    let mut s = pipes(&[([-25.0, 8.0], [-14.0, 8.0]), ([14.0, 8.0], [25.0, 8.0]), ([-25.0, -8.0], [-14.0, -8.0]), ([14.0, -8.0], [25.0, -8.0])]);
    s.oval(-15.0, -15.0, 30.0, 30.0);
    s.line([0.0, -15.0], [0.0, 15.0]);
    s.fill(Filling::Solid);
    s.oval(-2.0, -2.0, 4.0, 4.0);
    v.push(("014", symbol("FHP014", "Wärmerückgewinnung Rotor", s, vec![], [-26.0, -16.0, 52.0, 32.0], vec![[-25.0, 8.0], [25.0, 8.0], [25.0, -8.0], [-25.0, -8.0]])));

    // CO2 sensor: stem to the measuring point, round body with "CO2"
    let mut s = pipes(&[([0.0, 0.0], [0.0, 8.0])]);
    s.oval(-11.0, 8.0, 22.0, 22.0);
    let co2 = ([-9.0, 15.5, 18.0, 8.0], 8.0, "CO2");
    v.push(("015", symbol("FHP015", "CO2-Fühler", s, vec![co2], [-12.0, -1.0, 24.0, 32.0], vec![[0.0, 0.0]])));

    // FHP016 and up: principle_more.rs
    v.extend(crate::library::principle_more::symbols());
    v
}

/// Heat recovery: the supply stream on top (outdoor air in, supply air out), the exhaust below.
fn heat_recovery() -> Vec<PortName> {
    let n = |pt: [f64; 2], name: &str| PortName { pt, name: name.into() };
    vec![n([-25.0, 8.0], "Aussenluft"), n([25.0, 8.0], "Zuluft"), n([25.0, -8.0], "Abluft"), n([-25.0, -8.0], "Fortluft")]
}

/// Names of the points: (symbol id, names). The point positions are those of [`symbols`].
pub fn principle_ports() -> Vec<(String, Vec<PortName>)> {
    let n = |pt: [f64; 2], name: &str| PortName { pt, name: name.into() };
    let two = |a: &str, b: &str| vec![n([-20.0, 0.0], a), n([20.0, 0.0], b)];
    let mut out = vec![
        ("FHP001".into(), two("Saug", "Druck")),
        ("FHP002".into(), two("1", "2")),
        ("FHP003".into(), two("Eintritt", "Austritt")),
        ("FHP004".into(), two("1", "2")),
        ("FHP005".into(), two("1", "2")),
        ("FHP006".into(), vec![n([-20.0, 0.0], "A"), n([20.0, 0.0], "B"), n([0.0, -20.0], "AB")]),
        ("FHP007".into(), vec![n([0.0, -8.0], "Anschluss")]),
        ("FHP008".into(), two("Eintritt", "Austritt")),
        ("FHP009".into(), two("Saug", "Druck")),
        ("FHP010".into(), vec![n([0.0, -20.0], "Eintritt"), n([20.0, 0.0], "Austritt")]),
        ("FHP011".into(), vec![n([-30.0, 10.0], "Quelle Ein"), n([-30.0, -10.0], "Quelle Aus"), n([30.0, 10.0], "Vorlauf"), n([30.0, -10.0], "Rücklauf")]),
        ("FHP012".into(), two("Eintritt", "Austritt")),
        ("FHP013".into(), heat_recovery()),
        ("FHP014".into(), heat_recovery()),
        ("FHP015".into(), vec![n([0.0, 0.0], "Messstelle")]),
    ];
    out.extend(crate::library::principle_more::principle_ports());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_symbol_has_named_ports_at_its_own_points() {
        let names = principle_ports();
        assert_eq!(names.len(), symbols().len());
        for (_, def) in symbols() {
            let n = names.iter().find(|n| n.0 == def.id).unwrap_or_else(|| panic!("{} has no names", def.id));
            assert_eq!(n.1.len(), def.ports.len(), "{}", def.id);
            for (p, name) in def.ports.iter().zip(&n.1) {
                assert_eq!(p.at, name.pt, "{}: name {} not at its point", def.id, name.name);
            }
            // like EWF's HLK symbols: a device without role and family, ports, no text fields and no pins
            assert_eq!((def.role, def.family.as_str(), def.device), (Role::Other, "", true), "{}", def.id);
            assert!(def.fields.is_empty() && def.pins.is_empty(), "{}", def.id);
        }
    }

    #[test]
    fn every_symbol_has_a_drawing() {
        for (_, def) in symbols() {
            assert!(def.drawing.len() >= 3, "{}: {} shapes", def.id, def.drawing.len());
        }
    }
}
