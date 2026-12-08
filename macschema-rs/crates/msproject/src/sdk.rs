//! Register der Werkzeuge (Etappe E3.1): eine Quelle für Name, Beschreibung, Recht, Argumente und Ausführung.
//!
//! Die Argumente eines Werkzeugs sind ein Rust-Typ (`serde` zum Lesen, `schemars` für das Schema); die Kommentare der
//! Felder sind die Beschreibung, die das Modell sieht. Die Werkzeugliste der KI entsteht daraus (`Spec::schema`), nicht
//! aus einer zweiten, von Hand geschriebenen Beschreibung. Wer ein Werkzeug aufruft, bekommt Fehler beim Lesen der
//! Argumente in Fachsprache (`read_args`).
//!
//! `C` ist der Zusammenhang, in dem ein Werkzeug läuft: `ToolCtx` für die Werkzeuge auf dem Schema (hier in
//! `msproject`), der Arbeitsbereich für die Werkzeuge der Agenten-Laufzeit (`mscore::ai`).

use schemars::gen::SchemaSettings;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};

/// `Ok((Ergebnis für das Modell, eine Zeile für den Verlauf))` oder `Err(Meldung für das Modell)`.
pub type ToolResult = Result<(Value, String), String>;

/// Welches Recht ein Werkzeug braucht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// jeder Agent (Ablauf: Rückfrage, Plan; Übersichten)
    Any,
    /// lesen
    Read,
    /// zeichnen und ändern
    Draw,
    /// zeichnen oder Kennzeichen setzen
    DrawOrTag,
}

/// Was Helfer eines Teams (`run_agents`) mit einem Werkzeug dürfen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Team {
    /// nur der Hauptagent
    #[default]
    No,
    /// auch Helfer (lesen)
    Read,
    /// auch Helfer, und mit eigenem Bereich: es fügt nur hinzu (geprüft gegen den Bereich)
    Add,
}

/// Ein Werkzeug im Register.
pub struct Spec<'c, C: ?Sized> {
    pub name: &'static str,
    /// Beschreibung für das Modell (Was, wann nehmen, was es liefert)
    pub doc: String,
    pub need: Need,
    /// Name im Verlauf, den der Nutzer liest („Leitung“, „Symbole suchen“)
    pub word: &'static str,
    pub team: Team,
    pub reach: Reach,
    schema: fn() -> Value,
    run: Run<'c, C>,
}

/// Ausführung eines Werkzeugs: Argumente lesen, dann die getypte Funktion.
type Run<'c, C> = Box<dyn Fn(&mut C, &Value) -> ToolResult + 'c>;

impl<'c, C: ?Sized + 'c> Spec<'c, C> {
    /// Ein Werkzeug mit Argumenttyp `A`: Schema und Lesen der Argumente kommen aus dem Typ.
    pub fn new<A: DeserializeOwned + JsonSchema + 'static>(name: &'static str, doc: impl Into<String>, need: Need, run: fn(&mut C, A) -> ToolResult) -> Self {
        Spec { name, doc: doc.into(), need, word: name, team: Team::No, reach: Reach::Sheet, schema: schema_of::<A>, run: Box::new(move |c, v| run(c, read_args::<A>(v)?)) }
    }

    /// Name im Verlauf.
    pub fn word(mut self, word: &'static str) -> Self {
        self.word = word;
        self
    }

    /// Was Helfer damit dürfen.
    pub fn team(mut self, team: Team) -> Self {
        self.team = team;
        self
    }

    /// Wo es wirkt, wenn nicht nur im Vorschlag.
    pub fn reach(mut self, reach: Reach) -> Self {
        self.reach = reach;
        self
    }

    /// Liest es nur (oder steuert den Ablauf)? Dann braucht es keinen Vorschlag und geht auch im Modus Fragen.
    pub fn reads(&self) -> bool {
        matches!(self.need, Need::Any | Need::Read)
    }

    /// Das Wesentliche ohne Ausführung, für Listen, die nur nachschlagen.
    pub fn info(&self) -> Info {
        Info { name: self.name, need: self.need, word: self.word, team: self.team, reach: self.reach }
    }

    /// Eigenschaften und Pflichtfelder der Argumente, wie die Anbieter sie erwarten (`properties`, `required`).
    pub fn schema(&self) -> Value {
        (self.schema)()
    }

    /// Das Werkzeug mit den Argumenten des Modells ausführen.
    pub fn call(&self, c: &mut C, input: &Value) -> ToolResult {
        (self.run)(c, input)
    }

    /// Darf ein Agent mit diesen Rechten es nehmen?
    pub fn allowed(&self, read: bool, draw: bool, tag: bool) -> bool {
        match self.need {
            Need::Any => true,
            Need::Read => read,
            Need::Draw => draw,
            Need::DrawOrTag => draw || tag,
        }
    }
}

/// Name, Recht, Wort und Team eines Werkzeugs (ohne Ausführung, `'static`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    pub name: &'static str,
    pub need: Need,
    pub word: &'static str,
    pub team: Team,
    pub reach: Reach,
}

/// Wo ein Werkzeug wirkt (Etappe E4: Skripte nehmen nur, was im Vorschlag bleibt).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// im Schema, als Teil des Vorschlags: Verwerfen nimmt es zurück (oder es liest nur)
    Sheet,
    /// schreibt sofort ausserhalb des Vorschlags (Bibliothek, Artikelstamm, Datei): Verwerfen nimmt es nicht zurück
    Lasting,
    /// gehört zum Gespräch (Rückfrage, Plan)
    Talk,
}

impl Info {
    pub fn reads(&self) -> bool {
        matches!(self.need, Need::Any | Need::Read)
    }
}

/// Werkzeug ohne Argumente.
#[derive(serde::Deserialize, JsonSchema, Default)]
pub struct NoArgs {}

/// Schema der Argumente: `{"properties": {...}, "required": [...]}`, ohne Verweise (alles eingesetzt), ohne
/// `null` für Weglassbares und ohne Zahlformate, die die Anbieter nicht kennen.
pub fn schema_of<A: JsonSchema>() -> Value {
    let settings = SchemaSettings::draft07().with(|s| {
        s.option_add_null_type = false;
        s.option_nullable = false;
        s.inline_subschemas = true;
    });
    let root = settings.into_generator().into_root_schema_for::<A>();
    let mut v = serde_json::to_value(root.schema).unwrap_or(Value::Null);
    clean(&mut v);
    let props = v.get("properties").cloned().unwrap_or_else(|| json!({}));
    let required = v.get("required").cloned().unwrap_or_else(|| json!([]));
    json!({ "properties": props, "required": required })
}

/// Was die Anbieter nicht brauchen: Zahlformate (`double`, `int64`, `uint32`), Titel und Vorgaben (`default`; was
/// fehlt, steht in der Beschreibung). Untergrenzen 0 für Zahlen
/// ohne Vorzeichen bleiben (sie sagen etwas). In `properties` sind die Schlüssel Namen von Argumenten (auch `title`),
/// die bleiben.
fn clean(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.remove("format");
            m.remove("title");
            m.remove("$schema");
            m.remove("default");
            for (k, x) in m.iter_mut() {
                match (k.as_str(), x) {
                    ("properties", Value::Object(props)) => props.values_mut().for_each(clean),
                    (_, x) => clean(x),
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(clean),
        _ => {}
    }
}

/// Argumente lesen; ein Fehler sagt in Fachsprache, was nicht stimmt. Fehlende Argumente (`null`) gelten als leer.
pub fn read_args<A: DeserializeOwned>(v: &Value) -> Result<A, String> {
    let v = if v.is_null() { Value::Object(Map::new()) } else { v.clone() };
    serde_json::from_value(v).map_err(|e| german(&e.to_string()))
}

/// Die Meldungen von `serde` auf Deutsch, so wie die Werkzeuge sie bisher selbst schrieben.
fn german(e: &str) -> String {
    if let Some(f) = e.strip_prefix("missing field `").and_then(|r| r.split('`').next()) {
        return format!("Parameter '{f}' fehlt");
    }
    if let Some(r) = e.strip_prefix("invalid type: ") {
        let (got, want) = r.split_once(", expected ").unwrap_or((r, ""));
        let want = match want {
            "f64" | "f32" => "eine Zahl",
            "i64" | "i32" | "u64" | "u32" | "usize" => "eine ganze Zahl",
            "a string" => "ein Text",
            "a boolean" => "true oder false",
            w if w.starts_with("a sequence") || w.starts_with("an array") => "eine Liste",
            w => w,
        };
        return format!("Falscher Wert ({got}), erwartet {want}");
    }
    if let Some(r) = e.strip_prefix("invalid length ") {
        let (n, want) = r.split_once(", expected ").unwrap_or((r, ""));
        let want = want.strip_prefix("an array of length ").map(|k| format!("{k} Werte")).unwrap_or_else(|| want.to_string());
        return format!("Falsche Anzahl ({n}), erwartet {want}");
    }
    if let Some(r) = e.strip_prefix("unknown variant `") {
        let (got, rest) = r.split_once('`').unwrap_or((r, ""));
        let want = rest.split_once("expected ").map(|x| x.1).unwrap_or("").trim_start_matches("one of ").replace(" or ", ", ").replace('`', "'");
        return format!("'{got}' gibt es nicht, möglich: {want}");
    }
    format!("Argumente passen nicht: {e}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Leitung als Linienzug
    #[derive(serde::Deserialize, JsonSchema)]
    #[allow(dead_code)] // nur Schema und Lesen geprüft
    struct Wire {
        /// Punkte [x, y]
        points: Vec<[f64; 2]>,
        /// Schriftgrösse
        #[serde(default)]
        size: Option<f64>,
        /// Art
        #[serde(default)]
        kind: Option<Kind>,
        /// Titel eines Blatts
        #[serde(default)]
        title: Option<String>,
    }

    #[derive(serde::Deserialize, JsonSchema)]
    #[serde(rename_all = "lowercase")]
    enum Kind {
        Texte,
        Leitungen,
    }

    #[test]
    fn the_schema_comes_from_the_type() {
        let s = schema_of::<Wire>();
        assert_eq!(s["required"], json!(["points"]));
        assert_eq!(s["properties"]["points"]["description"], "Punkte [x, y]");
        assert_eq!(s["properties"]["points"]["items"]["minItems"], 2);
        assert_eq!(s["properties"]["size"], json!({"type": "number", "description": "Schriftgrösse"}), "ohne null und Vorgabe: {s}");
        assert_eq!(s["properties"]["kind"]["enum"], json!(["texte", "leitungen"]), "{s}");
        assert!(!s.to_string().contains("format") && !s.to_string().contains("$ref"), "{s}");
        assert_eq!(s["properties"]["title"]["description"], "Titel eines Blatts", "ein Argument 'title' bleibt: {s}");
        assert_eq!(schema_of::<NoArgs>(), json!({"properties": {}, "required": []}));
    }

    #[test]
    fn errors_speak_german() {
        let e = |v: Value| read_args::<Wire>(&v).err().unwrap();
        assert_eq!(e(json!({})), "Parameter 'points' fehlt");
        assert_eq!(e(json!({"points": [[1, 2], [3]]})), "Falsche Anzahl (1), erwartet 2 Werte");
        assert_eq!(e(json!({"points": [[1, "a"]]})), "Falscher Wert (string \"a\"), erwartet eine Zahl");
        assert_eq!(e(json!({"points": [], "kind": "bilder"})), "'bilder' gibt es nicht, möglich: 'texte', 'leitungen'");
        assert!(read_args::<NoArgs>(&Value::Null).is_ok());
    }
}
