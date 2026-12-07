//! Symbol-Rollen: welches Symbol für eine Aufgabe gilt (erste Klemme einer Leiste, Klemme PE, Motor 3~ …).
//!
//! Klemmen-Werkzeug, Feldabgang, Einfügen auf Netzschienen, Bauteile-Leiste, Schnellauswahl und die KI-Werkzeuge
//! fragen hier nach ihrem Symbol, statt selbst in den Bibliotheken zu suchen. So setzt jeder Weg dieselbe Klemme
//! (Plan `docs/symbolbibliothek-plan.md`, Abschnitt 3.2).
//!
//! Reihenfolge der Auflösung: die Wahl im Firmenstandard (`Standard::symbol_roles`, Rolle → Symbol-Id), dann die
//! Vorgaben der Rolle (eigene Firmensymbole zuerst, dann Grundsymbole), dann ein Rückfall über Art und Wörter im Namen
//! (Firmenbibliotheken zuerst).

use crate::agent_tools::SymInfo;
use std::collections::BTreeMap;

/// Eine Rolle.
#[derive(Clone, Copy, Debug)]
pub struct RoleDef {
    /// Schlüssel im Firmenstandard (`klemme.erste`)
    pub key: &'static str,
    /// Beschriftung in den Einstellungen
    pub label: &'static str,
    /// kurze Beschriftung der Schnellauswahl; leer: die Rolle erscheint dort nicht
    pub short: &'static str,
    /// Prinzip-Symbol (Prinzipschema) statt Elektro-Symbol
    pub principle: bool,
    /// verlangte Symbolart (`MKle_X`); leer: jede
    pub kind: &'static str,
    /// Vorgaben in dieser Reihenfolge (Bibliotheks-Ids)
    pub ids: &'static [&'static str],
    /// Rückfall: eines dieser Wörter im Symbolnamen (klein geschrieben)
    pub words: &'static [&'static str],
}

const fn e(key: &'static str, label: &'static str, short: &'static str, kind: &'static str, ids: &'static [&'static str], words: &'static [&'static str]) -> RoleDef {
    RoleDef { key, label, short, principle: false, kind, ids, words }
}

const fn p(key: &'static str, label: &'static str, ids: &'static [&'static str], words: &'static [&'static str]) -> RoleDef {
    RoleDef { key, label, short: label, principle: true, kind: "", ids, words }
}

/// Alle Rollen. Elektro zuerst; die Reihenfolge ist die der Schnellauswahl.
pub const ROLES: &[RoleDef] = &[
    e("klemme.erste", "Klemme, erste der Leiste", "Klemme", "MKle_X", &["FEX001", "FKX001", "ETX001"], &["klemme"]),
    e("klemme.folgende", "Klemme, folgende", "", "mKle_X", &["FEX002", "FKX002", "ETX002"], &["klemme"]),
    e("klemme.n", "Klemme N", "", "mKle_X", &["FEX003"], &["klemme n"]),
    e("klemme.pe", "Klemme PE", "", "mKle_X", &["FEX004", "ETX004"], &["klemme pe"]),
    e("klemme.trenn", "Trennklemme", "", "mKle_X", &["FEX005"], &["trennklemme"]),
    e("klemme.sicherung", "Sicherungsklemme", "", "mKle_X", &["FEX006"], &["sicherungsklemme"]),
    e("leiter.erste", "Kabelader mit Kennzeichen", "", "MKab_W", &["FEW001", "FKW001", "ETW001"], &["leiter l (mit"]),
    e("leiter.folgende", "Kabelader", "", "mKab_W", &["FEW002", "FKW002", "ETW002"], &["leiter l (ohne"]),
    e("verweis.vor", "Verweis vor (>)", "", "lAbb_nxt", &["FEV001"], &["verweis"]),
    e("verweis.zurueck", "Verweis zurück (<)", "", "lAbb_prv", &["FEV002"], &["verweis"]),
    e("motor.3ph", "Motor 3~", "Motor 3~", "", &["FEM001", "ETM005"], &["drehstrommotor", "motor"]),
    e("schuetz", "Schütz", "Schütz", "", &["FEK001", "ETK001"], &["schütz -11", "schütz"]),
    e("hilfsschuetz", "Hilfsschütz", "Hilfsschütz", "", &["FEK003", "ETK004"], &["hilfsschütz"]),
    e("relais", "Relais", "", "", &["FEK004", "ETK009"], &["relais"]),
    e("schliesser", "Schliesser", "Schliesser", "", &["FE1001", "ET1001"], &["schliesser"]),
    e("oeffner", "Öffner", "Öffner", "", &["FE1002", "ET1002"], &["öffner"]),
    e("umschalter", "Umschalter", "", "", &["FE1003", "ET1003"], &["umschalter"]),
    e("hauptkontakt", "Hauptkontakt 3-polig", "", "", &["FE1004", "ET1007"], &["hauptkontakt 3"]),
    e("hilfskontakt.ueberstrom", "Hilfskontakt Überstrom", "", "", &["FE1005", "ET1017"], &["überstrom schliesser"]),
    e("taster", "Taster", "Taster", "", &["FES001"], &["taster"]),
    e("taster.oeffner", "Taster Öffner", "", "", &["FES002"], &["taster öffner"]),
    e("motorschutz", "Motorschutzschalter", "Motorschutz", "", &["FEQ001", "ETQ007"], &["motorschutzschalter"]),
    e("trennschalter", "Trennschalter", "", "", &["FEQ002"], &["trennschalter"]),
    e("ls.1l", "Leitungsschutz 1L", "LS", "", &["FEF001", "ETF005"], &["ls 1l", "leitungsschutz"]),
    e("ls.3l", "Leitungsschutz 3L", "", "", &["FEF002"], &["ls 3l"]),
    e("ls.1ln", "Leitungsschutz 1LN", "", "", &["FEF003"], &["ls 1ln"]),
    e("sicherung", "Sicherung", "Sicherung", "", &["ETF001"], &["sicherung"]),
    e("leuchte", "Leuchtmelder", "Leuchte", "", &["FEH001", "ETH001"], &["leuchtmelder", "glühlampe", "lampe"]),
    e("netzgeraet", "Netzgerät 24 V DC", "", "", &["FET001", "ETT017"], &["netzgerät"]),
    e("thermorelais", "Thermorelais", "Thermorelais", "", &[], &["thermorelais"]),
    e("heizung", "Heizung", "", "", &["FEE001"], &["heizung"]),
    e("fuehler.pt100", "Fühler PT100", "", "", &["FER001"], &["pt100"]),
    p("prinzip.pumpe", "Pumpe", &["FHP001", "KTM003"], &["pumpe"]),
    p("prinzip.absperr", "Absperrarmatur", &["FHP002", "KTY001"], &["durchgangsventil", "absperr"]),
    p("prinzip.regelventil2", "Regelventil 2-Weg", &["FHP005"], &["regelventil 2-weg"]),
    p("prinzip.dreiweg", "Dreiwegventil", &["FHP006", "KTY003"], &["dreiwegventil"]),
    p("prinzip.rueckschlag", "Rückschlagventil", &["FHP003"], &["rückschlag"]),
    p("prinzip.strangregulier", "Strangregulierventil", &["FHP004"], &["strangregulier"]),
    p("prinzip.luftklappe", "Luftklappe", &["FHP008", "KTZ001"], &["luftklappe"]),
    p("prinzip.ventilator", "Ventilator", &["FHP031", "KTL001"], &["ventilator"]),
    p("prinzip.waermetauscher", "Wärmetauscher", &["FHP019", "KTD008"], &["wärmetauscher"]),
    p("prinzip.lufterhitzer", "Lufterhitzer", &["FHP032", "KTE001"], &["lufterhitzer"]),
    p("prinzip.luftkuehler", "Luftkühler", &["FHP033", "KTE003"], &["luftkühler"]),
    p("prinzip.luftfilter", "Luftfilter", &["FHP034", "KTE008"], &["luftfilter"]),
    p("prinzip.heizkessel", "Heizkessel", &["FHP016", "KTD004"], &["heizkessel"]),
    p("prinzip.speicher", "Speicher", &["FHP017", "KTD006"], &["speicher"]),
    p("prinzip.pufferspeicher", "Pufferspeicher", &["FHP018"], &["pufferspeicher"]),
    p("prinzip.ausdehnung", "Ausdehnungsgefäss", &["FHP007"], &["ausdehnungsgefäss", "ausdehnung"]),
    p("prinzip.sicherheitsventil", "Sicherheitsventil", &["FHP010"], &["sicherheitsventil"]),
    p("prinzip.waermepumpe", "Wärmepumpe", &["FHP011"], &["wärmepumpe"]),
    p("prinzip.heizkoerper", "Heizkörper", &["FHP020"], &["heizkörper"]),
    p("prinzip.verteiler", "Verteiler", &["FHP022"], &["verteiler"]),
    p("prinzip.temperatur", "Temperaturfühler", &["FHP039", "KTB002"], &["temperaturfühler"]),
    p("prinzip.feuchte", "Feuchtefühler", &["FHP040", "KTB004"], &["feuchtefühler"]),
    p("prinzip.druck", "Drucksensor", &["FHP041", "KTB008"], &["drucksensor", "pressostat"]),
    p("prinzip.wrg", "Wärmerückgewinnung", &["FHP013"], &["wärmerückgewinnung"]),
];

/// Die Rolle zu einem Schlüssel.
pub fn def(key: &str) -> Option<&'static RoleDef> {
    ROLES.iter().find(|r| r.key == key)
}

/// Symbol aus einer Firmenbibliothek („Firma …“)? Die gehen im Rückfall vor.
fn own(s: &SymInfo) -> bool {
    s.path.components().any(|c| {
        let c = c.as_os_str().to_string_lossy().to_lowercase();
        c.starts_with("firma ") && c.ends_with(".ewl")
    })
}

fn by_id<'a>(index: &'a [SymInfo], id: &str) -> Option<&'a SymInfo> {
    let id = id.trim();
    (!id.is_empty()).then(|| index.iter().find(|s| s.id.eq_ignore_ascii_case(id))).flatten()
}

fn kind_fits(r: &RoleDef, s: &SymInfo) -> bool {
    r.kind.is_empty() || s.kind.trim() == r.kind
}

/// Das Symbol einer Rolle: die Wahl des Firmenstandards (`chosen`, Rolle → Id), sonst die Vorgaben, sonst Art und
/// Name (Firmenbibliotheken zuerst). Eine Wahl, deren Symbol fehlt oder deren Art nicht passt, gilt nicht.
pub fn resolve<'a>(index: &'a [SymInfo], chosen: &BTreeMap<String, String>, key: &str) -> Option<&'a SymInfo> {
    let r = def(key)?;
    if let Some(s) = chosen.get(key).and_then(|id| by_id(index, id)).filter(|s| kind_fits(r, s)) {
        return Some(s);
    }
    // eine Vorgabe aus den Grundsymbolen (`ETX004`) gilt zuerst als Kopie der Firma Kasten (`FKX004`, gleiche Nummer)
    let kasten = |id: &str| id.strip_prefix("ET").map(|rest| format!("{}{rest}", crate::kastenlib::SECTOR.0));
    let ids = r.ids.iter().flat_map(|id| kasten(id).into_iter().chain(std::iter::once(id.to_string())));
    if let Some(s) = ids.filter_map(|id| by_id(index, &id)).find(|s| kind_fits(r, s)) {
        return Some(s);
    }
    // Prinzip-Symbole haben keine Elektro-Art: im Rückfall keine Klemme oder kein Motor mit passendem Namen
    let fits = |s: &&SymInfo| kind_fits(r, s) && (!r.principle || s.kind.trim().is_empty()) && (r.words.is_empty() || r.words.iter().any(|w| s.name.to_lowercase().contains(w)));
    index.iter().filter(|s| own(s)).find(fits).or_else(|| index.iter().find(fits))
}

/// Symbole, die für die Rolle in Frage kommen (Auswahl in den Einstellungen): gleiche Art wie verlangt, sonst wie das
/// heute gewählte Symbol. Firmenbibliotheken zuerst, höchstens `max`.
pub fn choices<'a>(index: &'a [SymInfo], chosen: &BTreeMap<String, String>, key: &str, max: usize) -> Vec<&'a SymInfo> {
    let Some(r) = def(key) else { return vec![] };
    let kind = if r.kind.is_empty() { resolve(index, chosen, key).map(|s| s.kind.trim().to_string()).unwrap_or_default() } else { r.kind.to_string() };
    let fits = |s: &&SymInfo| s.kind.trim() == kind && (!r.principle || s.pins.is_empty());
    let mut v: Vec<&SymInfo> = index.iter().filter(|s| own(s)).filter(fits).collect();
    v.extend(index.iter().filter(|s| !own(s)).filter(fits));
    v.truncate(max);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sym(id: &str, name: &str, kind: &str, lib: &str) -> SymInfo {
        SymInfo { id: id.into(), name: name.into(), kind: kind.into(), device: true, frame: [0.0; 4], pins: vec![], path: PathBuf::from(format!("C:/x/{lib}.ewl/A/B/001.ews")), group: String::new() }
    }

    fn index() -> Vec<SymInfo> {
        vec![
            sym("ETX001", "Klemme mit Kennz.", "MKle_X", "Symbols"),
            sym("ETX002", "Klemme", "mKle_X", "Symbols"),
            sym("FEX001", "Klemme ST (Kennz.)", "MKle_X", "Firma Elektro"),
            sym("FEX002", "Klemme ST (ohne)", "mKle_X", "Firma Elektro"),
            sym("FEX004", "Klemme PE", "mKle_X", "Firma Elektro"),
            sym("ABC101", "Klemme der Firma", "MKle_X", "Firma Eigene"),
            sym("ETX004", "Klemme PE", "mKle_X", "Symbols"),
            sym("FKX004", "Klemme PE", "mKle_X", "Firma Kasten"),
            sym("ETM005", "Drehstrommotor", "MGer_M", "Symbols"),
        ]
    }

    #[test]
    fn every_key_is_unique() {
        for (i, r) in ROLES.iter().enumerate() {
            assert!(ROLES[i + 1..].iter().all(|o| o.key != r.key), "{} doppelt", r.key);
        }
    }

    #[test]
    fn defaults_take_the_company_symbol_first() {
        let idx = index();
        let none = BTreeMap::new();
        assert_eq!(resolve(&idx, &none, "klemme.erste").unwrap().id, "FEX001");
        assert_eq!(resolve(&idx, &none, "klemme.folgende").unwrap().id, "FEX002");
        assert_eq!(resolve(&idx, &none, "klemme.pe").unwrap().id, "FEX004");
        // ohne Firmensymbol: das Grundsymbol
        let base: Vec<SymInfo> = idx.into_iter().filter(|s| s.id.starts_with("ET")).collect();
        assert_eq!(resolve(&base, &none, "klemme.erste").unwrap().id, "ETX001");
        assert_eq!(resolve(&base, &none, "motor.3ph").unwrap().id, "ETM005");
        // ohne Firma Elektro: die Kopie der Firma Kasten vor dem Grundsymbol
        let kasten: Vec<SymInfo> = index().into_iter().filter(|s| !s.id.starts_with("FE")).collect();
        assert_eq!(resolve(&kasten, &none, "klemme.pe").unwrap().id, "FKX004");
        assert!(resolve(&base, &none, "klemme.n").is_none(), "keine Klemme N: kein Rückfall auf eine andere Klemme");
    }

    #[test]
    fn the_standards_choice_wins_if_it_fits() {
        let idx = index();
        let mut chosen = BTreeMap::new();
        chosen.insert("klemme.erste".to_string(), "abc101".to_string());
        assert_eq!(resolve(&idx, &chosen, "klemme.erste").unwrap().id, "ABC101");
        // falsche Art oder fehlendes Symbol: die Vorgabe gilt
        chosen.insert("klemme.erste".to_string(), "ETM005".to_string());
        assert_eq!(resolve(&idx, &chosen, "klemme.erste").unwrap().id, "FEX001");
        chosen.insert("klemme.erste".to_string(), "XXX999".to_string());
        assert_eq!(resolve(&idx, &chosen, "klemme.erste").unwrap().id, "FEX001");
        assert!(resolve(&idx, &chosen, "gibt.es.nicht").is_none());
    }

    #[test]
    fn choices_are_symbols_of_the_same_kind_company_first() {
        let idx = index();
        let ids: Vec<&str> = choices(&idx, &BTreeMap::new(), "klemme.erste", 10).iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["FEX001", "ABC101", "ETX001"]);
        let motors: Vec<&str> = choices(&idx, &BTreeMap::new(), "motor.3ph", 10).iter().map(|s| s.id.as_str()).collect();
        assert_eq!(motors, ["ETM005"]);
    }
}
