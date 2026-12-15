//! What a setting is, without its storage: key, labels, scopes, level and the kind of value it takes.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Who may set a value. A setting of the user scope never changes a drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    User,
    Company,
    Project,
}

/// How many people need to see a setting. The window shows only `Basis` in its simple mode; search finds everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// the few settings a simple user needs
    Basis,
    /// everything else; has a sensible default
    Experte,
}

/// What changing a value touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// only what is shown or how the program feels
    View,
    /// what is created from now on
    NewWork,
    /// sheets and objects that exist already
    ExistingSheets,
}

/// What a setting that touches sheets that exist already changes in them. The core can say what a pending value would
/// touch (`Workspace::setting_effect`) and can apply it as one undo step or leave the existing sheets alone
/// (`Workspace::setting_apply`); a new kind needs a branch in both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Touch {
    /// the tags of devices and cables follow the path rule
    Tags,
    /// the letters of the tags follow the letter profile
    Letters,
}

impl Touch {
    /// What it touches, singular and plural, for "betrifft 14 Kennzeichen".
    pub fn noun(self) -> [&'static str; 2] {
        match self {
            Touch::Tags | Touch::Letters => ["Kennzeichen", "Kennzeichen"],
        }
    }
}

/// A small drawing the window shows next to the setting, so a person sees the look before keeping it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Preview {
    /// the grid of the sheet: spacing and form of the marks
    Grid,
    /// the width of a wire
    Wire,
    /// the grid the connection points of devices lie on
    Pins,
}

/// The areas of the settings window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Area {
    Company,
    Standards,
    Numbering,
    Sheets,
    Drawing,
    Electrical,
    Automation,
    Buses,
    Generator,
    Checks,
    Lists,
    Ai,
    Data,
    Program,
}

impl Area {
    /// Place in the tree of the window: the areas keep the order of the plan.
    pub fn rank(self) -> u8 {
        self as u8
    }

    pub fn label(self) -> &'static str {
        match self {
            Area::Company => "Firma",
            Area::Standards => "Normen und Kennzeichnung",
            Area::Numbering => "Nummerierung",
            Area::Sheets => "Blätter und Formulare",
            Area::Drawing => "Zeichnungsstil",
            Area::Electrical => "Elektro",
            Area::Automation => "Automation",
            Area::Buses => "Busse und Netze",
            Area::Generator => "Generator",
            Area::Checks => "Prüfungen",
            Area::Lists => "Listen und Ausgabe",
            Area::Ai => "KI",
            Area::Data => "Datenquellen",
            Area::Program => "Programm",
        }
    }
}

/// An option of a choice.
#[derive(Debug, Serialize)]
pub struct Opt {
    /// what is stored: a string, or a number written as text (`"2"`)
    pub value: &'static str,
    pub label: &'static str,
    /// more words the command line and the AI may use for it
    #[serde(skip)]
    pub words: &'static [&'static str],
}

/// A named value outside the range of a number (the page's own grid).
#[derive(Debug, Serialize)]
pub struct Automatic {
    pub value: f64,
    pub label: &'static str,
}

/// A `{placeholder}` of a pattern: what it stands for and a value for the sample the window shows under the pattern.
#[derive(Debug, Serialize)]
pub struct Placeholder {
    pub token: &'static str,
    pub label: &'static str,
    pub sample: &'static str,
}

/// The kind of value, and with it the control, the check and the text form.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    Switch,
    Choice {
        options: &'static [Opt],
    },
    Number {
        min: f64,
        max: f64,
        presets: &'static [f64],
        automatic: Option<Automatic>,
    },
    /// free text, one line
    Text,
    /// text with `{placeholders}` that the window shows with a sample
    Pattern {
        placeholders: &'static [Placeholder],
    },
    /// a folder (`folder`) or a file
    Path {
        folder: bool,
    },
    /// a list of texts
    List,
    /// a value with several fields; the window plugs in an editor of its own for it
    Record {
        name: &'static str,
    },
}

/// The code a value is stored under for a choice: the string, or the number as text.
pub fn code_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

impl Kind {
    /// Checks a value of the right JSON type and brings it to its stored form; the reason when it is not allowed.
    pub fn check(&self, label: &str, v: &Value) -> Result<Value, String> {
        match self {
            Kind::Switch => v.as_bool().map(Value::Bool).ok_or_else(|| format!("{label}: ja oder nein.")),
            Kind::Choice { options } => {
                let code = code_of(v).ok_or_else(|| format!("{label}: keine Auswahl."))?;
                match options.iter().find(|o| o.value.eq_ignore_ascii_case(&code)) {
                    Some(o) => Ok(from_code(o.value, v)),
                    None => Err(format!("{label} „{code}“: {}.", allowed(options))),
                }
            }
            Kind::Number { min, max, automatic, .. } => {
                let n = v.as_f64().filter(|n| n.is_finite()).ok_or_else(|| format!("{label}: keine Zahl."))?;
                if (*min..=*max).contains(&n) || automatic.as_ref().is_some_and(|a| a.value == n) {
                    return Ok(number_value(n, v));
                }
                let auto = automatic.as_ref().map(|a| format!("{} ({}) oder ", a.value, a.label)).unwrap_or_default();
                Err(format!("{label}: {auto}{} bis {}.", min.to_string().replace('.', ","), max))
            }
            Kind::Text | Kind::Path { .. } => v.as_str().map(|s| Value::String(s.trim().to_string())).ok_or_else(|| format!("{label}: kein Text.")),
            Kind::Pattern { .. } => v.as_str().map(|s| Value::String(s.trim().to_string())).ok_or_else(|| format!("{label}: kein Muster.")),
            Kind::List => match v {
                Value::Array(a) if a.iter().all(Value::is_string) => Ok(v.clone()),
                _ => Err(format!("{label}: keine Liste.")),
            },
            Kind::Record { .. } => Ok(v.clone()),
        }
    }

    /// Brings a stored value into what the kind allows (numbers into their range, a wrong choice dropped); `None` when
    /// nothing sensible is left and the default applies.
    pub fn clean(&self, v: &Value) -> Option<Value> {
        match self {
            Kind::Number { min, max, automatic, .. } => {
                let n = v.as_f64().filter(|n| n.is_finite())?;
                let n = match automatic {
                    Some(a) if n < *min => a.value,
                    _ => n.clamp(*min, *max),
                };
                Some(number_value(n, v))
            }
            Kind::Choice { options } => options.iter().find(|o| code_of(v).is_some_and(|c| o.value.eq_ignore_ascii_case(&c))).map(|o| from_code(o.value, v)),
            Kind::Text | Kind::Path { .. } | Kind::Pattern { .. } => v.as_str().map(|s| Value::String(s.trim().to_string())),
            Kind::List => v.is_array().then(|| v.clone()),
            _ => Some(v.clone()),
        }
    }

    /// Reads what a person or the AI typed (`ja`, `5,5`, `kreuze`) for this kind; lists take one more item.
    pub fn parse_text(&self, label: &str, input: &str) -> Result<Value, String> {
        let input = input.trim();
        match self {
            Kind::Switch => match input.to_lowercase().as_str() {
                "1" | "ja" | "j" | "true" | "an" | "ein" | "yes" => Ok(Value::Bool(true)),
                "0" | "nein" | "n" | "false" | "aus" | "no" => Ok(Value::Bool(false)),
                other => Err(format!("„{other}“ ist weder ja noch nein.")),
            },
            Kind::Choice { options } => {
                let wanted = input.to_lowercase();
                let hit = options.iter().find(|o| o.value.eq_ignore_ascii_case(&wanted) || o.label.to_lowercase() == wanted || o.words.iter().any(|w| w.eq_ignore_ascii_case(&wanted)));
                match hit {
                    Some(o) => Ok(from_code(o.value, &Value::Null)),
                    None => Err(format!("{label} „{input}“: {}.", allowed(options))),
                }
            }
            Kind::Number { .. } => {
                let n: f64 = input.replace(',', ".").parse().map_err(|_| format!("{label} „{input}“ ist keine Zahl."))?;
                self.check(label, &Value::from(n))
            }
            Kind::Text | Kind::Path { .. } | Kind::Pattern { .. } => Ok(Value::String(input.to_string())),
            Kind::List => Ok(Value::Array(vec![Value::String(input.to_string())])),
            Kind::Record { .. } => serde_json::from_str(input).map_err(|e| format!("{label}: {e}")),
        }
    }
}

fn allowed(options: &[Opt]) -> String {
    options.iter().map(|o| o.value).collect::<Vec<_>>().join(", ")
}

/// The code as the JSON type the stored value has: a number for a number code, else a string.
fn from_code(code: &str, like: &Value) -> Value {
    match (like, code.parse::<i64>()) {
        (Value::String(_), _) | (_, Err(_)) => Value::String(code.to_string()),
        (_, Ok(n)) => Value::from(n),
    }
}

/// A whole number stays an integer (the stored form of counts), the rest a float.
fn number_value(n: f64, like: &Value) -> Value {
    if like.is_i64() || like.is_u64() {
        return Value::from(n as i64);
    }
    serde_json::Number::from_f64(n).map(Value::Number).unwrap_or(Value::Null)
}

/// Texts and switches of a setting for the window, the search, the command line and the AI.
#[derive(Debug, Serialize)]
pub struct Meta {
    /// `group.name`; for a setting of the user scope the path in the settings file
    pub key: &'static str,
    pub area: Area,
    pub level: Level,
    pub label: &'static str,
    pub help: &'static str,
    /// words search finds it under
    pub synonyms: &'static [&'static str],
    /// words of the command `app.settings` (`raster`, `theme` …)
    #[serde(skip)]
    pub words: &'static [&'static str],
    pub scopes: &'static [Scope],
    /// the company may fix the value for its projects
    pub lockable: bool,
    pub effect: Effect,
    /// what it changes in the sheets that exist; set exactly when `effect` is `ExistingSheets`
    pub touches: Option<Touch>,
    /// a sample drawing next to the control
    pub preview: Option<Preview>,
    pub unit: &'static str,
    /// false: kept for the program (favourites, recently used), not shown in the window
    pub shown: bool,
}

impl Meta {
    /// Fills the defaults of a setting of the user scope: view effect, never locked.
    pub const fn user(key: &'static str, area: Area, level: Level, label: &'static str, help: &'static str) -> Meta {
        Meta { key, area, level, label, help, synonyms: &[], words: &[], scopes: &[Scope::User], lockable: false, effect: Effect::View, touches: None, preview: None, unit: "", shown: true }
    }

    /// Fills the defaults of a setting of the company and project scopes: lockable, for new work.
    pub const fn firm(key: &'static str, area: Area, level: Level, label: &'static str, help: &'static str) -> Meta {
        Meta {
            key,
            area,
            level,
            label,
            help,
            synonyms: &[],
            words: &[],
            scopes: &[Scope::Company, Scope::Project],
            lockable: true,
            effect: Effect::NewWork,
            touches: None,
            preview: None,
            unit: "",
            shown: true,
        }
    }

    pub const fn synonyms(mut self, s: &'static [&'static str]) -> Meta {
        self.synonyms = s;
        self
    }

    pub const fn words(mut self, w: &'static [&'static str]) -> Meta {
        self.words = w;
        self
    }

    pub const fn scopes(mut self, s: &'static [Scope]) -> Meta {
        self.scopes = s;
        self
    }

    pub const fn effect(mut self, e: Effect) -> Meta {
        self.effect = e;
        self
    }

    /// The setting changes sheets that exist already, in the way `t` says.
    pub const fn touches(mut self, t: Touch) -> Meta {
        self.effect = Effect::ExistingSheets;
        self.touches = Some(t);
        self
    }

    pub const fn preview(mut self, p: Preview) -> Meta {
        self.preview = Some(p);
        self
    }

    pub const fn unit(mut self, u: &'static str) -> Meta {
        self.unit = u;
        self
    }

    pub const fn hidden(mut self) -> Meta {
        self.shown = false;
        self
    }

    pub const fn unlockable(mut self) -> Meta {
        self.lockable = false;
        self
    }

    /// The group of the setting inside its area, as the window titles it: the settings of one group sit together.
    pub fn section(&self) -> &'static str {
        section_of(self.key)
    }

    /// Does the search text hit the label, a synonym, the key or the help? Case does not matter.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty() || [self.label, self.key, self.help].iter().chain(self.synonyms).any(|t| t.to_lowercase().contains(&q))
    }
}

/// The title of a group of settings: the part of the key before the dot. A new group needs a title here (a test checks).
fn section_of(key: &str) -> &'static str {
    match key.split_once('.').map_or(key, |k| k.0) {
        "company" => "Firmenprofil",
        "sheets" => "Formulare",
        "symbols" => "Symbole",
        "principle" => "Prinzipschema",
        "checks" => "Prüfungen",
        "standard" => "Firmenstandard",
        "catalog" => "Katalog",
        "ui" => "Oberfläche",
        "sheet" => "Raster und Fang",
        "paths" => "Ordner",
        "tasks" => "Neue Aufträge",
        "numbering" => "Klemmen",
        "tags" => "Kennzeichnung",
        "plants" => "Anlagen",
        "project" => "Projekt",
        "revisions" => "Revisionen",
        "plc" => "SPS",
        "electrical" => "Schienen",
        "norm" => "Normprüfung",
        "channels" => "Kanäle",
        _ => "",
    }
}
