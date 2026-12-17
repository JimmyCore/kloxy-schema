//! Register of the tools: one source for name, description, permission, arguments and execution.
//!
//! The arguments of a tool are a Rust type (`serde` to read, `schemars` for the schema); the comments of the
//! fields are the description the model sees. The AI's tool list is made from it (`Spec::schema`), not
//! from a second description written by hand. Whoever calls a tool gets errors from reading the
//! arguments in domain language (`read_args`).
//!
//! `C` is the context a tool runs in: `ToolCtx` for the tools on the schematic (here in
//! `kxsdk`), the workspace for the tools of the agent runtime (`kxcore::ai`).

use schemars::gen::SchemaSettings;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};

/// `Ok((result for the model, one line for the history))` or `Err(message for the model)`.
pub type ToolResult = Result<(Value, String), String>;

/// Which permission a tool needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// any agent (flow: question, plan; overviews)
    Any,
    /// lesen
    Read,
    /// draw and change
    Draw,
    /// draw or set tags
    DrawOrTag,
}

impl Need {
    /// Do these permissions meet it?
    pub fn met(self, read: bool, draw: bool, tag: bool) -> bool {
        match self {
            Need::Any => true,
            Need::Read => read,
            Need::Draw => draw,
            Need::DrawOrTag => draw || tag,
        }
    }
}

/// What helpers of a team (`run_agents`) may do with a tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Team {
    /// only the main agent
    #[default]
    No,
    /// helpers too (reading)
    Read,
    /// helpers too, with an area of their own: it only adds (checked against the area)
    Add,
}

/// What kind of work a tool belongs to: a task of one kind is offered only its tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Topic {
    /// drawing, project objects, lists, checks
    #[default]
    Engineering,
    /// article master, price lists, offers, parties
    Commercial,
    /// symbol libraries and device types of the company
    Library,
}

/// A tool in the register.
pub struct Spec<'c, C: ?Sized> {
    pub name: &'static str,
    /// description for the model (what, when to take it, what it returns)
    pub doc: String,
    pub need: Need,
    /// name in the history the user reads ("Leitung", "Symbole suchen")
    pub word: &'static str,
    pub team: Team,
    pub reach: Reach,
    pub topic: Topic,
    /// changes the company catalogue (articles, device types, libraries): only for whoever keeps it
    pub catalogue: bool,
    schema: fn() -> Value,
    run: Run<'c, C>,
}

/// Execution of a tool: read the arguments, then the typed function.
type Run<'c, C> = Box<dyn Fn(&mut C, &Value) -> ToolResult + 'c>;

impl<'c, C: ?Sized + 'c> Spec<'c, C> {
    /// A tool with argument type `A`: schema and reading of the arguments come from the type.
    pub fn new<A: DeserializeOwned + JsonSchema + 'static>(name: &'static str, doc: impl Into<String>, need: Need, run: fn(&mut C, A) -> ToolResult) -> Self {
        Spec {
            name,
            doc: doc.into(),
            need,
            word: name,
            team: Team::No,
            reach: Reach::Sheet,
            topic: Topic::Engineering,
            catalogue: false,
            schema: schema_of::<A>,
            run: Box::new(move |c, v| run(c, read_args::<A>(v)?)),
        }
    }

    /// Name in the history.
    pub fn word(mut self, word: &'static str) -> Self {
        self.word = word;
        self
    }

    /// What helpers may do with it.
    pub fn team(mut self, team: Team) -> Self {
        self.team = team;
        self
    }

    /// Where it acts, if not only in the proposal.
    pub fn reach(mut self, reach: Reach) -> Self {
        self.reach = reach;
        self
    }

    /// The kind of work it belongs to.
    pub fn topic(mut self, topic: Topic) -> Self {
        self.topic = topic;
        self
    }

    /// It changes the company catalogue.
    pub fn catalogue(mut self) -> Self {
        self.catalogue = true;
        self
    }

    /// Does it only read (or steer the flow)? Then it needs no proposal and works in the ask mode too.
    pub fn reads(&self) -> bool {
        matches!(self.need, Need::Any | Need::Read)
    }

    /// The essentials without execution, for lists that only look up.
    pub fn info(&self) -> Info {
        Info { name: self.name, need: self.need, word: self.word, team: self.team, reach: self.reach, topic: self.topic, catalogue: self.catalogue }
    }

    /// Properties and required fields of the arguments, as the providers expect them (`properties`, `required`).
    pub fn schema(&self) -> Value {
        (self.schema)()
    }

    /// Runs the tool with the model's arguments.
    pub fn call(&self, c: &mut C, input: &Value) -> ToolResult {
        (self.run)(c, input)
    }

    /// May an agent with these permissions take it?
    pub fn allowed(&self, read: bool, draw: bool, tag: bool) -> bool {
        self.need.met(read, draw, tag)
    }
}

/// Name, permission, word, team, reach and topic of a tool (without execution, `'static`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    pub name: &'static str,
    pub need: Need,
    pub word: &'static str,
    pub team: Team,
    pub reach: Reach,
    pub topic: Topic,
    pub catalogue: bool,
}

/// Where a tool acts (scripts take only what stays in the proposal).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// in the schematic, as part of the proposal: discarding takes it back (or it only reads)
    Sheet,
    /// writes at once outside the proposal (library, article master, file): discarding does not take it back
    Lasting,
    /// belongs to the conversation (question, plan)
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

/// Schema of the arguments: `{"properties": {...}, "required": [...]}`, without references (all inlined), without
/// `null` for what can be left out and without number formats the providers do not know.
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

/// What the providers do not need: number formats (`double`, `int64`, `uint32`), titles and defaults (`default`; what
/// is missing is in the description). Lower bounds 0 for unsigned
/// numbers stay (they say something). In `properties` the keys are names of arguments (`title` too),
/// they stay.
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

/// Reads the arguments; an error says in domain language what is wrong. Missing arguments (`null`) count as empty.
pub fn read_args<A: DeserializeOwned>(v: &Value) -> Result<A, String> {
    let v = if v.is_null() { Value::Object(Map::new()) } else { v.clone() };
    serde_json::from_value(v).map_err(|e| german(&e.to_string()))
}

/// The messages of `serde` in German, as the tools wrote them themselves before.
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

    /// A wire as a polyline; the descriptions are model text, so they stay German.
    #[derive(serde::Deserialize, JsonSchema)]
    #[allow(dead_code)] // only schema and reading are checked
    struct Wire {
        #[schemars(description = "Punkte [x, y]")]
        points: Vec<[f64; 2]>,
        #[serde(default)]
        #[schemars(description = "Schriftgrösse")]
        size: Option<f64>,
        #[serde(default)]
        #[schemars(description = "Art")]
        kind: Option<Kind>,
        #[serde(default)]
        #[schemars(description = "Titel eines Blatts")]
        title: Option<String>,
        /// Set by the program only; the model does not see it.
        #[serde(default)]
        #[schemars(skip)]
        internal: bool,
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
        assert_eq!(s["properties"]["size"], json!({"type": "number", "description": "Schriftgrösse"}), "no null and no default: {s}");
        assert_eq!(s["properties"]["kind"]["enum"], json!(["texte", "leitungen"]), "{s}");
        assert!(!s.to_string().contains("format") && !s.to_string().contains("$ref"), "{s}");
        assert_eq!(s["properties"]["title"]["description"], "Titel eines Blatts", "an argument named 'title' stays: {s}");
        assert!(s["properties"].get("internal").is_none(), "skipped fields stay hidden: {s}");
        assert!(!s.to_string().contains("polyline"), "the type's own doc does not reach the model: {s}");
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
