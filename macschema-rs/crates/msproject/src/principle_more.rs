//! More principle symbols of the company library (`principle`, ids FHP016 and up): boiler, storage,
//! heat exchanger, radiator, floor heating, manifold, strainer, vent, measuring devices, fan, air
//! heater and cooler, filter, humidifier, silencer, VAV box, chiller, sensors and a switch.
//!
//! Rules for all of them (like the first fifteen): every connection ends in a stub that reaches the
//! edge of the body, so a pipe that meets the connection point is flush with the symbol and never
//! runs into it; the points lie on a 10 pt grid from the origin, so the symbol can be put on a
//! 10 pt grid and its connections lie on it too; the body is filled white (the sheet shows through
//! nothing); pipes 2 pt, outlines 1 pt; no text fields (the text group beside the symbol comes from
//! `princlabel`).

use crate::ports::PortName;
use msformat::num::{fmt_nums, key_nums};
use msformat::symwrite::{DrawText, SymbolSpec};

type P = [f64; 2];

fn pt(x: f64, y: f64) -> String {
    format!("pt {}", fmt_nums(&[x, y]))
}

fn line(a: P, b: P) -> String {
    key_nums("Line", &[a[0], a[1], b[0], b[1]])
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> String {
    key_nums("Rect", &[x, y, w, h])
}

fn oval(x: f64, y: f64, w: f64, h: f64) -> String {
    key_nums("Oval", &[x, y, w, h])
}

fn poly(pts: &[P]) -> Vec<String> {
    let mut out = vec![format!("Poly {}", pts.len() + 1)];
    for p in pts.iter().chain(pts.first()) {
        out.push(pt(p[0], p[1]));
    }
    out.push("end".into());
    out
}

/// Pipe stubs (2 pt), then outlines of 1 pt with white fill.
fn pipes(segments: &[(P, P)]) -> Vec<String> {
    let mut out = vec!["lcaps 2".to_string(), "lsize 2".to_string()];
    out.extend(segments.iter().map(|s| line(s.0, s.1)));
    out.extend(["lcaps 1".to_string(), "lsize 1".to_string(), "fkind  8".to_string()]);
    out
}

/// A run of connected thin lines.
fn path(pts: &[P]) -> Vec<String> {
    pts.windows(2).map(|w| line(w[0], w[1])).collect()
}

fn bowtie() -> Vec<String> {
    let mut s = poly(&[[0.0, 0.0], [-12.0, 8.0], [-12.0, -8.0]]);
    s.extend(poly(&[[0.0, 0.0], [12.0, 8.0], [12.0, -8.0]]));
    s
}

fn text(rect: [f64; 4], size: f64, t: &str) -> DrawText {
    DrawText { rect, size, text: t.into() }
}

/// Actuator on top of a valve or damper: stem from `base` upward, a box with "M".
fn actuator(base: f64) -> (Vec<String>, DrawText) {
    (vec![line([0.0, base], [0.0, base + 8.0]), rect(-9.0, base + 8.0, 18.0, 12.0)], text([-3.5, base + 8.0, 9.0, 12.0], 11.0, "M"))
}

fn symbol(id: &str, name: &str, stream: Vec<String>, texts: Vec<DrawText>, frame: [f64; 4], ports: Vec<P>) -> SymbolSpec {
    SymbolSpec { id: id.into(), name: name.into(), frame, stream, texts, ports, ..Default::default() }
}

/// A measuring point: a stem to the measuring point at the origin, a round body with a letter.
fn gauge(id: &str, name: &str, letter: &str, size: f64) -> SymbolSpec {
    let mut s = pipes(&[([0.0, 0.0], [0.0, 8.0])]);
    s.push(oval(-11.0, 8.0, 22.0, 22.0));
    symbol(id, name, s, vec![text([-8.0, 14.0, 16.0, 10.0], size, letter)], [-12.0, -1.0, 24.0, 32.0], vec![[0.0, 0.0]])
}

/// Air connections left and right at the edge of a 24 x 40 body, water on top and below.
fn coil_ports() -> Vec<P> {
    vec![[-20.0, 0.0], [20.0, 0.0], [0.0, 30.0], [0.0, -30.0]]
}

fn coil(id: &str, name: &str, letter: &str) -> SymbolSpec {
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0]), ([0.0, 20.0], [0.0, 30.0]), ([0.0, -20.0], [0.0, -30.0])]);
    s.push(rect(-12.0, -20.0, 24.0, 40.0));
    s.extend(path(&[[-8.0, -14.0], [8.0, -7.0], [-8.0, 0.0], [8.0, 7.0], [-8.0, 14.0]]));
    // the letter stands outside the body, above the air outlet, so the coil stays clear
    symbol(id, name, s, vec![text([13.0, 3.0, 8.0, 10.0], 9.0, letter)], [-21.0, -31.0, 42.0, 62.0], coil_ports())
}

/// The principle symbols from FHP016: (item number, symbol).
pub fn symbols() -> Vec<(&'static str, SymbolSpec)> {
    let mut v: Vec<(&'static str, SymbolSpec)> = Vec::new();

    // boiler: square body with a flame, flow on top, return below
    let mut s = pipes(&[([0.0, 20.0], [0.0, 30.0]), ([0.0, -20.0], [0.0, -30.0])]);
    s.push(rect(-20.0, -20.0, 40.0, 40.0));
    s.extend(poly(&[[0.0, 12.0], [6.0, 2.0], [3.0, -1.0], [5.0, -10.0], [-5.0, -10.0], [-6.0, 0.0], [-2.0, 3.0]]));
    v.push(("016", symbol("FHP016", "Heizkessel", s, vec![], [-21.0, -31.0, 42.0, 62.0], vec![[0.0, 30.0], [0.0, -30.0]])));

    // hot water cylinder with a heating coil
    let mut s = pipes(&[([0.0, 20.0], [0.0, 30.0]), ([0.0, -20.0], [0.0, -30.0]), ([-20.0, 10.0], [-30.0, 10.0]), ([-20.0, -10.0], [-30.0, -10.0])]);
    s.push(rect(-20.0, -20.0, 40.0, 40.0));
    s.extend(path(&[[-20.0, 10.0], [-10.0, 10.0], [10.0, 5.0], [-10.0, 0.0], [10.0, -5.0], [-10.0, -10.0], [-20.0, -10.0]]));
    v.push(("017", symbol("FHP017", "Warmwasserspeicher mit Heizregister", s, vec![], [-31.0, -31.0, 62.0, 62.0], vec![[0.0, 30.0], [0.0, -30.0], [-30.0, 10.0], [-30.0, -10.0]])));

    // buffer tank: producer on the left, consumers on the right
    let mut s = pipes(&[([-20.0, 20.0], [-30.0, 20.0]), ([-20.0, -20.0], [-30.0, -20.0]), ([20.0, 20.0], [30.0, 20.0]), ([20.0, -20.0], [30.0, -20.0])]);
    s.push(rect(-20.0, -30.0, 40.0, 60.0));
    s.push(line([-20.0, 10.0], [20.0, 10.0]));
    s.push(line([-20.0, -10.0], [20.0, -10.0]));
    v.push(("018", symbol("FHP018", "Pufferspeicher", s, vec![], [-31.0, -31.0, 62.0, 62.0], vec![[-30.0, 20.0], [-30.0, -20.0], [30.0, 20.0], [30.0, -20.0]])));

    // plate heat exchanger: primary on the left, secondary on the right (counter flow)
    let mut s = pipes(&[([-20.0, 10.0], [-30.0, 10.0]), ([-20.0, -10.0], [-30.0, -10.0]), ([20.0, 10.0], [30.0, 10.0]), ([20.0, -10.0], [30.0, -10.0])]);
    s.push(rect(-20.0, -20.0, 40.0, 40.0));
    s.extend(path(&[[-14.0, -12.0], [-7.0, 12.0], [0.0, -12.0], [7.0, 12.0], [14.0, -12.0]]));
    v.push(("019", symbol("FHP019", "Plattenwärmetauscher", s, vec![], [-31.0, -21.0, 62.0, 42.0], vec![[-30.0, 10.0], [-30.0, -10.0], [30.0, 10.0], [30.0, -10.0]])));

    // radiator: flow and return below, fins
    let mut s = pipes(&[([-10.0, -10.0], [-10.0, -20.0]), ([10.0, -10.0], [10.0, -20.0])]);
    s.push(rect(-20.0, -10.0, 40.0, 20.0));
    for x in [-15.0, -5.0, 5.0, 15.0] {
        s.push(line([x, -8.0], [x, 8.0]));
    }
    v.push(("020", symbol("FHP020", "Heizkörper", s, vec![], [-21.0, -21.0, 42.0, 32.0], vec![[-10.0, -20.0], [10.0, -20.0]])));

    // floor heating loop: a meander between flow (left) and return (right)
    let mut s = pipes(&[([-20.0, 10.0], [-30.0, 10.0]), ([20.0, -10.0], [30.0, -10.0])]);
    s.push(rect(-20.0, -15.0, 40.0, 30.0));
    s.extend(path(&[[-20.0, 10.0], [12.0, 10.0], [12.0, 0.0], [-12.0, 0.0], [-12.0, -10.0], [20.0, -10.0]]));
    v.push(("021", symbol("FHP021", "Fussbodenheizung", s, vec![], [-31.0, -16.0, 62.0, 32.0], vec![[-30.0, 10.0], [30.0, -10.0]])));

    // manifold with four circuits
    let mut s = pipes(&[([-40.0, 0.0], [-50.0, 0.0]), ([-30.0, -5.0], [-30.0, -20.0]), ([-10.0, -5.0], [-10.0, -20.0]), ([10.0, -5.0], [10.0, -20.0]), ([30.0, -5.0], [30.0, -20.0])]);
    s.push(rect(-40.0, -5.0, 80.0, 10.0));
    v.push(("022", symbol("FHP022", "Verteiler 4 Kreise", s, vec![], [-51.0, -21.0, 92.0, 26.0], vec![[-50.0, 0.0], [-30.0, -20.0], [-10.0, -20.0], [10.0, -20.0], [30.0, -20.0]])));

    // strainer: valve body with the screen branch
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    s.extend(bowtie());
    s.push(line([0.0, 0.0], [6.0, -13.0]));
    s.push(rect(2.0, -17.0, 8.0, 4.0));
    v.push(("023", symbol("FHP023", "Schmutzfänger", s, vec![], [-21.0, -18.0, 42.0, 27.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // vent
    let mut s = pipes(&[([0.0, 0.0], [0.0, 8.0])]);
    s.push(oval(-6.0, 8.0, 12.0, 12.0));
    v.push(("024", symbol("FHP024", "Entlüfter", s, vec![text([-4.0, 10.0, 8.0, 9.0], 8.0, "E")], [-7.0, -1.0, 14.0, 22.0], vec![[0.0, 0.0]])));

    // thermometer and pressure gauge
    let mut s = pipes(&[([0.0, 0.0], [0.0, 8.0])]);
    s.push(oval(-8.0, 8.0, 16.0, 16.0));
    v.push(("025", symbol("FHP025", "Thermometer", s, vec![text([-4.0, 11.0, 8.0, 10.0], 10.0, "T")], [-9.0, -1.0, 18.0, 26.0], vec![[0.0, 0.0]])));
    let mut s = pipes(&[([0.0, 0.0], [0.0, 8.0])]);
    s.push(oval(-8.0, 8.0, 16.0, 16.0));
    v.push(("026", symbol("FHP026", "Manometer", s, vec![text([-4.0, 11.0, 8.0, 10.0], 10.0, "p")], [-9.0, -1.0, 18.0, 26.0], vec![[0.0, 0.0]])));

    // heat meter and water meter
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    s.push(rect(-12.0, -12.0, 24.0, 24.0));
    v.push(("027", symbol("FHP027", "Wärmezähler", s, vec![text([-4.0, -6.0, 8.0, 12.0], 12.0, "Q")], [-21.0, -13.0, 42.0, 26.0], vec![[-20.0, 0.0], [20.0, 0.0]])));
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    s.push(oval(-12.0, -12.0, 24.0, 24.0));
    v.push(("028", symbol("FHP028", "Wasserzähler", s, vec![text([-7.0, -5.0, 14.0, 10.0], 9.0, "m³")], [-21.0, -13.0, 42.0, 26.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // three-way valve, hand operated: A left, B right, AB below
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0]), ([0.0, -13.0], [0.0, -20.0])]);
    s.extend(bowtie());
    s.extend(poly(&[[0.0, 0.0], [-8.0, -12.0], [8.0, -12.0]]));
    v.push(("029", symbol("FHP029", "Dreiwegventil von Hand", s, vec![], [-21.0, -21.0, 42.0, 29.0], vec![[-20.0, 0.0], [20.0, 0.0], [0.0, -20.0]])));

    // radiator thermostatic valve
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    s.extend(bowtie());
    s.push(line([0.0, 0.0], [0.0, 10.0]));
    s.push(oval(-5.0, 10.0, 10.0, 10.0));
    v.push(("030", symbol("FHP030", "Thermostatventil", s, vec![], [-21.0, -9.0, 42.0, 29.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // fan: three blades in a circle, duct connections left and right
    let mut s = pipes(&[([-20.0, 0.0], [-14.0, 0.0]), ([14.0, 0.0], [20.0, 0.0])]);
    s.push(oval(-14.0, -14.0, 28.0, 28.0));
    s.push(line([0.0, 0.0], [0.0, 10.0]));
    s.push(line([0.0, 0.0], [-8.7, -5.0]));
    s.push(line([0.0, 0.0], [8.7, -5.0]));
    v.push(("031", symbol("FHP031", "Ventilator", s, vec![], [-21.0, -15.0, 42.0, 30.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // air heater and cooler
    v.push(("032", coil("FHP032", "Lufterhitzer", "H")));
    v.push(("033", coil("FHP033", "Luftkühler", "K")));

    // air filter
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    s.push(rect(-12.0, -20.0, 24.0, 40.0));
    s.extend(path(&[[-12.0, -20.0], [0.0, 16.0], [12.0, -20.0]]));
    v.push(("034", symbol("FHP034", "Luftfilter", s, vec![], [-21.0, -21.0, 42.0, 42.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // humidifier: waves, water supply below
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0]), ([0.0, -20.0], [0.0, -30.0])]);
    s.push(rect(-12.0, -20.0, 24.0, 40.0));
    for y in [10.0, 2.0, -6.0] {
        s.extend(path(&[[-8.0, y], [-4.0, y + 3.0], [0.0, y], [4.0, y + 3.0], [8.0, y]]));
    }
    v.push(("035", symbol("FHP035", "Befeuchter", s, vec![], [-21.0, -31.0, 42.0, 52.0], vec![[-20.0, 0.0], [20.0, 0.0], [0.0, -30.0]])));

    // silencer: baffles
    let mut s = pipes(&[([-30.0, 0.0], [-20.0, 0.0]), ([20.0, 0.0], [30.0, 0.0])]);
    s.push(rect(-20.0, -12.0, 40.0, 24.0));
    for x in [-10.0, 0.0, 10.0] {
        s.push(line([x, -12.0], [x, 12.0]));
    }
    v.push(("036", symbol("FHP036", "Schalldämpfer", s, vec![], [-31.0, -13.0, 62.0, 26.0], vec![[-30.0, 0.0], [30.0, 0.0]])));

    // variable air volume box with actuator
    let mut s = pipes(&[([-20.0, 0.0], [-8.0, 0.0]), ([8.0, 0.0], [20.0, 0.0])]);
    s.push(rect(-8.0, -10.0, 16.0, 20.0));
    s.push(line([-6.0, -8.0], [6.0, 8.0]));
    let (a, m) = actuator(10.0);
    s.extend(a);
    v.push(("037", symbol("FHP037", "Volumenstromregler VAV", s, vec![m, text([-10.0, -23.0, 20.0, 11.0], 9.0, "VAV")], [-21.0, -24.0, 42.0, 63.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // chiller: evaporator left, condenser right
    let mut s = pipes(&[([-20.0, 10.0], [-30.0, 10.0]), ([-20.0, -10.0], [-30.0, -10.0]), ([20.0, 10.0], [30.0, 10.0]), ([20.0, -10.0], [30.0, -10.0])]);
    s.push(rect(-20.0, -20.0, 40.0, 40.0));
    v.push(("038", symbol("FHP038", "Kältemaschine", s, vec![text([-9.0, -6.0, 18.0, 12.0], 12.0, "KM")], [-31.0, -21.0, 62.0, 42.0], vec![[-30.0, 10.0], [-30.0, -10.0], [30.0, 10.0], [30.0, -10.0]])));

    // sensors: temperature, humidity, pressure, differential pressure; a frost switch
    v.push(("039", gauge("FHP039", "Temperaturfühler", "T", 11.0)));
    v.push(("040", gauge("FHP040", "Feuchtefühler", "rF", 9.0)));
    v.push(("041", gauge("FHP041", "Drucksensor", "p", 11.0)));
    v.push(("042", gauge("FHP042", "Differenzdrucksensor", "Δp", 9.0)));
    let mut s = pipes(&[([0.0, 0.0], [0.0, 8.0])]);
    s.push(rect(-10.0, 8.0, 20.0, 20.0));
    v.push(("043", symbol("FHP043", "Frostschutzwächter", s, vec![text([-4.0, 12.0, 8.0, 12.0], 11.0, "F")], [-11.0, -1.0, 22.0, 30.0], vec![[0.0, 0.0]])));

    v
}

/// Names of the points, in the order of the points of each symbol (see [`symbols`]).
pub fn principle_ports() -> Vec<(String, Vec<PortName>)> {
    let n = |pt: P, name: &str| PortName { pt, name: name.into() };
    let named = |id: &str, list: &[(P, &str)]| (id.to_string(), list.iter().map(|(p, t)| n(*p, t)).collect::<Vec<_>>());
    let two = |id: &str, a: &str, b: &str| named(id, &[([-20.0, 0.0], a), ([20.0, 0.0], b)]);
    let mess = |id: &str| named(id, &[([0.0, 0.0], "Messstelle")]);
    vec![
        named("FHP016", &[([0.0, 30.0], "Vorlauf"), ([0.0, -30.0], "Rücklauf")]),
        named("FHP017", &[([0.0, 30.0], "Warmwasser"), ([0.0, -30.0], "Kaltwasser"), ([-30.0, 10.0], "Heizung Vorlauf"), ([-30.0, -10.0], "Heizung Rücklauf")]),
        named("FHP018", &[([-30.0, 20.0], "Erzeuger Vorlauf"), ([-30.0, -20.0], "Erzeuger Rücklauf"), ([30.0, 20.0], "Verbraucher Vorlauf"), ([30.0, -20.0], "Verbraucher Rücklauf")]),
        named("FHP019", &[([-30.0, 10.0], "Primär Ein"), ([-30.0, -10.0], "Primär Aus"), ([30.0, 10.0], "Sekundär Aus"), ([30.0, -10.0], "Sekundär Ein")]),
        named("FHP020", &[([-10.0, -20.0], "Vorlauf"), ([10.0, -20.0], "Rücklauf")]),
        named("FHP021", &[([-30.0, 10.0], "Vorlauf"), ([30.0, -10.0], "Rücklauf")]),
        named("FHP022", &[([-50.0, 0.0], "Zulauf"), ([-30.0, -20.0], "Kreis 1"), ([-10.0, -20.0], "Kreis 2"), ([10.0, -20.0], "Kreis 3"), ([30.0, -20.0], "Kreis 4")]),
        two("FHP023", "Eintritt", "Austritt"),
        named("FHP024", &[([0.0, 0.0], "Anschluss")]),
        mess("FHP025"),
        mess("FHP026"),
        two("FHP027", "Eintritt", "Austritt"),
        two("FHP028", "Eintritt", "Austritt"),
        named("FHP029", &[([-20.0, 0.0], "A"), ([20.0, 0.0], "B"), ([0.0, -20.0], "AB")]),
        two("FHP030", "Eintritt", "Austritt"),
        two("FHP031", "Eintritt", "Austritt"),
        named("FHP032", &[([-20.0, 0.0], "Luft Ein"), ([20.0, 0.0], "Luft Aus"), ([0.0, 30.0], "Vorlauf"), ([0.0, -30.0], "Rücklauf")]),
        named("FHP033", &[([-20.0, 0.0], "Luft Ein"), ([20.0, 0.0], "Luft Aus"), ([0.0, 30.0], "Rücklauf"), ([0.0, -30.0], "Vorlauf")]),
        two("FHP034", "Eintritt", "Austritt"),
        named("FHP035", &[([-20.0, 0.0], "Eintritt"), ([20.0, 0.0], "Austritt"), ([0.0, -30.0], "Wasser")]),
        named("FHP036", &[([-30.0, 0.0], "Eintritt"), ([30.0, 0.0], "Austritt")]),
        two("FHP037", "Eintritt", "Austritt"),
        named("FHP038", &[([-30.0, 10.0], "Kaltwasser Vorlauf"), ([-30.0, -10.0], "Kaltwasser Rücklauf"), ([30.0, 10.0], "Rückkühlung Ein"), ([30.0, -10.0], "Rückkühlung Aus")]),
        mess("FHP039"),
        mess("FHP040"),
        mess("FHP041"),
        mess("FHP042"),
        mess("FHP043"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use msformat::library::SymbolFile;
    use msformat::symwrite::{spec_from_file, symbol_bytes};

    #[test]
    fn every_extra_symbol_has_named_ports_at_its_own_points() {
        let names = principle_ports();
        assert_eq!(names.len(), symbols().len());
        for (_, spec) in symbols() {
            let n = names.iter().find(|n| n.0 == spec.id).unwrap_or_else(|| panic!("{} has no names", spec.id));
            assert_eq!(n.1.len(), spec.ports.len(), "{}", spec.id);
            for (p, name) in spec.ports.iter().zip(&n.1) {
                assert_eq!(*p, name.pt, "{}: name {} not at its point", spec.id, name.name);
            }
        }
    }

    #[test]
    fn ids_and_item_numbers_follow_the_first_fifteen_without_gaps() {
        for (k, (item, spec)) in symbols().iter().enumerate() {
            let n = 16 + k;
            assert_eq!(*item, format!("{n:03}"));
            assert_eq!(spec.id, format!("FHP{n:03}"));
        }
    }

    #[test]
    fn connections_lie_on_the_10_pt_grid_and_inside_the_frame() {
        for (_, spec) in symbols() {
            let f = spec.frame;
            for p in &spec.ports {
                assert!(p[0].rem_euclid(10.0).abs() < 1e-9 && p[1].rem_euclid(10.0).abs() < 1e-9, "{}: {p:?} is off the grid", spec.id);
                assert!(p[0] >= f[0] - 1e-9 && p[0] <= f[0] + f[2] + 1e-9 && p[1] >= f[1] - 1e-9 && p[1] <= f[1] + f[3] + 1e-9, "{}: {p:?} outside the frame {f:?}", spec.id);
            }
        }
    }

    #[test]
    fn the_files_read_back_like_the_first_fifteen() {
        for (_, spec) in symbols() {
            let bytes = symbol_bytes(&spec);
            let sym = SymbolFile::parse(&bytes).unwrap();
            assert_eq!(sym.id(), spec.id);
            assert!(sym.kind().is_empty(), "{}: principle symbols have no kind", spec.id);
            let back = spec_from_file(&sym);
            assert_eq!(back.ports.len(), spec.ports.len(), "{}", spec.id);
            assert!(back.fields.is_empty() && back.pins.is_empty(), "{}: no text fields, no pins", spec.id);
        }
    }
}
