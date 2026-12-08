//! Argumente der Werkzeuge auf dem Schema (Etappe E3.1): je Werkzeug ein Typ. Die Kommentare der Felder sind die
//! Beschreibung, die das Modell sieht (`crate::sdk::schema_of`); Felder mit `#[schemars(skip)]` setzen nur Abläufe im
//! Programm (Typicals), das Modell sieht sie nicht.

use schemars::JsonSchema;
use serde::Deserialize;

/// Handles aus `get_page` (Gerät, Leitung, Text, Verbindungspunkt).
pub type Handles = Vec<u64>;

#[derive(Deserialize, JsonSchema)]
pub struct GetPage {
    /// Blattnummer
    #[serde(default)]
    pub page: Option<i64>,
    /// Nur dieser Bereich [x0, y0, x1, y1]: Geräte, Leitungen, Punkte und Texte, die ihn berühren
    #[serde(default)]
    pub area: Option<[f64; 4]>,
    /// Übersicht: Geräte mit Kennzeichen und Rahmen, ohne Einzelheiten
    #[serde(default)]
    pub overview: bool,
}

#[derive(Deserialize, JsonSchema)]
pub struct SearchSymbols {
    /// ein Suchbegriff
    #[serde(default)]
    pub query: String,
    /// mehrere Suchbegriffe in einem Aufruf (statt 'query'), z. B. ['not-halt', 'thermostat', 'relais']
    #[serde(default)]
    #[schemars(length(max = 10))]
    pub queries: Vec<String>,
}

impl SearchSymbols {
    /// Die Begriffe, klein, ohne leere und doppelte; keiner: Fehler.
    pub fn terms(&self) -> Result<Vec<String>, String> {
        let mut v: Vec<String> = Vec::new();
        for q in std::iter::once(&self.query).chain(&self.queries) {
            let q = q.trim().to_lowercase();
            if !q.is_empty() && !v.contains(&q) {
                v.push(q);
            }
        }
        if v.is_empty() {
            return Err("Parameter 'query' fehlt oder ist leer".into());
        }
        Ok(v)
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct GetSymbol {
    pub symbol_id: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct OnPage {
    /// Blattnummer; ohne Angabe das Blatt des Auftrags
    #[serde(default)]
    pub page: Option<i64>,
}

#[derive(Deserialize, JsonSchema)]
pub struct PlaceSymbol {
    pub symbol_id: String,
    /// Pfad des Stromkreises (Nummer wie im Blattrand); das Symbol kommt in seine Mitte. Statt 'x'.
    #[serde(default)]
    pub path: Option<i64>,
    /// x im Pfad des Stromkreises, wenn nicht die Mitte des Pfads
    #[serde(default)]
    pub x: Option<f64>,
    /// Höhe; weglassen für Arten mit fester Höhe nach dem Blattaufbau (Klemmen, Kabel, Feldgeräte, Schutz, Schütze,
    /// SPS-Kanäle). Nötig für Arten ohne feste Höhe (Kontakte, Kästen).
    #[serde(default)]
    pub y: Option<f64>,
    /// Kennzeichen, z. B. K2. Weglassen für automatische Vergabe.
    #[serde(default)]
    pub tag: Option<String>,
    /// true = genau auf y setzen, neben dem Blattaufbau. Nur wenn der Auftrag diese Lage ausdrücklich verlangt.
    #[serde(default)]
    pub free: bool,
}

#[derive(Deserialize, JsonSchema)]
pub struct DrawWire {
    /// Punkte [x, y] des Linienzugs, das erste und das letzte auf Anschlusspunkten
    #[schemars(length(min = 2))]
    pub points: Vec<[f64; 2]>,
}

#[derive(Deserialize, JsonSchema)]
pub struct Link {
    /// ein Ende: Kennzeichen:Anschluss wie in get_page, z. B. '-K1:13'
    pub from: String,
    /// das andere Ende, z. B. '-X1:5', oder eine Schiene des Blatts, z. B. 'L+'
    pub to: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct Connect {
    /// Verbindungen auf dem Blatt des Auftrags, je von Anschluss zu Anschluss
    #[schemars(length(min = 1, max = 40))]
    pub links: Vec<Link>,
}

#[derive(Deserialize, JsonSchema)]
pub struct At {
    pub x: f64,
    pub y: f64,
}

#[derive(Deserialize, JsonSchema)]
pub struct AddText {
    pub x: f64,
    pub y: f64,
    pub text: String,
    /// Schriftgrösse, Standard 10
    #[serde(default)]
    pub size: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
pub struct PlaceFieldFeeder {
    /// Name eines Feldgeräts, z. B. 'Fühler PT100', oder seine Rolle ('Stellventil', 'Umwälzpumpe')
    pub device: String,
    /// x-Lage der linken Ader im Pfad (Raster 10 vom Blattnullpunkt)
    pub x: f64,
    /// Weglassen: die Klemmenlinie des Blattaufbaus. Eine andere Höhe gilt nur mit free=true.
    #[serde(default)]
    pub y: Option<f64>,
    /// true = eigene Klemmenreihe auf y, wenn der Auftrag das ausdrücklich verlangt
    #[serde(default)]
    pub free: bool,
    /// Leitungen enden 20 pt über den Klemmen (Stummel); ohne (Typicals) beginnen sie an den Klemmen
    #[serde(default = "yes")]
    #[schemars(skip)]
    pub stub: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, JsonSchema)]
pub struct FixStandard {
    /// Texte, Leitungen, Raster, Klemmen, Feldabgänge oder Symbolstil; ohne Angabe alle
    #[serde(default)]
    pub rule: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct SetDeviceTag {
    pub handle: u64,
    pub tag: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct Objects {
    /// Handles aus get_page (Gerät, Leitung, Text, Verbindungspunkt)
    #[schemars(length(min = 1))]
    pub handles: Handles,
}

#[derive(Deserialize, JsonSchema)]
pub struct MoveObjects {
    /// Handles aus get_page (Gerät, Leitung, Text, Verbindungspunkt)
    #[schemars(length(min = 1))]
    pub handles: Handles,
    pub dx: f64,
    pub dy: f64,
}

#[derive(Deserialize, JsonSchema)]
pub struct SetText {
    pub handle: u64,
    pub text: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct AddPage {
    /// Blatttitel, z. B. 'Klappenantriebe'
    pub title: String,
    /// Blattnummer; weglassen = nächste freie nach like_page
    #[serde(default)]
    pub number: Option<i64>,
    /// Formular von diesem Blatt; Standard: Blatt des Nutzers
    #[serde(default)]
    pub like_page: Option<i64>,
}

#[derive(Deserialize, JsonSchema)]
pub struct Replace {
    pub from: String,
    pub to: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct CopyPages {
    /// Kürzel der Anlage, deren Blätter kopiert werden, z. B. 'H12'
    #[serde(default)]
    pub plant: Option<String>,
    /// neues Kürzel, z. B. 'H13'
    #[serde(default)]
    pub new_plant: Option<String>,
    /// einzelne Blätter (statt oder zusätzlich zu 'plant')
    #[serde(default)]
    pub pages: Vec<i64>,
    /// Nummer des ersten neuen Blatts; ohne Angabe der nächste freie Zehnerblock
    #[serde(default)]
    pub start: Option<i64>,
    /// weitere Wörter ersetzen, z. B. Gruppe FBH → Gruppe Halle
    #[serde(default)]
    pub replace: Vec<Replace>,
}

#[derive(Deserialize, JsonSchema)]
pub struct DeletePages {
    pub pages: Vec<i64>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OpenPage {
    /// Nummer eines bestehenden Blatts (wie in list_pages)
    pub page: i64,
}

#[derive(Deserialize, JsonSchema)]
pub struct AddLink {
    pub x: f64,
    pub y: f64,
    /// vollständige Adresse mit https://
    pub url: String,
    /// Zeile über der Adresse, z. B. 'Datenblatt NV24A-MP-TPC'
    #[serde(default)]
    pub label: Option<String>,
    /// Schriftgrösse, Standard 8
    #[serde(default)]
    pub size: Option<f64>,
}

// Was `match_style` angleicht (Kommentar, nicht Beschreibung: das Feld `what` beschreibt es)
#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StylePart {
    Texte,
    Leitungen,
}

#[derive(Deserialize, JsonSchema)]
pub struct MatchStyle {
    /// das Vorbild, z. B. 130
    #[serde(default)]
    pub like_page: Option<i64>,
    /// mehrere Vorbilder: je Textart gilt der häufigste Stil über alle
    #[serde(default)]
    #[schemars(skip)]
    pub like_pages: Vec<i64>,
    /// Blätter, die angeglichen werden; ohne Angabe das Blatt des Auftrags
    #[serde(default)]
    pub pages: Vec<i64>,
    /// ohne Angabe beides
    #[serde(default)]
    pub what: Vec<StylePart>,
    /// nur was der Vorschlag auf seinem Blatt neu gezeichnet hat
    #[serde(default)]
    #[schemars(skip)]
    pub only_new: bool,
}

// Textart eines Geräts (beschrieben am Feld `kind`)
#[derive(Deserialize, JsonSchema, Clone, Copy)]
pub enum TextKind {
    #[serde(rename = "sKen")]
    Ken,
    #[serde(rename = "sTyp")]
    Typ,
    #[serde(rename = "sBez")]
    Bez,
    #[serde(rename = "sTx1")]
    Tx1,
    #[serde(rename = "sOrt")]
    Ort,
    #[serde(rename = "sLge")]
    Lge,
    #[serde(rename = "sAns")]
    Ans,
}

impl TextKind {
    pub fn code(self) -> &'static str {
        match self {
            TextKind::Ken => "sKen",
            TextKind::Typ => "sTyp",
            TextKind::Bez => "sBez",
            TextKind::Tx1 => "sTx1",
            TextKind::Ort => "sOrt",
            TextKind::Lge => "sLge",
            TextKind::Ans => "sAns",
        }
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct SetStyle {
    /// Handles aus get_page (Gerät, Leitung, Text, Verbindungspunkt)
    #[schemars(length(min = 1))]
    pub handles: Handles,
    /// Schriftgrösse in pt
    #[serde(default)]
    pub size: Option<f64>,
    #[serde(default)]
    pub bold: Option<bool>,
    /// Schriftart, z. B. Helvetica
    #[serde(default)]
    pub font: Option<String>,
    /// nur diese Textart eines Geräts: sKen Kennzeichen, sTyp Typ, sBez Bezeichnung, sTx1 Text 1/AKS, sOrt Ort, sLge Lage/Verweis, sAns Anschlüsse
    #[serde(default)]
    pub kind: Option<TextKind>,
}
