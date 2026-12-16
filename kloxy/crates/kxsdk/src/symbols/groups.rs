//! Discipline groups of the symbols: whoever draws looks for a motor under
//! «Motoren und Antriebe», not in a library. The libraries stay the storage (EWF format, folders in the
//! company folder), the discipline group is the view while drawing.
//!
//! The discipline group mostly follows from the symbol by itself ([`classify`]): first the kind (contact, terminal, cable,
//! reference, enclosure), then words in the name, then the library group («Relais, Schütze»), then the code letter
//! (`MGer_M` → motors). So imported third-party libraries also land in the right place without care. Exceptions
//! and own search words are in the sidecar file `<company folder>/Symbole/einordnung.json` ([`Einordnung`]), by
//! symbol id like `ports.json`; the format of the libraries stays untouched.

use crate::tools::SymInfo;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Name of the sidecar file in the folder `Symbole/` of the company folder.
pub const FILE: &str = "einordnung.json";

/// Eine Fachgruppe.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Fach {
    pub key: &'static str,
    pub title: &'static str,
    /// group of the principle diagram (otherwise electrical)
    pub principle: bool,
    /// was darin liegt (Tooltip)
    pub hint: &'static str,
    /// only found when asked for (cabinet views are no circuit symbols)
    pub aside: bool,
}

const fn fach(key: &'static str, title: &'static str, principle: bool, hint: &'static str) -> Fach {
    Fach { key, title, principle, hint, aside: false }
}

/// The discipline groups in the order of the explorer: electrical from the supply to the field, then principle.
pub const FACH: &[Fach] = &[
    fach("einspeisung", "Einspeisung und Netzgeräte", false, "Netzgerät, Trafo, Einspeisung, USV"),
    fach("schutz", "Schutz", false, "Leitungsschutz, FI, Sicherung, Motorschutz, Überspannung"),
    fach("schalten", "Schalten und Steuern", false, "Schütz, Relais, Taster, Schalter, Hauptschalter"),
    fach("kontakte", "Kontakte", false, "Schliesser, Öffner, Umschalter, Hauptkontakt"),
    fach("antriebe", "Motoren und Antriebe", false, "Motor, Pumpe, Ventilator, Stellantrieb, Umrichter"),
    fach("verbraucher", "Verbraucher", false, "Heizung, Leuchte, Steckdose, Ventil"),
    fach("feld", "Fühler und Wächter", false, "Temperatur, Druck, Feuchte, Wächter, Messumformer"),
    fach("melder", "Melder und Anzeigen", false, "Leuchtmelder, Hupe, Messgerät, Zähler"),
    fach("bus", "SPS und Bus", false, "SPS-Karten und Kanäle, KNX, Bus"),
    fach("verbindung", "Klemmen, Kabel, Verweise", false, "Klemmen, Leiter, Kabel, Stecker, Abgänge, Verweise"),
    fach("rahmen", "Rahmen und Grafik", false, "Gehäuse, Rahmen, Pfeile, Beschriftungen"),
    fach("weitere", "Weitere Elektro-Symbole", false, "Widerstände, Halbleiter, Sicherheitstechnik, Hydraulik und alles ohne eigene Gruppe"),
    Fach { key: "schrank", title: "Schrankansichten", principle: false, hint: "Vorderansichten für den Schrankaufbau", aside: true },
    fach("p.lueftung", "Lüftung", true, "Ventilator, Klappe, Filter, Register, Wärmerückgewinnung"),
    fach("p.waerme", "Heizung, Kälte, Wasser", true, "Pumpe, Wärmeerzeuger, Wärmetauscher, Speicher, Gefäss"),
    fach("p.armaturen", "Ventile und Armaturen", true, "Absperr-, Regel-, Rückschlag- und Sicherheitsventile"),
    fach("p.messen", "Messen und Regeln", true, "Fühler, Wächter, Zähler, Regler, Schaltuhr"),
    fach("p.weitere", "Weitere Prinzip-Symbole", true, "alles ohne eigene Gruppe"),
];

/// Discipline group by key.
pub fn by_key(key: &str) -> Option<&'static Fach> {
    FACH.iter().find(|f| f.key == key.trim())
}

/// Text for comparing: lower case, umlauts written out (`Schütz` → `schuetz`), so «schuetz» and «Schütz» are equal.
pub fn norm(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for c in s.trim().chars().flat_map(char::to_lowercase) {
        match c {
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'ß' => out.push_str("ss"),
            'é' | 'è' | 'ê' => out.push('e'),
            'à' | 'â' => out.push('a'),
            _ => out.push(c),
        }
    }
    out
}

/// Words of a normalised text (split at everything that is no letter, no digit and no `~`).
pub fn words(normed: &str) -> impl Iterator<Item = &str> {
    normed.split(|c: char| !(c.is_alphanumeric() || c == '~')).filter(|w| !w.is_empty())
}

/// Principle symbol (HVAC, without electrical pins) or electrical symbol, recognised by the group name (libraries
/// without a chosen discipline, see [`principle_in`]).
pub fn is_principle(s: &SymInfo) -> bool {
    s.group.to_lowercase().contains("hlk") && s.pins.is_empty()
}

/// Discipline of a library (Einstellungen › Bibliotheken): whether its symbols belong in the electrical or the principle
/// diagram. `Auto` recognises it by the group name ([`is_principle`]), as before.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Field {
    #[default]
    Auto,
    Elektro,
    Prinzip,
}

impl Field {
    pub fn is_auto(&self) -> bool {
        *self == Field::Auto
    }
}

/// Principle symbol in a library with this discipline. Even in a principle library a symbol with
/// electrical pins (sensor with terminals) belongs in the electrical diagram.
pub fn principle_in(s: &SymInfo, field: Field) -> bool {
    match field {
        Field::Auto => is_principle(s),
        Field::Elektro => false,
        Field::Prinzip => s.pins.is_empty(),
    }
}

/// First position of one of the keywords in the normalised text. Short keywords (under 3 characters) only as a whole word.
fn first_at(text: &str, keys: &[&str]) -> Option<usize> {
    keys.iter().filter_map(|k| if k.len() < 3 { words(text).find(|w| w == k).map(|w| w.as_ptr() as usize - text.as_ptr() as usize) } else { text.find(k) }).min()
}

/// Discipline group by keywords: the keyword that comes first in the text wins («Speicherheizgerät mit Lüfter» is
/// a heater, «Heizungen, Lüfter, Klimageräte» too); at the same position the earlier row of the table.
fn by_words(table: &[(&'static str, &[&str])], text: &str) -> Option<&'static str> {
    let mut best: Option<(usize, &'static str)> = None;
    for (f, keys) in table {
        if let Some(at) = first_at(text, keys) {
            if best.is_none_or(|(b, _)| at < b) {
                best = Some((at, f));
            }
        }
    }
    best.map(|(_, f)| f)
}

/// Keywords per discipline group for electrical symbols. At the same position the earlier row counts: protection before motor
/// («Motorschutzschalter»).
const ELEKTRO_WORDS: &[(&str, &[&str])] = &[
    ("bus", &["sps", "knx", "e/a", "i/o"]),
    (
        "schutz",
        &[
            "motorschutz",
            "leitungsschutz",
            "sicherung",
            "fehlerstrom",
            "ueberspannung",
            "ableiter",
            "thermorelais",
            "ueberstrom",
            "schutzschalter",
            "schutzeinrichtung",
            "schutzgeraet",
            "ls",
            "fi",
            "rcd",
        ],
    ),
    ("einspeisung", &["netzgeraet", "netzteil", "trafo", "transformator", "stromversorgung", "einspeisung", "batterie", "akku", "usv", "generator", "gleichrichter", "umformer"]),
    ("antriebe", &["motor", "pumpe", "ventilator", "luefter", "antrieb", "umrichter", "sanftanl"]),
    ("feld", &["fuehler", "sensor", "waechter", "thermostat", "hygrostat", "messumformer", "pt100", "pt1000", "ni1000", "ntc", "nicht elektr"]),
    ("melder", &["melder", "meldeleuchte", "meldeeinrichtung", "signal", "hupe", "summer", "sirene", "anzeige", "zaehler", "messgeraet", "voltmeter", "amperemeter"]),
    ("schalten", &["schuetz", "relais", "taster", "schalter", "schaltgeraet", "waehler", "not-aus", "notaus", "nothalt"]),
    ("kontakte", &["kontakt", "schliesser", "oeffner", "umschalter"]),
    ("verbraucher", &["heiz", "erhitzer"]),
    ("verbindung", &["klemme", "kabel", "leiter", "ader", "leitung", "verweis", "stecker", "abgang", "abgaenge", "abbruch", "buchse", "bruecke"]),
    ("verbraucher", &["leuchte", "lampe", "steckdose", "beleuchtung", "ventil", "verbraucher", "haushalt", "klima", "betaetigte"]),
    ("rahmen", &["rahmen", "gehaeuse", "pfeil", "beschriftung", "schild", "schaltkasten"]),
];

/// Keywords per discipline group for principle symbols (at the same position the earlier row counts).
const PRINZIP_WORDS: &[(&str, &[&str])] = &[
    ("p.messen", &["fuehler", "sensor", "waechter", "thermostat", "zaehler", "mess", "regler", "sollwert", "schaltuhr", "co2"]),
    ("p.armaturen", &["ventil", "armatur", "hahn", "schieber", "rueckschlag", "regulier"]),
    ("p.lueftung", &["ventilator", "luefter", "klappe", "filter", "erhitzer", "kuehler", "befeuchter", "waermerueckgewinnung", "wrg", "schalldaempfer", "luft", "register", "kompressor"]),
    ("p.waerme", &["pumpe", "kessel", "brenner", "speicher", "waermetauscher", "waermepumpe", "kaelte", "gefaess", "verteiler", "boiler", "motor"]),
];

/// Discipline group from the code letter of the kind (IEC 81346-2, as EWF needs it).
fn by_letter(letter: char) -> Option<&'static str> {
    Some(match letter {
        'F' => "schutz",
        'Q' | 'K' | 'S' => "schalten",
        'M' | 'U' => "antriebe",
        'T' | 'G' => "einspeisung",
        'E' | 'Y' => "verbraucher",
        'B' => "feld",
        'H' | 'P' => "melder",
        'X' | 'W' => "verbindung",
        'A' => "bus",
        _ => return None,
    })
}

/// Fachgruppe eines Symbols ohne Begleitdatei (siehe Modulkopf).
pub fn classify(s: &SymInfo) -> &'static str {
    classify_as(s, is_principle(s))
}

/// Discipline group of a symbol without sidecar file, when it is already known whether it is a principle symbol ([`principle_in`]).
pub fn classify_as(s: &SymInfo, principle: bool) -> &'static str {
    let (name, group) = (norm(&s.name), norm(&s.group));
    if principle {
        return by_words(PRINZIP_WORDS, &name).or_else(|| by_words(PRINZIP_WORDS, &group)).unwrap_or("p.weitere");
    }
    // Fachgebiete der Grundsymbole, die nicht in den Schaltplan der Gebäudeautomation gehören
    if group.starts_with("schaltschrank") {
        return "schrank";
    }
    if ["hydraulik", "verfahrenstechnik", "sicherheitstechnik"].iter().any(|g| group.starts_with(g)) {
        return "weitere";
    }
    if group.contains("knx") || group.contains("sps") {
        return "bus";
    }
    // die Art sagt es eindeutig: Kontakte (Nebenelemente), Klemmen, Kabel, Verweise, Module, Gehäuse
    let kind = s.kind.trim();
    match kind.get(1..4) {
        Some("Kon") if !kind.starts_with('M') => return "kontakte",
        Some("Kle" | "Kab" | "Abb") => return "verbindung",
        Some("Mod") => return "bus",
        Some("Com") => return "rahmen",
        _ => {}
    }
    if let Some(f) = by_words(ELEKTRO_WORDS, &name).or_else(|| by_words(ELEKTRO_WORDS, &group)) {
        return f;
    }
    let letter = kind.split_once('_').map(|(_, t)| t).filter(|t| t.len() == 1).and_then(|t| t.chars().next()).filter(|c| c.is_ascii_uppercase());
    if let Some(f) = letter.and_then(by_letter) {
        return f;
    }
    if kind.is_empty() && !s.device {
        return "rahmen";
    }
    "weitere"
}

/// Classification of a symbol in the sidecar file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    /// discipline group (`antriebe`); empty: from the symbol
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fach: String,
    /// own search words («Pumpe», «Ventilator»)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub woerter: Vec<String>,
    /// family (`symfamily`): empty from the name, `-` none, otherwise its name (all symbols of the library with the same
    /// name are variants of one family)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub familie: String,
    /// name of the variant in the family («-11», «Y∆»); empty: from the name
    #[serde(skip_serializing_if = "String::is_empty")]
    pub variante: String,
}

/// Sidecar file `Symbole/einordnung.json`: discipline group and search words per symbol id.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Einordnung {
    pub symbole: BTreeMap<String, Entry>,
}

impl Einordnung {
    pub fn path(symbols_dir: &Path) -> PathBuf {
        symbols_dir.join(FILE)
    }

    /// Reads; if the file is missing or broken, an empty one counts (everything from the symbol).
    pub fn load(symbols_dir: &Path) -> Einordnung {
        std::fs::read_to_string(Self::path(symbols_dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    /// Writes (through a temporary file, so an abort destroys nothing).
    pub fn save(&self, symbols_dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(symbols_dir).map_err(|e| e.to_string())?;
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = symbols_dir.join(format!("{FILE}.tmp"));
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, Self::path(symbols_dir)).map_err(|e| e.to_string())
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.symbole.get(&id.trim().to_uppercase())
    }

    /// Sets the classification of a symbol (discipline group, search words, family, variant). Unknown discipline group: error;
    /// search words separated by commas, duplicates dropped; all empty removes the entry.
    pub fn set(&mut self, id: &str, e: &Entry) -> Result<(), String> {
        let fach = e.fach.trim();
        if !fach.is_empty() && by_key(fach).is_none() {
            return Err(format!("Fachgruppe «{fach}» gibt es nicht ({}).", FACH.iter().map(|f| f.key).collect::<Vec<_>>().join(", ")));
        }
        let mut seen: Vec<String> = Vec::new();
        for w in e.woerter.iter().flat_map(|w| w.split([',', ';'])).map(str::trim).filter(|w| !w.is_empty()) {
            if !seen.iter().any(|s| norm(s) == norm(w)) {
                seen.push(w.to_string());
            }
        }
        let clean = Entry { fach: fach.to_string(), woerter: seen, familie: e.familie.trim().to_string(), variante: e.variante.trim().to_string() };
        let key = id.trim().to_uppercase();
        if clean == Entry::default() {
            self.symbole.remove(&key);
        } else {
            self.symbole.insert(key, clean);
        }
        Ok(())
    }

    /// Discipline group of a symbol: entry of the sidecar file, otherwise from the symbol.
    pub fn fach_of(&self, s: &SymInfo) -> &'static str {
        self.fach_as(s, is_principle(s))
    }

    /// Discipline group of a symbol, when it is already known whether it is a principle symbol ([`principle_in`]).
    pub fn fach_as(&self, s: &SymInfo, principle: bool) -> &'static str {
        self.get(&s.id).and_then(|e| by_key(&e.fach)).map(|f| f.key).unwrap_or_else(|| classify_as(s, principle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sym(name: &str, kind: &str, group: &str, pins: usize) -> SymInfo {
        SymInfo {
            id: "X1".into(),
            name: name.into(),
            kind: kind.into(),
            device: pins > 0,
            frame: [0.0; 4],
            pins: (0..pins).map(|k| (k.to_string(), [20.0 * k as f64, 0.0])).collect(),
            path: PathBuf::new(),
            group: group.into(),
        }
    }

    #[test]
    fn symbols_land_in_the_group_one_searches_them_in() {
        let c = |name: &str, kind: &str, group: &str| classify(&sym(name, kind, group, 2));
        // Motor und Motorschutz: der Schutz gewinnt
        assert_eq!(c("Drehstrommotor", "MGer_M", "Firma Elektro Motoren"), "antriebe");
        assert_eq!(c("Motorschutzschalter", "MKon_Q", "Firma Elektro Schaltgeräte"), "schutz");
        assert_eq!(c("LS 3L", "MKon_F", "Firma Elektro Leitungsschutz"), "schutz");
        assert_eq!(c("Stellantrieb 3-Punkt (1, 2, 3)", "MGer_M", "Firma HLK Antriebe"), "antriebe");
        // die Art entscheidet vor dem Namen
        assert_eq!(c("Überstrom Schliesser", "LKon_SC", "Firma Elektro Kontakte"), "kontakte");
        assert_eq!(c("Sicherungsklemme", "mKle_X", "Firma Elektro Klemmen"), "verbindung");
        assert_eq!(c("Schütz -10", "MKon_K", "Firma Elektro Schütze und Relais"), "schalten");
        assert_eq!(c("Taster Schliesser", "MKon_S", "Firma Elektro Taster und Schalter"), "schalten");
        assert_eq!(c("Netzgerät 24 V DC", "MGer_T", "Firma Elektro Netzgeräte"), "einspeisung");
        assert_eq!(c("Leuchtmelder", "MGer_H", "Firma Elektro Melder"), "melder");
        assert_eq!(c("Fühler passiv 2-Leiter (Pt1000, Ni1000, NTC)", "MGer_B", "Firma HLK Fühler und Wächter"), "feld");
        assert_eq!(c("Wächter, Öffner (Druck, Frost, Strömung)", "MKon_B", "Firma HLK Fühler und Wächter"), "feld");
        assert_eq!(c("Heizung 3-phasig", "MGer_E", "Firma Elektro Heizungen"), "verbraucher");
        assert_eq!(c("Verweis >", "lAbb_nxt", "Firma Elektro Verweise"), "verbindung");
        assert_eq!(c("Box", "LAbb_D", "SPS SPS-Boxen"), "bus");
        // Grundsymbole: Gruppe der Bibliothek, dann Kennbuchstabe
        assert_eq!(c("Spule", "MKon_K", "Elektrotechnik Relais, Schütze"), "schalten");
        assert_eq!(c("XYZ", "MGer_Q", "Elektrotechnik Starkstrom-Schaltgeräte"), "schalten");
        assert_eq!(c("XYZ", "MGer_R", "Elektrotechnik Widerstände"), "weitere");
        assert_eq!(c("XYZ", "MGer_B", "Elektrotechnik Verschiedenes"), "feld");
        assert_eq!(c("Steckdose", "MGer_X", "Hausinstallation Stecker, Steckdosen"), "verbraucher");
        assert_eq!(c("XYZ", "MGer_X", "Elektrotechnik Klemmen, Stecker, Steckdosen"), "verbindung");
        assert_eq!(c("Heizkabel", "MGer_E", "Hausinstallation Heizungen, Lüfter, Klimageräte"), "verbraucher");
        assert_eq!(c("Speicherheizgerät m. Lüfter", "mGer_A", "Hausinstallation Heizungen, Lüfter, Klimageräte"), "verbraucher");
        assert_eq!(c("Kühlgerät", "mGer_A", "Hausinstallation Heizungen, Lüfter, Klimageräte"), "verbraucher");
        assert_eq!(c("Lüfter", "mGer_M", "Hausinstallation Heizungen, Lüfter, Klimageräte"), "antriebe");
        assert_eq!(c("Sicherungstrennschalter", "MGer_Q", "Elektrotechnik Starkstrom-Schaltgeräte"), "schutz");
        assert_eq!(c("Schrank", "MCom_A", "Schaltschrank Schaltkasten"), "schrank");
        assert_eq!(c("Rauchmelder", "MGer_B", "Sicherheitstechnik Brandmeldeanlagen"), "weitere");
        assert_eq!(classify(&sym("Pfeil", "", "Elektrotechnik Pfeile", 0)), "rahmen");
        // Prinzip
        let p = |name: &str| classify(&sym(name, "", "Firma HLK Prinzip HLK", 0));
        assert_eq!(p("Pumpe"), "p.waerme");
        assert_eq!(p("Rückschlagklappe"), "p.armaturen");
        assert_eq!(p("Luftklappe mit Antrieb"), "p.lueftung");
        assert_eq!(p("Regelventil 2-Weg mit Stellantrieb"), "p.armaturen");
        assert_eq!(p("Wärmerückgewinnung Plattentauscher"), "p.lueftung");
        assert_eq!(p("CO2-Fühler"), "p.messen");
        assert_eq!(p("Ausdehnungsgefäss"), "p.waerme");
        assert_eq!(p("Irgendwas"), "p.weitere");
        // jede Fachgruppe, die herauskommen kann, steht in der Tabelle
        for (f, _) in ELEKTRO_WORDS.iter().chain(PRINZIP_WORDS) {
            assert!(by_key(f).is_some(), "{f}");
        }
        for l in 'A'..='Z' {
            assert!(by_letter(l).is_none_or(|f| by_key(f).is_some()), "{l}");
        }
    }

    #[test]
    fn the_sidecar_overrides_the_group_and_keeps_words() {
        let dir = std::env::temp_dir().join(format!("kxsdk-einordnung-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut e = Einordnung::load(&dir);
        assert!(e.symbole.is_empty(), "ohne Datei leer");
        let mut s = sym("Spezialgerät", "MGer_Z", "Firma Elektro Eigene", 2);
        s.id = "FEZ001".into();
        assert_eq!(e.fach_of(&s), "weitere");
        let words = vec!["Pumpe, Ventilator".into(), "pumpe".into(), " ".into()];
        e.set("fez001", &Entry { fach: "antriebe".into(), woerter: words, ..Default::default() }).unwrap();
        assert!(e.set("FEZ001", &Entry { fach: "gibtsnicht".into(), ..Default::default() }).unwrap_err().contains("antriebe"));
        e.save(&dir).unwrap();
        let back = Einordnung::load(&dir);
        assert_eq!(back.fach_of(&s), "antriebe");
        assert_eq!(back.get("FEZ001").unwrap().woerter, ["Pumpe", "Ventilator"]);
        // leer setzen entfernt den Eintrag
        let mut back = back;
        back.set("FEZ001", &Entry { familie: " ".into(), ..Default::default() }).unwrap();
        assert!(back.symbole.is_empty());
        assert_eq!(norm(" Schütz ÖFFNER Straße "), "schuetz oeffner strasse");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod shipped {
    use super::*;

    /// The base symbols of EWF almost all land in a discipline group; «Weitere» stays small (skipped without `vendor/`).
    #[test]
    fn the_shipped_symbols_mostly_find_a_group() {
        let lib = crate::testutil::library();
        let idx = crate::tools::build_sym_index(&[lib], crate::testutil::read_symbol);
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for s in &idx {
            *count.entry(classify(s)).or_default() += 1;
        }
        let elektro: Vec<&SymInfo> = idx.iter().filter(|s| s.group.starts_with("Elektrotechnik")).collect();
        let rest = elektro.iter().filter(|s| classify(s) == "weitere").count();
        if std::env::var_os("KLOXY_SHOW").is_some() {
            println!("{count:#?}");
            for s in elektro.iter().filter(|s| classify(s) == "weitere").take(80) {
                println!("weitere: {} | {} | {} | {}", s.id, s.name, s.kind, s.group);
            }
            for f in ["antriebe", "schutz", "feld", "melder", "einspeisung", "verbraucher"] {
                for s in idx.iter().filter(|s| classify(s) == f).take(25) {
                    println!("{f}: {} | {} | {} | {}", s.id, s.name, s.kind, s.group);
                }
            }
        }
        assert!(rest * 4 < elektro.len(), "{rest} von {} Elektro-Symbolen ohne Fachgruppe", elektro.len());
        let motors = idx.iter().filter(|s| s.group == "Elektrotechnik Motoren").collect::<Vec<_>>();
        assert!(!motors.is_empty() && motors.iter().all(|s| classify(s) == "antriebe"), "Motoren");
    }
}
