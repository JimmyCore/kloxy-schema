//! The groups of the library: which symbol gets which id, name and text fields.

use super::coils::{spule, Platz, HAUPT};
use super::contacts::{hauptkontakt, kontakt, not_halt, taster, ueberstrom_schliesser, umschalter, Glied};
use super::devices::{abgang, fuehler_pt100, heizung, leuchtmelder, motor, netzgeraet, rauchmelder};
use super::draw::feld;
use super::switchgear::{ls, motorschutz, trennschalter};
use super::terminals::{geraeteklemme, geraetename, klemme, leiter, sicherungsklemme, trennklemme, verweis};
use kxewf::symwrite::{FieldSpec, GroupSpec, SymbolSpec};

/// All groups of the library.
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
                ("005", trennklemme()),
                ("006", sicherungsklemme()),
                ("007", geraeteklemme()),
                ("008", geraetename()),
            ],
        ),
        g("W", "Leiter und Kabel", vec![("001", leiter("FEW001", "Leiter L (mit Kennz.)", "MKab_W", true)), ("002", leiter("FEW002", "Leiter L (ohne Kennz.)", "mKab_W", false))]),
        g("V", "Verweise", vec![("001", verweis("FEV001", true)), ("002", verweis("FEV002", false))]),
        g("Q", "Schaltgeräte", vec![("001", motorschutz()), ("002", trennschalter())]),
        g(
            "K",
            "Schütze und Relais",
            vec![
                ("001", spule("FEK001", "Schütz -10", "<K3L-10>", &[HAUPT[0].clone(), HAUPT[1].clone(), HAUPT[2].clone(), Platz("NC_0", &["13", "14"])])),
                ("002", spule("FEK002", "Schütz -11", "<K3L-11>", &[HAUPT[0].clone(), HAUPT[1].clone(), HAUPT[2].clone(), Platz("NC_0", &["13", "14"]), Platz("NO_0", &["21", "22"])])),
                ("003", spule("FEK003", "Hilfsschütz -22E", "<KH-22>", &[Platz("NC_0", &["13", "14"]), Platz("NO_0", &["21", "22"]), Platz("NO_0", &["31", "32"]), Platz("NC_0", &["43", "44"])])),
                ("004", spule("FEK004", "Relais 2 Umschalter", "<KR-2>", &[Platz("NS_0", &["11", "12", "14"]), Platz("NS_0", &["21", "22", "24"])])),
            ],
        ),
        g(
            "1",
            "Kontakte",
            vec![
                ("001", kontakt("FE1001", "Schliesser", "LKon_NC", Glied::Schliesser, "13", "14")),
                ("002", kontakt("FE1002", "Öffner", "LKon_NO", Glied::Oeffner, "21", "22")),
                ("003", umschalter()),
                ("004", hauptkontakt()),
                ("005", ueberstrom_schliesser()),
            ],
        ),
        g(
            "S",
            "Taster und Schalter",
            vec![
                ("001", taster("FES001", "Taster Schliesser", "<S01>", Glied::Schliesser, "13", "14")),
                ("002", taster("FES002", "Taster Öffner", "<S10>", Glied::Oeffner, "21", "22")),
                ("003", not_halt()),
            ],
        ),
        g("H", "Melder", vec![("001", leuchtmelder())]),
        g("T", "Netzgeräte", vec![("001", netzgeraet())]),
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
        g("B", "Melder und Wächter", vec![("001", rauchmelder())]),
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
