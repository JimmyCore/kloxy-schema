//! Arguments of the schematic tools: one type per tool. `#[schemars(description)]` is the text the model reads
//! (`crate::tools::registry::schema_of`); fields with `#[schemars(skip)]` are set only by flows in the program
//! (typicals), the model does not see them.

use schemars::JsonSchema;
use serde::Deserialize;

/// Handles from `get_page` (device, wire, text, junction).
pub type Handles = Vec<u64>;

#[derive(Deserialize, JsonSchema)]
pub struct GetPage {
    #[serde(default)]
    #[schemars(description = "Blattnummer")]
    pub page: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Nur dieser Bereich [x0, y0, x1, y1]: Geräte, Leitungen, Punkte und Texte, die ihn berühren")]
    pub area: Option<[f64; 4]>,
    #[serde(default)]
    #[schemars(description = "Übersicht: Geräte mit Kennzeichen und Rahmen, ohne Einzelheiten")]
    pub overview: bool,
}

#[derive(Deserialize, JsonSchema)]
pub struct SearchSymbols {
    #[serde(default)]
    #[schemars(description = "ein Suchbegriff")]
    pub query: String,
    #[serde(default)]
    #[schemars(description = "mehrere Suchbegriffe in einem Aufruf (statt 'query'), z. B. ['not-halt', 'thermostat', 'relais']")]
    #[schemars(length(max = 10))]
    pub queries: Vec<String>,
}

impl SearchSymbols {
    /// The search terms, lower case, without empty ones and duplicates; none is an error.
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
    #[serde(default)]
    #[schemars(description = "Blattnummer; ohne Angabe das Blatt des Auftrags")]
    pub page: Option<i64>,
}

#[derive(Deserialize, JsonSchema)]
pub struct PlaceSymbol {
    pub symbol_id: String,
    #[serde(default)]
    #[schemars(description = "Pfad des Stromkreises (Nummer wie im Blattrand); das Symbol kommt in seine Mitte. Statt 'x'.")]
    pub path: Option<i64>,
    #[serde(default)]
    #[schemars(description = "x im Pfad des Stromkreises, wenn nicht die Mitte des Pfads")]
    pub x: Option<f64>,
    #[serde(default)]
    #[schemars(
        description = "Höhe; weglassen für Arten mit fester Höhe nach dem Blattaufbau (Klemmen, Kabel, Feldgeräte, Schutz, Schütze, SPS-Kanäle). Nötig für Arten ohne feste Höhe (Kontakte, Kästen)."
    )]
    pub y: Option<f64>,
    #[serde(default)]
    #[schemars(description = "Kennzeichen, z. B. K2. Weglassen für automatische Vergabe.")]
    pub tag: Option<String>,
    #[serde(default)]
    #[schemars(description = "true = genau auf y setzen, neben dem Blattaufbau. Nur wenn der Auftrag diese Lage ausdrücklich verlangt.")]
    pub free: bool,
}

#[derive(Deserialize, JsonSchema)]
pub struct DrawWire {
    #[schemars(description = "Punkte [x, y] des Linienzugs, das erste und das letzte auf Anschlusspunkten")]
    #[schemars(length(min = 2))]
    pub points: Vec<[f64; 2]>,
}

#[derive(Deserialize, JsonSchema)]
pub struct Link {
    #[schemars(description = "ein Ende: Kennzeichen:Anschluss wie in get_page, z. B. '-K1:13'")]
    pub from: String,
    #[schemars(description = "das andere Ende, z. B. '-X1:5', oder eine Schiene des Blatts, z. B. 'L+'")]
    pub to: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct Connect {
    #[schemars(description = "Verbindungen auf dem Blatt des Auftrags, je von Anschluss zu Anschluss")]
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
    #[serde(default)]
    #[schemars(description = "Schriftgrösse, Standard 10")]
    pub size: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
pub struct PlaceFieldFeeder {
    #[schemars(description = "Name eines Feldgeräts, z. B. 'Fühler PT100', oder seine Rolle ('Stellventil', 'Umwälzpumpe')")]
    pub device: String,
    #[schemars(description = "x-Lage der linken Ader im Pfad (Raster 10 vom Blattnullpunkt)")]
    pub x: f64,
    #[serde(default)]
    #[schemars(description = "Weglassen: die Klemmenlinie des Blattaufbaus. Eine andere Höhe gilt nur mit free=true.")]
    pub y: Option<f64>,
    #[serde(default)]
    #[schemars(description = "true = eigene Klemmenreihe auf y, wenn der Auftrag das ausdrücklich verlangt")]
    pub free: bool,
    /// Wires end 20 pt above the terminals (stub); without it (typicals) they start at the terminals.
    #[serde(default = "yes")]
    #[schemars(skip)]
    pub stub: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, JsonSchema)]
pub struct FixStandard {
    #[serde(default)]
    #[schemars(description = "Texte, Leitungen, Raster, Klemmen, Feldabgänge oder Symbolstil; ohne Angabe alle")]
    pub rule: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct SetDeviceTag {
    pub handle: u64,
    pub tag: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct LinkToDevice {
    #[schemars(description = "Handles der Symbole aus get_page: weitere Klemmen einer Leiste, Kontakte, Kabeladern, Teilsymbole")]
    #[schemars(length(min = 1))]
    pub handles: Vec<u64>,
    #[schemars(description = "Kennzeichen des Geräts oder Kabels, z. B. -X1, -P3 oder -W2")]
    pub tag: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct AddDeviceTerminals {
    #[schemars(description = "Kennzeichen des vorhandenen Geräts, z. B. -P3 (auch auf einem anderen Blatt)")]
    pub tag: String,
    #[schemars(description = "Namen der Anschlüsse, z. B. [\"11\", \"14\"]; je einer wird eine Geräteklemme")]
    #[schemars(length(min = 1))]
    pub pins: Vec<String>,
    #[schemars(description = "x der ersten Klemme; die weiteren folgen je 40 pt nach rechts")]
    pub x: f64,
    pub y: f64,
}

#[derive(Deserialize, JsonSchema)]
pub struct Objects {
    #[schemars(description = "Handles aus get_page (Gerät, Leitung, Text, Verbindungspunkt)")]
    #[schemars(length(min = 1))]
    pub handles: Handles,
}

#[derive(Deserialize, JsonSchema)]
pub struct MoveObjects {
    #[schemars(description = "Handles aus get_page (Gerät, Leitung, Text, Verbindungspunkt)")]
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
    #[schemars(description = "Blatttitel, z. B. 'Klappenantriebe'")]
    pub title: String,
    #[serde(default)]
    #[schemars(description = "Blattnummer; weglassen = nächste freie nach like_page")]
    pub number: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Formular von diesem Blatt; Standard: Blatt des Nutzers")]
    pub like_page: Option<i64>,
}

#[derive(Deserialize, JsonSchema)]
pub struct Replace {
    pub from: String,
    pub to: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct CopyPages {
    #[serde(default)]
    #[schemars(description = "Kürzel der Anlage, deren Blätter kopiert werden, z. B. 'H12'")]
    pub plant: Option<String>,
    #[serde(default)]
    #[schemars(description = "neues Kürzel, z. B. 'H13'")]
    pub new_plant: Option<String>,
    #[serde(default)]
    #[schemars(description = "einzelne Blätter (statt oder zusätzlich zu 'plant')")]
    pub pages: Vec<i64>,
    #[serde(default)]
    #[schemars(description = "Nummer des ersten neuen Blatts; ohne Angabe der nächste freie Zehnerblock")]
    pub start: Option<i64>,
    #[serde(default)]
    #[schemars(description = "weitere Wörter ersetzen, z. B. Gruppe FBH → Gruppe Halle")]
    pub replace: Vec<Replace>,
}

#[derive(Deserialize, JsonSchema)]
pub struct DeletePages {
    pub pages: Vec<i64>,
}

#[derive(Deserialize, JsonSchema)]
pub struct OpenPage {
    #[schemars(description = "Nummer eines bestehenden Blatts (wie in list_pages)")]
    pub page: i64,
}

#[derive(Deserialize, JsonSchema)]
pub struct AddLink {
    pub x: f64,
    pub y: f64,
    #[schemars(description = "vollständige Adresse mit https://")]
    pub url: String,
    #[serde(default)]
    #[schemars(description = "Zeile über der Adresse, z. B. 'Datenblatt NV24A-MP-TPC'")]
    pub label: Option<String>,
    #[serde(default)]
    #[schemars(description = "Schriftgrösse, Standard 8")]
    pub size: Option<f64>,
}

// What `match_style` aligns (a plain comment, not a description: the field `what` describes it)
#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StylePart {
    Texte,
    Leitungen,
}

#[derive(Deserialize, JsonSchema)]
pub struct MatchStyle {
    #[serde(default)]
    #[schemars(description = "das Vorbild, z. B. 130")]
    pub like_page: Option<i64>,
    /// Several models: per text kind the most frequent style over all of them wins.
    #[serde(default)]
    #[schemars(skip)]
    pub like_pages: Vec<i64>,
    #[serde(default)]
    #[schemars(description = "Blätter, die angeglichen werden; ohne Angabe das Blatt des Auftrags")]
    pub pages: Vec<i64>,
    #[serde(default)]
    #[schemars(description = "ohne Angabe beides")]
    pub what: Vec<StylePart>,
    /// Only what the proposal newly drew on its sheet.
    #[serde(default)]
    #[schemars(skip)]
    pub only_new: bool,
}

// Text kind of a device (described at the field `kind`)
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
    #[schemars(description = "Handles aus get_page (Gerät, Leitung, Text, Verbindungspunkt)")]
    #[schemars(length(min = 1))]
    pub handles: Handles,
    #[serde(default)]
    #[schemars(description = "Schriftgrösse in pt")]
    pub size: Option<f64>,
    #[serde(default)]
    pub bold: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Schriftart, z. B. Helvetica")]
    pub font: Option<String>,
    #[serde(default)]
    #[schemars(description = "nur diese Textart eines Geräts: sKen Kennzeichen, sTyp Typ, sBez Bezeichnung, sTx1 Text 1/AKS, sOrt Ort, sLge Lage/Verweis, sAns Anschlüsse")]
    pub kind: Option<TextKind>,
}
