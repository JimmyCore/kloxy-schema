//! Symbol roles: which symbol serves a task (first terminal of a strip, PE terminal, motor 3~ …).
//!
//! Terminal tool, field feeder, inserting on rails, parts bar, quick choice and the AI tools ask here for their
//! symbol instead of searching the libraries themselves, so every way places the same terminal.
//!
//! Order of resolution: the choice in the company standard (`Standard::symbol_roles`, role → symbol id), then the
//! role's defaults (own company symbols first, then base symbols), then a fallback by kind and words in the name
//! (company libraries first).

use crate::tools::SymInfo;
use std::collections::BTreeMap;

/// A role.
#[derive(Clone, Copy, Debug)]
pub struct RoleDef {
    /// key in the company standard (`klemme.erste`)
    pub key: &'static str,
    /// label in the settings
    pub label: &'static str,
    /// short label of the quick choice; empty: the role does not appear there
    pub short: &'static str,
    /// principle symbol (principle diagram) instead of an electrical one
    pub principle: bool,
    /// required symbol kind (`MKle_X`); empty: any
    pub kind: &'static str,
    /// defaults in this order (library ids)
    pub ids: &'static [&'static str],
    /// fallback: one of these words in the symbol name (lower case)
    pub words: &'static [&'static str],
}

const fn e(key: &'static str, label: &'static str, short: &'static str, kind: &'static str, ids: &'static [&'static str], words: &'static [&'static str]) -> RoleDef {
    RoleDef { key, label, short, principle: false, kind, ids, words }
}

const fn p(key: &'static str, label: &'static str, ids: &'static [&'static str], words: &'static [&'static str]) -> RoleDef {
    RoleDef { key, label, short: label, principle: true, kind: "", ids, words }
}

/// All roles. Electrical first; the order is the one of the quick choice.
pub const ROLES: &[RoleDef] = &[
    e("klemme.erste", "Klemme, erste der Leiste", "Klemme", "MKle_X", &["FEX001", "ETX001"], &["klemme"]),
    e("klemme.folgende", "Klemme, folgende", "", "mKle_X", &["FEX002", "ETX002"], &["klemme"]),
    e("klemme.n", "Klemme N", "", "mKle_X", &["FEX003"], &["klemme n"]),
    e("klemme.pe", "Klemme PE", "", "mKle_X", &["FEX004", "ETX004"], &["klemme pe"]),
    e("klemme.trenn", "Trennklemme", "", "mKle_X", &["FEX005"], &["trennklemme"]),
    e("klemme.sicherung", "Sicherungsklemme", "", "mKle_X", &["FEX006"], &["sicherungsklemme"]),
    e("leiter.erste", "Kabelader mit Kennzeichen", "", "MKab_W", &["FEW001", "ETW001"], &["leiter l (mit"]),
    e("leiter.folgende", "Kabelader", "", "mKab_W", &["FEW002", "ETW002"], &["leiter l (ohne"]),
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

/// The role of a key.
pub fn def(key: &str) -> Option<&'static RoleDef> {
    ROLES.iter().find(|r| r.key == key)
}

/// The role a placed terminal has in the company standard. `first`: first terminal of its strip (carries the tag);
/// `symbol`: its library symbol; `kind`: its kind (`PlacementInfo::terminal`). A known symbol of a special terminal
/// keeps its role; else the kind gives it.
pub fn terminal_role(first: bool, symbol: &str, kind: kxmodel::TerminalKind) -> &'static str {
    use kxmodel::TerminalKind;
    if first {
        return "klemme.erste";
    }
    const SPECIAL: [&str; 4] = ["klemme.trenn", "klemme.sicherung", "klemme.pe", "klemme.n"];
    if let Some(r) = SPECIAL.iter().filter_map(|k| def(k)).find(|r| r.ids.iter().any(|i| i.eq_ignore_ascii_case(symbol.trim()))) {
        return r.key;
    }
    match kind {
        TerminalKind::Disconnect => "klemme.trenn",
        TerminalKind::Fuse => "klemme.sicherung",
        TerminalKind::PE => "klemme.pe",
        TerminalKind::N => "klemme.n",
        TerminalKind::Through => "klemme.folgende",
    }
}

/// Symbol of a company library ("Firma …")? Those come first in the fallback.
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

/// Does the symbol's kind fit the role? Otherwise a choice in the company standard does not count ([`resolve`]).
pub fn kind_fits(r: &RoleDef, s: &SymInfo) -> bool {
    r.kind.is_empty() || s.kind.trim() == r.kind
}

/// The symbol of a role: the company standard's choice (`chosen`, role → id), else the defaults, else kind and name
/// (company libraries first). A choice whose symbol is missing or whose kind does not fit does not count.
pub fn resolve<'a>(index: &'a [SymInfo], chosen: &BTreeMap<String, String>, key: &str) -> Option<&'a SymInfo> {
    let r = def(key)?;
    if let Some(s) = chosen.get(key).and_then(|id| by_id(index, id)).filter(|s| kind_fits(r, s)) {
        return Some(s);
    }
    if let Some(s) = r.ids.iter().filter_map(|id| by_id(index, id)).find(|s| kind_fits(r, s)) {
        return Some(s);
    }
    // principle symbols have no electrical kind: the fallback takes no terminal or motor with a fitting name
    let fits = |s: &&SymInfo| kind_fits(r, s) && (!r.principle || s.kind.trim().is_empty()) && (r.words.is_empty() || r.words.iter().any(|w| s.name.to_lowercase().contains(w)));
    index.iter().filter(|s| own(s)).find(fits).or_else(|| index.iter().find(fits))
}

/// Symbols that may serve the role (choice in the settings): the required kind, else the kind of today's symbol.
/// Company libraries first, at most `max`.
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
        // without a company symbol: the base symbol
        let base: Vec<SymInfo> = idx.into_iter().filter(|s| s.id.starts_with("ET")).collect();
        assert_eq!(resolve(&base, &none, "klemme.erste").unwrap().id, "ETX001");
        assert_eq!(resolve(&base, &none, "motor.3ph").unwrap().id, "ETM005");
        // without Firma Elektro: the default's base symbol, no special role for the old box library
        let kasten: Vec<SymInfo> = index().into_iter().filter(|s| !s.id.starts_with("FE")).collect();
        assert_eq!(resolve(&kasten, &none, "klemme.pe").unwrap().id, "ETX004");
        assert!(resolve(&base, &none, "klemme.n").is_none(), "keine Klemme N: kein Rückfall auf eine andere Klemme");
    }

    #[test]
    fn the_standards_choice_wins_if_it_fits() {
        let idx = index();
        let mut chosen = BTreeMap::new();
        chosen.insert("klemme.erste".to_string(), "abc101".to_string());
        assert_eq!(resolve(&idx, &chosen, "klemme.erste").unwrap().id, "ABC101");
        // wrong kind or missing symbol: the default applies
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

    #[test]
    fn a_placed_terminal_keeps_its_kind_of_role() {
        let kind = |name: &str, number: &str| kxewf::estimate::terminal_kind(name, number).value;
        assert_eq!(terminal_role(true, "ETX001", kind("Klemme mit Kennz.", "1")), "klemme.erste");
        assert_eq!(terminal_role(true, "ETX001", kind("Klemme", "PE")), "klemme.erste", "the first carries the tag, whatever its kind");
        assert_eq!(terminal_role(false, "ETX002", kind("Klemme", "7")), "klemme.folgende");
        assert_eq!(terminal_role(false, "etx004", kind("Klemme PE", "PE")), "klemme.pe");
        assert_eq!(terminal_role(false, "ETX002", kind("Klemme", "pe")), "klemme.pe");
        assert_eq!(terminal_role(false, "ETX002", kind("Klemme", "N")), "klemme.n");
        assert_eq!(terminal_role(false, "XYZ123", kind("Trennklemme 4 mm²", "3")), "klemme.trenn");
        assert_eq!(terminal_role(false, "FEX006", kind("", "3")), "klemme.sicherung", "a known fuse terminal symbol wins over the kind");
    }
}
