//! Starting symbols of the symbol editor.

use super::coils::{spule, Platz};
use super::contacts::{hauptkontakt, kontakt, umschalter, Glied};
use super::draw::{feld, pin_r, spec};
use super::terminals::{klemme, leiter, verweis};
use crate::library::sketch::{Sketch, WHITE};
use kxmodel::symbol::{Filling, SymbolDefinition};
use kxmodel::{Field, Role};

/// Template for the symbol editor (`symkinds::template`): per kind one symbol of this library as a starting point.
pub(crate) fn vorlage(key: &str) -> Option<SymbolDefinition> {
    Some(match key {
        "geraet" => {
            // device with two pins: box in the middle, fields on the left
            let mut s = Sketch::new();
            s.line([0.0, 0.0], [0.0, -15.0]).fill(WHITE).rect(-15.0, -45.0, 30.0, 30.0).fill(Filling::Clear).line([0.0, -45.0], [0.0, -60.0]);
            let fields = vec![feld(Field::Tag, [-72.0, -32.0, 52.0, 18.0], 18.0, 2), feld(Field::Type, [-72.0, -44.0, 52.0, 12.0], 12.0, 2), feld(Field::Text(1), [-72.0, -56.0, 52.0, 12.0], 12.0, 2)];
            spec("", "", Role::Main, "Ger_B", "", s, fields, vec![pin_r("1", 0.0, 0.0, -12.0), pin_r("2", 0.0, -60.0, -3.0)], [-16.0, -60.0, 32.0, 60.0])
        }
        "hauptelement" => spule("", "", "", &[Platz("NC_0", &["13", "14"]), Platz("NO_0", &["21", "22"])]),
        "schliesser" => kontakt("", "", "Kon_NC", Glied::Schliesser, "13", "14"),
        "oeffner" => kontakt("", "", "Kon_NO", Glied::Oeffner, "21", "22"),
        "umschalter" => umschalter(),
        "hauptkontakt" => hauptkontakt(),
        "klemme.erste" => klemme("", "", Role::Main, "", "00", true),
        "klemme.folgende" => klemme("", "", Role::Part, "", "00", false),
        "kabel" => leiter("", "", Role::Main, true),
        "ader" => leiter("", "", Role::Part, false),
        "verweis.vor" => verweis("", true),
        "verweis.zurueck" => verweis("", false),
        "sps" => {
            let mut s = Sketch::new();
            s.rect(0.0, -60.0, 120.0, 60.0);
            spec("", "", Role::LinkedPart, "Mod_000", "", s, vec![feld(Field::Tag, [2.0, -18.0, 60.0, 15.0], 15.0, 0)], vec![], [0.0, -60.0, 120.0, 60.0])
        }
        "grafik" => spec("", "", Role::Other, "", "", Sketch::new(), vec![], vec![], [-10.0, -10.0, 20.0, 20.0]),
        _ => return None,
    })
}
