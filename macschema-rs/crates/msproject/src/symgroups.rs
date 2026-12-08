//! Fachgruppen der Symbole (Plan `docs/symbolbibliothek-plan.md` 3.4, S8.1): wer zeichnet, sucht einen Motor unter
//! «Motoren und Antriebe», nicht in einer Bibliothek. Die Bibliotheken bleiben die Ablage (EWF-Format, Ordner im
//! Firmenordner), die Fachgruppe ist die Sicht beim Zeichnen.
//!
//! Die Fachgruppe folgt meist von selbst aus dem Symbol ([`classify`]): zuerst die Art (Kontakt, Klemme, Kabel,
//! Verweis, Gehäuse), dann Wörter im Namen, dann die Gruppe der Bibliothek («Relais, Schütze»), dann der Kennbuchstabe
//! (`MGer_M` → Motoren). So landen auch eingelesene fremde Bibliotheken ohne Pflege an der richtigen Stelle. Ausnahmen
//! und eigene Suchwörter stehen in der Begleitdatei `<Firmenordner>/Symbole/einordnung.json` ([`Einordnung`]), nach
//! Symbol-Kennung wie `ports.json`; das Format der Bibliotheken bleibt unberührt.

use crate::agent_tools::SymInfo;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Name der Begleitdatei im Ordner `Symbole/` des Firmenordners.
pub const FILE: &str = "einordnung.json";

/// Eine Fachgruppe.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Fach {
    pub key: &'static str,
    pub title: &'static str,
    /// Gruppe des Prinzipschemas (sonst Elektro)
    pub principle: bool,
    /// was darin liegt (Tooltip)
    pub hint: &'static str,
    /// nur finden, wenn man danach fragt (Schrankansichten sind keine Schaltplan-Symbole)
    pub aside: bool,
}

const fn fach(key: &'static str, title: &'static str, principle: bool, hint: &'static str) -> Fach {
    Fach { key, title, principle, hint, aside: false }
}

/// Die Fachgruppen in der Reihenfolge des Explorers: Elektro vom Netz zum Feld, dann Prinzip.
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

/// Fachgruppe nach Schlüssel.
pub fn by_key(key: &str) -> Option<&'static Fach> {
    FACH.iter().find(|f| f.key == key.trim())
}

/// Text für Vergleiche: klein, Umlaute ausgeschrieben (`Schütz` → `schuetz`), damit «schuetz» und «Schütz» gleich sind.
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

/// Wörter eines normierten Texts (getrennt an allem, was kein Buchstabe, keine Ziffer und kein `~` ist).
pub fn words(normed: &str) -> impl Iterator<Item = &str> {
    normed.split(|c: char| !(c.is_alphanumeric() || c == '~')).filter(|w| !w.is_empty())
}

/// Prinzip-Symbol (HLK, ohne elektrische Anschlüsse) oder Elektro-Symbol, erkannt am Namen der Gruppe (Bibliotheken
/// ohne gewähltes Fachgebiet, siehe [`principle_in`]).
pub fn is_principle(s: &SymInfo) -> bool {
    s.group.to_lowercase().contains("hlk") && s.pins.is_empty()
}

/// Fachgebiet einer Bibliothek (Einstellungen › Bibliotheken): ob ihre Symbole ins Elektro- oder ins Prinzipschema
/// gehören. `Auto` erkennt es am Namen der Gruppe ([`is_principle`]), so wie bisher.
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

/// Prinzip-Symbol in einer Bibliothek mit diesem Fachgebiet. Auch in einer Prinzip-Bibliothek gehört ein Symbol mit
/// elektrischen Anschlüssen (Fühler mit Klemmen) ins Elektroschema.
pub fn principle_in(s: &SymInfo, field: Field) -> bool {
    match field {
        Field::Auto => is_principle(s),
        Field::Elektro => false,
        Field::Prinzip => s.pins.is_empty(),
    }
}

/// Erste Stelle eines der Stichwörter im normierten Text. Kurze Stichwörter (unter 3 Zeichen) nur als ganzes Wort.
fn first_at(text: &str, keys: &[&str]) -> Option<usize> {
    keys.iter().filter_map(|k| if k.len() < 3 { words(text).find(|w| w == k).map(|w| w.as_ptr() as usize - text.as_ptr() as usize) } else { text.find(k) }).min()
}

/// Fachgruppe nach Stichwörtern: das Stichwort, das im Text zuerst steht, gewinnt («Speicherheizgerät mit Lüfter» ist
/// eine Heizung, «Heizungen, Lüfter, Klimageräte» auch); bei gleicher Stelle die frühere Zeile der Tabelle.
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

/// Stichwörter je Fachgruppe für Elektro-Symbole. An gleicher Stelle gilt die frühere Zeile: Schutz vor Motor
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

/// Stichwörter je Fachgruppe für Prinzip-Symbole (an gleicher Stelle gilt die frühere Zeile).
const PRINZIP_WORDS: &[(&str, &[&str])] = &[
    ("p.messen", &["fuehler", "sensor", "waechter", "thermostat", "zaehler", "mess", "regler", "sollwert", "schaltuhr", "co2"]),
    ("p.armaturen", &["ventil", "armatur", "hahn", "schieber", "rueckschlag", "regulier"]),
    ("p.lueftung", &["ventilator", "luefter", "klappe", "filter", "erhitzer", "kuehler", "befeuchter", "waermerueckgewinnung", "wrg", "schalldaempfer", "luft", "register", "kompressor"]),
    ("p.waerme", &["pumpe", "kessel", "brenner", "speicher", "waermetauscher", "waermepumpe", "kaelte", "gefaess", "verteiler", "boiler", "motor"]),
];

/// Fachgruppe aus dem Kennbuchstaben der Art (IEC 81346-2, wie EWF ihn braucht).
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

/// Fachgruppe eines Symbols ohne Begleitdatei, wenn schon feststeht, ob es ein Prinzip-Symbol ist ([`principle_in`]).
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

/// Einordnung eines Symbols in der Begleitdatei.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    /// Fachgruppe (`antriebe`); leer: aus dem Symbol
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fach: String,
    /// eigene Suchwörter («Pumpe», «Ventilator»)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub woerter: Vec<String>,
    /// Familie (`symfamily`): leer aus dem Namen, `-` keine, sonst ihr Name (alle Symbole der Bibliothek mit demselben
    /// Namen sind Varianten einer Familie)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub familie: String,
    /// Name der Variante in der Familie («-11», «Y∆»); leer: aus dem Namen
    #[serde(skip_serializing_if = "String::is_empty")]
    pub variante: String,
}

/// Begleitdatei `Symbole/einordnung.json`: Fachgruppe und Suchwörter je Symbol-Kennung.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Einordnung {
    pub symbole: BTreeMap<String, Entry>,
}

impl Einordnung {
    pub fn path(symbols_dir: &Path) -> PathBuf {
        symbols_dir.join(FILE)
    }

    /// Lesen; fehlt die Datei oder ist sie kaputt, gilt eine leere (alles aus dem Symbol).
    pub fn load(symbols_dir: &Path) -> Einordnung {
        std::fs::read_to_string(Self::path(symbols_dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    /// Schreiben (über eine Zwischendatei, damit ein Abbruch nichts zerstört).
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

    /// Einordnung eines Symbols setzen (Fachgruppe, Suchwörter, Familie, Variante). Unbekannte Fachgruppe: Fehler;
    /// Suchwörter mit Komma getrennt, doppelte fallen weg; ganz leer entfernt den Eintrag.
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

    /// Fachgruppe eines Symbols: Eintrag der Begleitdatei, sonst aus dem Symbol.
    pub fn fach_of(&self, s: &SymInfo) -> &'static str {
        self.fach_as(s, is_principle(s))
    }

    /// Fachgruppe eines Symbols, wenn schon feststeht, ob es ein Prinzip-Symbol ist ([`principle_in`]).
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
        let dir = std::env::temp_dir().join(format!("msproject-einordnung-{}", std::process::id()));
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

    /// Die Grundsymbole von EWF landen fast alle in einer Fachgruppe; «Weitere» bleibt klein (ohne `vendor/` übersprungen).
    #[test]
    fn the_shipped_symbols_mostly_find_a_group() {
        let Some(lib) = crate::testutil::library() else { return };
        let idx = crate::agent_tools::build_sym_index(&[lib]);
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
