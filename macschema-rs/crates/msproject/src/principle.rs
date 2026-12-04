//! Principle symbols of the company library (plan `docs/cad-kern-plan.md` C6, E4): pump, valves,
//! damper and expansion vessel as they are drawn in heating and ventilation principle diagrams, with
//! named connection points.
//!
//! Format like EWF's own HLVAC symbols (`HLK-Technik.ewl`): `Obj Symb` without a kind, no text
//! fields, `Obj sPnt` for every pipe/duct connection. Pipes are thick lines (2 pt), outlines 1 pt,
//! white filled bodies. Flow runs from left to right where a symbol has a direction.
//!
//! The names of the points are not in the symbol file (the format has none), they are in the port
//! table ([`crate::ports`], [`principle_ports`]). Texts (AKS, designation, article) are not part of
//! these symbols: they come as a text group beside the placed symbol (plan E4).

use crate::ports::PortName;
use msformat::num::{fmt_nums, key_nums};
use msformat::symwrite::{DrawText, SymbolSpec};

fn pt(x: f64, y: f64) -> String {
    format!("pt {}", fmt_nums(&[x, y]))
}

fn line(a: [f64; 2], b: [f64; 2]) -> String {
    key_nums("Line", &[a[0], a[1], b[0], b[1]])
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> String {
    key_nums("Rect", &[x, y, w, h])
}

fn oval(x: f64, y: f64, w: f64, h: f64) -> String {
    key_nums("Oval", &[x, y, w, h])
}

/// A filled polygon (closed by repeating the first point).
fn poly(pts: &[[f64; 2]]) -> Vec<String> {
    let mut out = vec![format!("Poly {}", pts.len() + 1)];
    for p in pts.iter().chain(pts.first()) {
        out.push(pt(p[0], p[1]));
    }
    out.push("end".into());
    out
}

/// Thick pipe lines, then the style for outlines and white fills.
fn pipes(segments: &[([f64; 2], [f64; 2])]) -> Vec<String> {
    let mut out = vec!["lcaps 2".to_string(), "lsize 2".to_string()];
    out.extend(segments.iter().map(|s| line(s.0, s.1)));
    out.extend(["lcaps 1".to_string(), "lsize 1".to_string(), "fkind  8".to_string()]);
    out
}

/// Two triangles meeting at the origin, left and right (the body of a valve).
fn bowtie() -> Vec<String> {
    let mut s = poly(&[[0.0, 0.0], [-12.0, 8.0], [-12.0, -8.0]]);
    s.extend(poly(&[[0.0, 0.0], [12.0, 8.0], [12.0, -8.0]]));
    s
}

/// Actuator on top of a valve or damper: stem from `base` upward, a box with "M".
fn actuator(base: f64) -> (Vec<String>, DrawText) {
    let s = vec![line([0.0, base], [0.0, base + 8.0]), rect(-9.0, base + 8.0, 18.0, 12.0)];
    (s, DrawText { rect: [-3.5, base + 8.0, 9.0, 12.0], size: 11.0, text: "M".into() })
}

fn symbol(id: &str, name: &str, stream: Vec<String>, texts: Vec<DrawText>, frame: [f64; 4], ports: Vec<[f64; 2]>) -> SymbolSpec {
    SymbolSpec { id: id.into(), name: name.into(), frame, stream, texts, ports, ..Default::default() }
}

/// The principle symbols: (item number, symbol).
pub fn symbols() -> Vec<(&'static str, SymbolSpec)> {
    let mut v: Vec<(&'static str, SymbolSpec)> = Vec::new();

    // pump: circle with a triangle towards the discharge
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    s.push(oval(-12.0, -12.0, 24.0, 24.0));
    s.extend(poly(&[[-7.0, -7.0], [7.0, 0.0], [-7.0, 7.0]]));
    v.push(("001", symbol("FHP001", "Pumpe", s, vec![], [-21.0, -13.0, 42.0, 26.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // shut-off valve
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    s.extend(bowtie());
    v.push(("002", symbol("FHP002", "Absperrarmatur", s, vec![], [-21.0, -9.0, 42.0, 18.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // check valve: triangle towards the flow with a bar
    let mut s = pipes(&[([-20.0, 0.0], [-8.0, 0.0]), ([8.0, 0.0], [20.0, 0.0]), ([8.0, -8.0], [8.0, 8.0])]);
    s.extend(poly(&[[-8.0, -8.0], [8.0, 0.0], [-8.0, 8.0]]));
    v.push(("003", symbol("FHP003", "Rückschlagventil", s, vec![], [-21.0, -9.0, 42.0, 18.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // balancing valve: shut-off valve with an arrow across
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    s.extend(bowtie());
    s.push(line([-9.0, -13.0], [9.0, 13.0]));
    s.push(line([9.0, 13.0], [3.0, 11.0]));
    s.push(line([9.0, 13.0], [8.0, 7.0]));
    v.push(("004", symbol("FHP004", "Strangregulierventil", s, vec![], [-21.0, -14.0, 42.0, 28.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // control valve, 2-way, with actuator
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0])]);
    s.extend(bowtie());
    let (a, m) = actuator(0.0);
    s.extend(a);
    v.push(("005", symbol("FHP005", "Regelventil 2-Weg mit Stellantrieb", s, vec![m], [-21.0, -9.0, 42.0, 38.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // control valve, 3-way, with actuator: A left, B right, AB below
    let mut s = pipes(&[([-20.0, 0.0], [-12.0, 0.0]), ([12.0, 0.0], [20.0, 0.0]), ([0.0, -13.0], [0.0, -20.0])]);
    s.extend(bowtie());
    s.extend(poly(&[[0.0, 0.0], [-8.0, -12.0], [8.0, -12.0]]));
    let (a, m) = actuator(0.0);
    s.extend(a);
    v.push(("006", symbol("FHP006", "Dreiwegventil mit Stellantrieb", s, vec![m], [-21.0, -21.0, 42.0, 50.0], vec![[-20.0, 0.0], [20.0, 0.0], [0.0, -20.0]])));

    // expansion vessel: circle with membrane, connection below
    let mut s = pipes(&[([0.0, 0.0], [0.0, -8.0])]);
    s.push(oval(-12.0, 0.0, 24.0, 24.0));
    s.push(line([-12.0, 12.0], [12.0, 12.0]));
    v.push(("007", symbol("FHP007", "Ausdehnungsgefäss", s, vec![], [-13.0, -9.0, 26.0, 34.0], vec![[0.0, -8.0]])));

    // damper with actuator: duct connections left and right
    let mut s = pipes(&[([-20.0, 0.0], [-8.0, 0.0]), ([8.0, 0.0], [20.0, 0.0])]);
    s.push(rect(-8.0, -10.0, 16.0, 20.0));
    s.push(line([-6.0, -8.0], [6.0, 8.0]));
    let (a, m) = actuator(10.0);
    s.extend(a);
    v.push(("008", symbol("FHP008", "Luftklappe mit Antrieb", s, vec![m], [-21.0, -11.0, 42.0, 50.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // double pump (twin pump): one casing, two triangles towards the discharge, one above the other
    let mut s = pipes(&[([-20.0, 0.0], [-16.0, 0.0]), ([16.0, 0.0], [20.0, 0.0])]);
    s.push(oval(-16.0, -16.0, 32.0, 32.0));
    s.extend(poly(&[[-6.0, 2.0], [6.0, 7.5], [-6.0, 13.0]]));
    s.extend(poly(&[[-6.0, -13.0], [6.0, -7.5], [-6.0, -2.0]]));
    v.push(("009", symbol("FHP009", "Doppelpumpe", s, vec![], [-21.0, -17.0, 42.0, 34.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // safety valve: inlet below, spring above, outlet to the right
    let mut s = pipes(&[([0.0, -20.0], [0.0, -12.0]), ([6.0, 0.0], [20.0, 0.0])]);
    s.extend(poly(&[[0.0, 0.0], [-8.0, -12.0], [8.0, -12.0]]));
    s.push(line([0.0, 0.0], [0.0, 3.0]));
    for seg in [([0.0, 3.0], [-4.0, 6.0]), ([-4.0, 6.0], [4.0, 10.0]), ([4.0, 10.0], [-4.0, 14.0]), ([-4.0, 14.0], [4.0, 18.0]), ([4.0, 18.0], [0.0, 21.0])] {
        s.push(line(seg.0, seg.1));
    }
    s.push(line([-6.0, 21.0], [6.0, 21.0]));
    v.push(("010", symbol("FHP010", "Sicherheitsventil", s, vec![], [-9.0, -21.0, 30.0, 43.0], vec![[0.0, -20.0], [20.0, 0.0]])));

    // heat pump: box with "WP", source on the left, heating on the right
    let mut s = pipes(&[([-30.0, 10.0], [-20.0, 10.0]), ([-30.0, -10.0], [-20.0, -10.0]), ([20.0, 10.0], [30.0, 10.0]), ([20.0, -10.0], [30.0, -10.0])]);
    s.push(rect(-20.0, -20.0, 40.0, 40.0));
    let wp = DrawText { rect: [-9.0, -6.0, 18.0, 12.0], size: 12.0, text: "WP".into() };
    v.push(("011", symbol("FHP011", "Wärmepumpe", s, vec![wp], [-31.0, -21.0, 62.0, 42.0], vec![[-30.0, 10.0], [-30.0, -10.0], [30.0, 10.0], [30.0, -10.0]])));

    // fire damper: damper with actuator and "BSK" below
    let mut s = pipes(&[([-20.0, 0.0], [-8.0, 0.0]), ([8.0, 0.0], [20.0, 0.0])]);
    s.push(rect(-8.0, -10.0, 16.0, 20.0));
    s.push(line([-6.0, -8.0], [6.0, 8.0]));
    s.push(line([-8.0, 0.0], [8.0, 0.0]));
    let (a, m) = actuator(10.0);
    s.extend(a);
    let bsk = DrawText { rect: [-10.0, -23.0, 20.0, 11.0], size: 10.0, text: "BSK".into() };
    v.push(("012", symbol("FHP012", "Brandschutzklappe", s, vec![m, bsk], [-21.0, -24.0, 42.0, 63.0], vec![[-20.0, 0.0], [20.0, 0.0]])));

    // heat recovery, plate type: crossed square, two air streams (supply on top, exhaust below)
    let mut s = pipes(&[([-25.0, 8.0], [-15.0, 8.0]), ([15.0, 8.0], [25.0, 8.0]), ([-25.0, -8.0], [-15.0, -8.0]), ([15.0, -8.0], [25.0, -8.0])]);
    s.push(rect(-15.0, -15.0, 30.0, 30.0));
    s.push(line([-15.0, -15.0], [15.0, 15.0]));
    s.push(line([-15.0, 15.0], [15.0, -15.0]));
    v.push(("013", symbol("FHP013", "Wärmerückgewinnung Plattentauscher", s, vec![], [-26.0, -16.0, 52.0, 32.0], vec![[-25.0, 8.0], [25.0, 8.0], [25.0, -8.0], [-25.0, -8.0]])));

    // heat recovery, rotary: wheel with hub, same connections
    let mut s = pipes(&[([-25.0, 8.0], [-14.0, 8.0]), ([14.0, 8.0], [25.0, 8.0]), ([-25.0, -8.0], [-14.0, -8.0]), ([14.0, -8.0], [25.0, -8.0])]);
    s.push(oval(-15.0, -15.0, 30.0, 30.0));
    s.push(line([0.0, -15.0], [0.0, 15.0]));
    s.push("fkind  1".into());
    s.push(oval(-2.0, -2.0, 4.0, 4.0));
    v.push(("014", symbol("FHP014", "Wärmerückgewinnung Rotor", s, vec![], [-26.0, -16.0, 52.0, 32.0], vec![[-25.0, 8.0], [25.0, 8.0], [25.0, -8.0], [-25.0, -8.0]])));

    // CO2 sensor: stem to the measuring point, round body with "CO2"
    let mut s = pipes(&[([0.0, 0.0], [0.0, 8.0])]);
    s.push(oval(-11.0, 8.0, 22.0, 22.0));
    let co2 = DrawText { rect: [-9.0, 15.5, 18.0, 8.0], size: 8.0, text: "CO2".into() };
    v.push(("015", symbol("FHP015", "CO2-Fühler", s, vec![co2], [-12.0, -1.0, 24.0, 32.0], vec![[0.0, 0.0]])));

    // FHP016 and up: principle_more.rs
    v.extend(crate::principle_more::symbols());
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
    out.extend(crate::principle_more::principle_ports());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use msformat::library::SymbolFile;
    use msformat::symwrite::{spec_from_file, symbol_bytes};

    #[test]
    fn every_symbol_has_named_ports_at_its_own_points() {
        let names = principle_ports();
        assert_eq!(names.len(), symbols().len());
        for (_, spec) in symbols() {
            let n = names.iter().find(|n| n.0 == spec.id).unwrap_or_else(|| panic!("{} has no names", spec.id));
            assert_eq!(n.1.len(), spec.ports.len(), "{}", spec.id);
            for (p, name) in spec.ports.iter().zip(&n.1) {
                assert_eq!(*p, name.pt, "{}: name {} not at its point", spec.id, name.name);
            }
            // written like EWF's HLK symbols: a Symb without kind and sPnt points, no text fields
            let f = SymbolFile::parse(&symbol_bytes(&spec)).unwrap();
            assert_eq!(f.kind(), "");
            let kinds: Vec<String> = f.objects.iter().map(|r| r.head_value()).collect();
            assert_eq!(kinds[0], "Symb");
            assert!(kinds[1..].iter().all(|k| k == "sPnt"), "{kinds:?}");
            assert_eq!(spec_from_file(&f).ports, spec.ports);
        }
    }

    #[test]
    fn the_stream_is_valid_drawing() {
        // the drawing reads back as shapes, nothing is lost or invented
        for (_, spec) in symbols() {
            let f = SymbolFile::parse(&symbol_bytes(&spec)).unwrap();
            let raw = spec_from_file(&f).raw_stream;
            let shapes = msformat::symdraw::parse_shapes(&raw);
            assert!(!shapes.is_empty(), "{}", spec.id);
            assert!(shapes.iter().all(|s| !matches!(&s.kind, msformat::symdraw::ShapeKind::Other(k) if k == "?")), "{}: unknown lines", spec.id);
            let prims = msformat::draw::symbol_prims(&f, [0.0, 0.0]);
            assert!(prims.len() >= 3, "{}: {} primitives", spec.id, prims.len());
        }
    }
}
