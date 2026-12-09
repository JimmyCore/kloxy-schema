//! Devices and field equipment: indicator light, smoke detector, power supply, motor, heater, sensor, outlet.

use super::draw::{feld, line, oval, pin, pin_r, poly, rect, spec, LEER, P, VOLL, WEISS};
use kxewf::symwrite::{DrawText, FieldSpec, PinSpec, SymbolSpec};

/// Smoke detector (duct smoke detector) in the field: box with a smoke sign, at the top in one row the supply +/− and the
/// alarm contact 11/12 (break, opens on smoke), so field feeder and safety chain wire it.
pub(super) fn rauchmelder() -> SymbolSpec {
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    for x in [0.0, 20.0, 40.0, 60.0] {
        s.push(line([x, 0.0], [x, -15.0]));
    }
    s.extend([WEISS.to_string(), rect(-10.0, -65.0, 80.0, 50.0), LEER.into()]);
    // alarm contact in the box: break contact horizontally between 11 and 12
    s.extend([line([40.0, -15.0], [40.0, -25.0]), line([60.0, -15.0], [60.0, -25.0]), line([40.0, -25.0], [44.0, -25.0]), line([60.0, -25.0], [56.0, -25.0]), line([56.0, -25.0], [43.0, -20.0])]);
    // smoke: three rising waves at the bottom left
    for k in 0..3 {
        let x = -2.0 + 8.0 * k as f64;
        let pts: Vec<P> = (0..=6).map(|j| [x + if j % 2 == 0 { 0.0 } else { 3.0 }, -60.0 + 5.0 * j as f64]).collect();
        for w in pts.windows(2) {
            s.push(line(w[0], w[1]));
        }
    }
    let pins = vec![
        pin_r("+", 0.0, 0.0, -15.0),
        pin_r("-", 20.0, 0.0, -15.0),
        PinSpec { rect: [43.0, -15.0, 16.0, 12.0], ..pin_r("11", 40.0, 0.0, -15.0) },
        PinSpec { rect: [63.0, -15.0, 16.0, 12.0], ..pin_r("12", 60.0, 0.0, -15.0) },
    ];
    let fields = vec![
        feld("sKen", [5.0, -93.0, 50.0, 18.0], 18.0, 1),
        feld("sOrt", [7.5, -108.0, 45.0, 15.0], 15.0, 1),
        feld("sTyp", [-5.0, -120.0, 70.0, 12.0], 12.0, 1),
        feld("sTx1", [-20.0, -148.0, 100.0, 18.0], 18.0, 1),
    ];
    spec("FEB001", "Rauchmelder", "MGer_B", "<BRM>", s, vec![], fields, pins, [-10.0, -65.0, 80.0, 65.0])
}

/// Indicator light: circle with a cross, pins X1 at the top, X2 at the bottom.
pub(super) fn leuchtmelder() -> SymbolSpec {
    let d = 7.07;
    let s = vec![
        "lcaps 1".to_string(),
        "lsize 1".into(),
        line([0.0, 0.0], [0.0, -10.0]),
        line([0.0, -30.0], [0.0, -40.0]),
        WEISS.into(),
        oval(-10.0, -30.0, 20.0, 20.0),
        LEER.into(),
        line([-d, -20.0 + d], [d, -20.0 - d]),
        line([-d, -20.0 - d], [d, -20.0 + d]),
    ];
    let fields = vec![feld("sKen", [-65.0, -32.0, 50.0, 18.0], 18.0, 2), feld("sTyp", [-60.0, -52.0, 45.0, 12.0], 12.0, 2), feld("sTx1", [15.0, -27.0, 60.0, 15.0], 15.0, 0)];
    spec("FEH001", "Leuchtmelder", "MGer_H", "<HL>", s, vec![], fields, vec![pin_r("X1", 0.0, 0.0, -12.0), pin_r("X2", 0.0, -40.0, -3.0)], [-11.0, -40.0, 22.0, 40.0])
}

/// Power supply 230 V AC / 24 V DC: converter (box with diagonal, ~ and =), input L N PE at the top, output L+ M at the bottom.
pub(super) fn netzgeraet() -> SymbolSpec {
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    for x in [0.0, 20.0, 40.0] {
        s.push(line([x, 0.0], [x, -15.0]));
    }
    for x in [0.0, 20.0] {
        s.push(line([x, -65.0], [x, -80.0]));
    }
    s.extend([WEISS.to_string(), rect(-10.0, -65.0, 60.0, 50.0), LEER.into(), line([-10.0, -65.0], [50.0, -15.0])]);
    let texts = vec![DrawText { rect: [-7.0, -34.0, 20.0, 15.0], size: 15.0, text: "~".into() }, DrawText { rect: [27.0, -62.0, 20.0, 15.0], size: 15.0, text: "=".into() }];
    let fields = vec![
        feld("sKen", [-67.0, -32.0, 50.0, 18.0], 18.0, 2),
        feld("sTyp", [-72.0, -47.0, 55.0, 12.0], 12.0, 2),
        FieldSpec { sample: "24 V DC".into(), ..feld("sTx1", [-87.0, -62.0, 70.0, 15.0], 15.0, 2) },
    ];
    let pins = vec![
        pin_r("L", 0.0, 0.0, -12.0),
        pin_r("N", 20.0, 0.0, -12.0),
        PinSpec { rect: [43.0, -12.0, 16.0, 12.0], ..pin_r("PE", 40.0, 0.0, -12.0) },
        PinSpec { rect: [3.0, -80.0, 16.0, 12.0], ..pin_r("L+", 0.0, -80.0, 0.0) },
        pin_r("M", 20.0, -80.0, 0.0),
    ];
    spec("FET001", "Netzgerät 24 V DC", "MGer_T", "<T24DC>", s, texts, fields, pins, [-10.0, -80.0, 60.0, 80.0])
}

fn geraet_felder(x: f64) -> Vec<FieldSpec> {
    vec![
        feld("sKen", [x - 25.0, -98.0, 50.0, 18.0], 18.0, 1),
        feld("sOrt", [x - 22.5, -113.0, 45.0, 15.0], 15.0, 1),
        feld("sTyp", [x - 35.0, -125.0, 70.0, 12.0], 12.0, 1),
        feld("sTx1", [x - 50.0, -153.0, 100.0, 18.0], 18.0, 1),
    ]
}

/// Three-phase motor: circle with «M» and «3~», leads U1 V1 W1, protective earth to the housing.
pub(super) fn motor() -> SymbolSpec {
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    s.extend([line([-20.0, 0.0], [-20.0, -30.0]), line([0.0, 0.0], [0.0, -20.0]), line([20.0, 0.0], [20.0, -30.0])]);
    s.extend([line([40.0, 0.0], [40.0, -45.0]), line([40.0, -45.0], [25.0, -45.0])]);
    s.extend([WEISS.to_string(), oval(-25.0, -70.0, 50.0, 50.0), LEER.into()]);
    let texts = vec![DrawText { rect: [-12.0, -46.0, 24.0, 18.0], size: 18.0, text: "M".into() }, DrawText { rect: [-12.0, -60.0, 24.0, 12.0], size: 12.0, text: "3~".into() }];
    let pins = vec![
        pin_r("U1", -20.0, 0.0, -15.0),
        pin_r("V1", 0.0, 0.0, -15.0),
        PinSpec { rect: [23.0, -15.0, 17.0, 12.0], ..pin_r("W1", 20.0, 0.0, -15.0) },
        PinSpec { rect: [43.0, -15.0, 16.0, 12.0], ..pin_r("PE", 40.0, 0.0, -15.0) },
    ];
    spec("FEM001", "Drehstrom-Motor 3~", "MGer_M", "<M3L>", s, texts, geraet_felder(0.0), pins, [-25.0, -70.0, 66.0, 70.0])
}

/// Electric heater 3-phase: heating element (box with a heating band), protective earth to the housing.
pub(super) fn heizung() -> SymbolSpec {
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    for x in [-20.0, 0.0, 20.0] {
        s.push(line([x, 0.0], [x, -30.0]));
    }
    s.extend([line([40.0, 0.0], [40.0, -48.0]), line([40.0, -48.0], [26.0, -48.0])]);
    s.extend([WEISS.to_string(), rect(-26.0, -66.0, 52.0, 36.0), LEER.into()]);
    // heating band: zigzag across the box
    let zz: Vec<P> = (0..=8).map(|k| [-20.0 + 5.0 * k as f64, if k % 2 == 0 { -42.0 } else { -54.0 }]).collect();
    for w in zz.windows(2) {
        s.push(line(w[0], w[1]));
    }
    let pins = vec![pin_r("L1", -20.0, 0.0, -15.0), pin_r("L2", 0.0, 0.0, -15.0), pin_r("L3", 20.0, 0.0, -15.0), PinSpec { rect: [43.0, -15.0, 16.0, 12.0], ..pin_r("PE", 40.0, 0.0, -15.0) }];
    let mut f = geraet_felder(0.0);
    f[2] = feld("sTyp", [-25.0, -125.0, 50.0, 12.0], 12.0, 1);
    spec("FEE001", "Heizung 3PE", "MGer_E", "<E3L>", s, vec![], f, pins, [-26.0, -66.0, 68.0, 66.0])
}

/// Temperature sensor Pt100 in three-wire connection: resistor with temperature arrow, two cores to the
/// lower end, one to the upper.
pub(super) fn fuehler_pt100() -> SymbolSpec {
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    s.extend([line([20.0, 0.0], [20.0, -16.0]), line([0.0, 0.0], [0.0, -46.0]), line([40.0, 0.0], [40.0, -46.0]), line([0.0, -46.0], [40.0, -46.0]), line([20.0, -46.0], [20.0, -40.0])]);
    s.extend([WEISS.to_string(), rect(14.0, -40.0, 12.0, 24.0), LEER.into()]);
    // non-linear variability: slash with a short horizontal end
    s.extend([line([8.0, -38.0], [32.0, -18.0]), line([32.0, -18.0], [37.0, -18.0])]);
    let texts = vec![DrawText { rect: [27.0, -40.0, 12.0, 12.0], size: 11.0, text: "ϑ".into() }];
    let fields = vec![
        feld("sKen", [-5.0, -78.0, 50.0, 18.0], 18.0, 1),
        feld("sOrt", [-2.0, -93.0, 45.0, 15.0], 15.0, 1),
        feld("sTyp", [-10.0, -105.0, 60.0, 12.0], 12.0, 1),
        feld("sTx1", [-30.0, -133.0, 100.0, 18.0], 18.0, 1),
    ];
    let pins = vec![pin_r("", 0.0, 0.0, -15.0), pin_r("", 20.0, 0.0, -15.0), pin_r("", 40.0, 0.0, -15.0)];
    spec("FER001", "Fühler PT100", "MGer_R", "<RPT100>", s, texts, fields, pins, [-2.0, -48.0, 44.0, 48.0])
}

/// Outlet with `n` pins (load outside the cabinet): box with an arrow pointing out.
pub(super) fn abgang(id: &str, n: usize, fields: Vec<FieldSpec>) -> SymbolSpec {
    let w = 20.0 * (n as f64 - 1.0);
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    for k in 0..n {
        let x = 20.0 * k as f64;
        s.push(line([x, 0.0], [x, -15.0]));
    }
    s.extend([WEISS.to_string(), rect(-10.0, -50.0, w + 20.0, 35.0), LEER.into()]);
    s.extend([line([w / 2.0 - 8.0, -46.0], [w / 2.0 + 6.0, -46.0])]);
    s.extend([VOLL.to_string()]);
    s.extend(poly(&[[w / 2.0 + 6.0, -43.0], [w / 2.0 + 11.0, -46.0], [w / 2.0 + 6.0, -49.0]]));
    s.push(LEER.into());
    let pins = (0..n).map(|k| PinSpec { just: 1, ..pin("", [20.0 * k as f64, 0.0], [20.0 * k as f64 - 7.5, -15.0, 15.0, 12.0]) }).collect();
    spec(id, &format!("Abgang ({n} Anschlüsse)"), "LGer", "", s, vec![], fields, pins, [-10.0, -50.0, w + 20.0, 50.0])
}
