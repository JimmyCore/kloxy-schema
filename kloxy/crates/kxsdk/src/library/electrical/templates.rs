//! Starting symbols of the symbol editor.

use super::coils::{spule, Platz};
use super::contacts::{hauptkontakt, kontakt, umschalter, Glied};
use super::draw::{feld, line, pin_r, rect, spec, LEER, WEISS};
use super::terminals::{klemme, leiter, verweis};
use kxewf::symwrite::SymbolSpec;

/// Template for the symbol editor (`symkinds::template`): per kind one symbol of this library as a starting point.
pub(crate) fn vorlage(key: &str) -> Option<SymbolSpec> {
    Some(match key {
        "geraet" => {
            // device with two pins: box in the middle, fields on the left
            let s = vec![
                "lcaps 1".to_string(),
                "ljoin 1".into(),
                "lsize 1".into(),
                line([0.0, 0.0], [0.0, -15.0]),
                WEISS.into(),
                rect(-15.0, -45.0, 30.0, 30.0),
                LEER.into(),
                line([0.0, -45.0], [0.0, -60.0]),
            ];
            let fields = vec![feld("sKen", [-72.0, -32.0, 52.0, 18.0], 18.0, 2), feld("sTyp", [-72.0, -44.0, 52.0, 12.0], 12.0, 2), feld("sTx1", [-72.0, -56.0, 52.0, 12.0], 12.0, 2)];
            spec("", "", "MGer_B", "", s, vec![], fields, vec![pin_r("1", 0.0, 0.0, -12.0), pin_r("2", 0.0, -60.0, -3.0)], [-16.0, -60.0, 32.0, 60.0])
        }
        "hauptelement" => spule("", "", "", &[Platz("NC_0", &["13", "14"]), Platz("NO_0", &["21", "22"])]),
        "schliesser" => kontakt("", "", "LKon_NC", Glied::Schliesser, "13", "14"),
        "oeffner" => kontakt("", "", "LKon_NO", Glied::Oeffner, "21", "22"),
        "umschalter" => umschalter(),
        "hauptkontakt" => hauptkontakt(),
        "klemme.erste" => klemme("", "", "MKle_X", "", "00", true),
        "klemme.folgende" => klemme("", "", "mKle_X", "", "00", false),
        "kabel" => leiter("", "", "MKab_W", true),
        "ader" => leiter("", "", "mKab_W", false),
        "verweis.vor" => verweis("", true),
        "verweis.zurueck" => verweis("", false),
        "sps" => {
            let s = vec!["lsize 1".to_string(), rect(0.0, -60.0, 120.0, 60.0)];
            spec("", "", "lMod_000", "", s, vec![], vec![feld("sKen", [2.0, -18.0, 60.0, 15.0], 15.0, 0)], vec![], [0.0, -60.0, 120.0, 60.0])
        }
        "grafik" => spec("", "", "", "", vec![], vec![], vec![], vec![], [-10.0, -10.0, 20.0, 20.0]),
        _ => return None,
    })
}
