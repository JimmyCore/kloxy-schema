//! Eigene Elektro-Symbole der Firmenbibliothek «Firma Elektro» (Sektor FE): Klemmen, Leiter, Verweise,
//! Schutz- und Schaltgeräte, Motor, Heizung, Fühler und Abgänge. Die Zeichnungen sind selbst gezeichnet
//! nach IEC 60617 (Kreis für Klemmen, Schaltglied mit Kreuz für Leistungsschalter, Querstrich für
//! Trennfunktion, Kreis mit «M 3~» für den Drehstrommotor, Widerstand mit Temperaturpfeil für den Fühler).
//!
//! Was nicht Gestaltung ist, folgt dem EWF-Format, damit Pakete (`kits`), Schienen, Feldabgänge
//! (`feldabgang`) und Artikel (`mscatalog`) die Symbole finden und richtig verdrahten: Art (`MKle_X`,
//! `MKon_Q` …), Name, Artikelgruppe (`<QMS3L>` …), Lage der Anschlüsse im 20-pt-Raster und Lage der
//! Textfelder. Die Bibliothek ersetzt damit die Elektro-Symbole fremder Bibliotheken in allem, was
//! kloxy selbst zeichnet.
//!
//! Koordinaten wie im Format: Einheit pt, y nach oben, Einfügepunkt = erster Anschluss oben.
//! Linien 1 pt, Körper weiss gefüllt (die Leitung hinter einer Klemme verschwindet).

use msformat::num::{fmt_nums, key_nums};
use msformat::symwrite::{write_library, DrawText, FieldSpec, GroupSpec, PinSpec, SymbolSpec};
use std::path::{Path, PathBuf};

/// Name des Bibliotheksordners (ohne `.ewl`) und sein Sektor.
pub const LIB_NAME: &str = "Firma Elektro";
pub const SECTOR: (&str, &str) = ("FE", "Firma Elektro");

type P = [f64; 2];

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
        out.push(format!("pt {}", fmt_nums(p)));
    }
    out.push("end".into());
    out
}
const WEISS: &str = "fkind  8";
const LEER: &str = "fkind  0";
const VOLL: &str = "fkind  1";
const STRICH: &str = "lkind 5_3";
const DURCH: &str = "lkind 0";

fn feld(kind: &str, rect: [f64; 4], size: f64, just: i32) -> FieldSpec {
    FieldSpec { kind: kind.into(), rect, size, just, ..Default::default() }
}
fn pin(name: &str, pt: P, rect: [f64; 4]) -> PinSpec {
    PinSpec { name: name.into(), pt, rect, ..Default::default() }
}
/// Anschluss mit Beschriftung rechts daneben (`dy` = Unterkante der Beschriftung relativ zum Punkt).
fn pin_r(name: &str, x: f64, y: f64, dy: f64) -> PinSpec {
    pin(name, [x, y], [x + 3.0, y + dy, 15.0, 12.0])
}

#[allow(clippy::too_many_arguments)]
fn spec(id: &str, name: &str, kind: &str, typ: &str, stream: Vec<String>, texts: Vec<DrawText>, fields: Vec<FieldSpec>, pins: Vec<PinSpec>, drawing: [f64; 4]) -> SymbolSpec {
    let mut s = SymbolSpec { id: id.into(), name: name.into(), kind: kind.into(), typ: typ.into(), stream, texts, fields, pins, ..Default::default() };
    s.fit_frame(drawing);
    s
}

// ---------------------------------------------------------------- Klemmen, Leiter, Verweise

/// Klemme: Kreis um den Anschluss, weiss gefüllt.
fn klemme(id: &str, name: &str, kind: &str, typ: &str, pname: &str, mit_kennz: bool) -> SymbolSpec {
    let stream = vec!["lcaps 1".into(), "lsize 1".into(), WEISS.into(), oval(-3.5, -3.5, 7.0, 7.0), LEER.into()];
    let fields = if mit_kennz { vec![feld("sKen", [-58.0, -11.0, 50.0, 18.0], 18.0, 2), feld("sTyp", [-43.0, -23.0, 35.0, 12.0], 12.0, 2)] } else { vec![] };
    let w = if pname == "PE" { 16.0 } else { 15.0 };
    spec(id, name, kind, typ, stream, vec![], fields, vec![pin(pname, [0.0, 0.0], [5.0, -7.0, w, 12.0])], [-4.0, -4.0, 8.0, 8.0])
}

/// Leiterkennzeichnung: kurzer Schrägstrich über der Ader.
fn leiter(id: &str, name: &str, kind: &str, mit_kennz: bool) -> SymbolSpec {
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

/// Verweis auf das nächste (`>`) oder vorige (`<`) Blatt: Ader mit offenem Pfeil.
fn verweis(id: &str, rechts: bool) -> SymbolSpec {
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

// ---------------------------------------------------------------- Schalt- und Schutzgeräte

/// Ein Pol eines Schaltgeräts zwischen `top` (Anschluss oben, y = 0) und `bottom`: Zuleitung, festes
/// Kontaktstück mit Kennzeichen (Kreuz = Leistungsschalter, Querstrich = Trenner), offenes Schaltstück.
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

/// Mechanische Wirkverbindung (gestrichelt) quer über die Pole bis zum Antrieb links bei `x_hand`.
fn wirklinie(y: f64, x_hand: f64, x_end: f64) -> Vec<String> {
    vec![STRICH.into(), line([x_hand + 4.0, y], [x_end, y]), DURCH.into()]
}

/// Handantrieb links: kleiner Griff (Kasten mit Hebel).
fn handantrieb(x: f64, y: f64) -> Vec<String> {
    vec![line([x, y - 5.0], [x, y + 5.0]), line([x - 5.0, y + 5.0], [x, y + 5.0]), line([x - 5.0, y - 5.0], [x, y - 5.0])]
}

/// Motorschutzschalter 3-polig: Leistungsschalter-Pole, darunter Auslöser (thermisch und magnetisch).
fn motorschutz() -> SymbolSpec {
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

/// Trennschalter 3-polig: Schaltglieder mit Trennfunktion, Handantrieb.
fn trennschalter() -> SymbolSpec {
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

/// Leitungsschutzschalter: `pole` Leistungsschalter-Pole bei x = 0, 20 … (bei 1L nur x = 0), dazu
/// optional ein geschalteter Neutralleiter rechts (1LN).
fn ls(id: &str, name: &str, typ: &str, xs: &[f64], n_bei: Option<f64>, fields: Vec<FieldSpec>) -> SymbolSpec {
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

// ---------------------------------------------------------------- Verbraucher und Fühler

fn geraet_felder(x: f64) -> Vec<FieldSpec> {
    vec![
        feld("sKen", [x - 25.0, -98.0, 50.0, 18.0], 18.0, 1),
        feld("sOrt", [x - 22.5, -113.0, 45.0, 15.0], 15.0, 1),
        feld("sTyp", [x - 35.0, -125.0, 70.0, 12.0], 12.0, 1),
        feld("sTx1", [x - 50.0, -153.0, 100.0, 18.0], 18.0, 1),
    ]
}

/// Drehstrommotor: Kreis mit «M» und «3~», Zuleitungen U1 V1 W1, Schutzleiter an das Gehäuse.
fn motor() -> SymbolSpec {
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

/// Elektroheizung 3-phasig: Heizelement (Kasten mit Heizband), Schutzleiter an das Gehäuse.
fn heizung() -> SymbolSpec {
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    for x in [-20.0, 0.0, 20.0] {
        s.push(line([x, 0.0], [x, -30.0]));
    }
    s.extend([line([40.0, 0.0], [40.0, -48.0]), line([40.0, -48.0], [26.0, -48.0])]);
    s.extend([WEISS.to_string(), rect(-26.0, -66.0, 52.0, 36.0), LEER.into()]);
    // Heizband: Zickzack quer durch den Kasten
    let zz: Vec<P> = (0..=8).map(|k| [-20.0 + 5.0 * k as f64, if k % 2 == 0 { -42.0 } else { -54.0 }]).collect();
    for w in zz.windows(2) {
        s.push(line(w[0], w[1]));
    }
    let pins = vec![pin_r("L1", -20.0, 0.0, -15.0), pin_r("L2", 0.0, 0.0, -15.0), pin_r("L3", 20.0, 0.0, -15.0), PinSpec { rect: [43.0, -15.0, 16.0, 12.0], ..pin_r("PE", 40.0, 0.0, -15.0) }];
    let mut f = geraet_felder(0.0);
    f[2] = feld("sTyp", [-25.0, -125.0, 50.0, 12.0], 12.0, 1);
    spec("FEE001", "Heizung 3PE", "MGer_E", "<E3L>", s, vec![], f, pins, [-26.0, -66.0, 68.0, 66.0])
}

/// Temperaturfühler Pt100 in Dreileiterschaltung: Widerstand mit Temperaturpfeil, zwei Adern an das
/// untere Ende, eine an das obere.
fn fuehler_pt100() -> SymbolSpec {
    let mut s = vec!["lcaps 1".to_string(), "ljoin 1".into(), "lsize 1".into()];
    s.extend([line([20.0, 0.0], [20.0, -16.0]), line([0.0, 0.0], [0.0, -46.0]), line([40.0, 0.0], [40.0, -46.0]), line([0.0, -46.0], [40.0, -46.0]), line([20.0, -46.0], [20.0, -40.0])]);
    s.extend([WEISS.to_string(), rect(14.0, -40.0, 12.0, 24.0), LEER.into()]);
    // nichtlineare Veränderbarkeit: Schrägstrich mit kurzem waagrechtem Ende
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

/// Abgang mit `n` Anschlüssen (Verbraucher ausserhalb des Schranks): Kasten mit Pfeil nach aussen.
fn abgang(id: &str, n: usize, fields: Vec<FieldSpec>) -> SymbolSpec {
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

/// Alle Gruppen der Bibliothek.
pub fn groups() -> Vec<GroupSpec> {
    let g = |code: &str, name: &str, list: Vec<(&str, SymbolSpec)>| GroupSpec { code: code.into(), name: name.into(), symbols: list.into_iter().map(|(i, s)| (i.to_string(), s)).collect() };
    let ls_felder = |x: f64| {
        vec![
            feld("sKen", [x - 75.0, -32.0, 50.0, 18.0], 18.0, 2),
            feld("sTyp", [x - 65.0, -59.0, 55.0, 12.0], 12.0, 2),
            FieldSpec { sample: "A".into(), ..feld("sTx1", [x - 70.0, -47.0, 45.0, 15.0], 15.0, 2) },
        ]
    };
    vec![
        g(
            "X",
            "Klemmen",
            vec![
                ("001", klemme("FEX001", "Klemme ST (Kennz.)", "MKle_X", "<XL>", "00", true)),
                ("002", klemme("FEX002", "Klemme ST (ohne)", "mKle_X", "<XL>", "00", false)),
                ("003", klemme("FEX003", "Klemme N", "mKle_X", "", "N", false)),
                ("004", klemme("FEX004", "Klemme PE", "mKle_X", "", "PE", false)),
            ],
        ),
        g("W", "Leiter und Kabel", vec![("001", leiter("FEW001", "Leiter L (mit Kennz.)", "MKab_W", true)), ("002", leiter("FEW002", "Leiter L (ohne Kennz.)", "mKab_W", false))]),
        g("V", "Verweise", vec![("001", verweis("FEV001", true)), ("002", verweis("FEV002", false))]),
        g("Q", "Schaltgeräte", vec![("001", motorschutz()), ("002", trennschalter())]),
        g(
            "F",
            "Leitungsschutz",
            vec![
                ("001", ls("FEF001", "LS 1L", "<FLS1L>", &[0.0], None, ls_felder(0.0))),
                ("002", ls("FEF002", "LS 3L", "<FLS3L>", &[-20.0, 0.0, 20.0], None, ls_felder(-20.0))),
                (
                    "003",
                    ls("FEF003", "LS 1LN", "<FLS1LN>", &[0.0], Some(20.0), {
                        let mut f = ls_felder(0.0);
                        f[1] = feld("sTyp", [-70.0, -59.0, 60.0, 12.0], 12.0, 2);
                        f
                    }),
                ),
            ],
        ),
        g("M", "Motoren", vec![("001", motor())]),
        g("E", "Heizungen", vec![("001", heizung())]),
        g("R", "Fühler", vec![("001", fuehler_pt100())]),
        g(
            "L",
            "Abgänge",
            vec![
                (
                    "003",
                    abgang(
                        "FEL003",
                        3,
                        vec![
                            feld("sKen", [-5.0, -78.0, 50.0, 18.0], 18.0, 1),
                            feld("sOrt", [-2.0, -93.0, 45.0, 15.0], 15.0, 1),
                            feld("sTyp", [-10.0, -105.0, 60.0, 12.0], 12.0, 1),
                            feld("sTx1", [-30.0, -133.0, 100.0, 18.0], 18.0, 1),
                            feld("sBem", [-10.0, -37.0, 60.0, 12.0], 12.0, 1),
                        ],
                    ),
                ),
                (
                    "005",
                    abgang(
                        "FEL005",
                        5,
                        vec![
                            feld("sKen", [15.0, -78.0, 50.0, 18.0], 18.0, 1),
                            feld("sOrt", [18.0, -93.0, 45.0, 15.0], 15.0, 1),
                            feld("sTyp", [5.0, -108.0, 70.0, 15.0], 15.0, 1),
                            feld("sTx1", [-15.0, -133.0, 110.0, 18.0], 18.0, 1),
                            feld("sBem", [-10.0, -37.0, 100.0, 12.0], 12.0, 1),
                        ],
                    ),
                ),
            ],
        ),
    ]
}

/// Schreibt (oder erneuert) die Bibliothek in `<Firma>/Symbole/` und gibt ihren Ordner zurück.
pub fn create_electro_library(company_dir: &Path) -> std::io::Result<PathBuf> {
    write_library(&company_dir.join("Symbole"), LIB_NAME, SECTOR, &groups())
}

#[cfg(test)]
mod tests {
    use super::*;
    use msformat::library::{Library, SymbolFile};

    #[test]
    fn bibliothek_wird_geschrieben_und_gelesen() {
        let dir = std::env::temp_dir().join(format!("msproject-elektro-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = create_electro_library(&dir).unwrap();
        let lib = Library::open(&root);
        let mut n = 0;
        for g in groups() {
            for (_, spec) in g.symbols {
                let p = lib.find(&spec.id).unwrap_or_else(|| panic!("{} fehlt", spec.id));
                let s = SymbolFile::load(&p).unwrap();
                assert_eq!(s.id(), spec.id);
                assert_eq!(s.name(), spec.name);
                assert_eq!(s.kind().trim(), spec.kind);
                assert_eq!(s.pins().len(), spec.pins.len(), "{}", spec.id);
                assert_eq!(s.raw.to_bytes(), std::fs::read(&p).unwrap(), "Rundlauf {}", spec.id);
                n += 1;
            }
        }
        assert_eq!(n, 18);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Die Anschlüsse liegen dort, wo Pakete und Feldabgänge sie erwarten (20-pt-Raster, Pole oben/unten).
    #[test]
    fn anschluesse_wie_erwartet() {
        let all: Vec<SymbolSpec> = groups().into_iter().flat_map(|g| g.symbols.into_iter().map(|(_, s)| s)).collect();
        let pins = |id: &str| all.iter().find(|s| s.id == id).unwrap().pins();
        assert_eq!(
            pins("FEQ001").iter().map(|p| (p.0.as_str(), p.1)).collect::<Vec<_>>(),
            vec![("1", [-20.0, 0.0]), ("2", [-20.0, -70.0]), ("3", [0.0, 0.0]), ("4", [0.0, -70.0]), ("5", [20.0, 0.0]), ("6", [20.0, -70.0])]
        );
        assert_eq!(pins("FEM001").iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), vec!["U1", "V1", "W1", "PE"]);
        assert_eq!(pins("FEF003").iter().map(|p| (p.0.as_str(), p.1)).collect::<Vec<_>>(), vec![("1", [0.0, 0.0]), ("2", [0.0, -40.0]), ("3", [20.0, 0.0]), ("4", [20.0, -40.0])]);
        assert_eq!(pins("FER001").len(), 3);
        for s in &all {
            for (_, p) in s.pins() {
                assert_eq!(p[0] % 20.0, 0.0, "{} Anschluss ausserhalb des Rasters", s.id);
            }
        }
    }
}
