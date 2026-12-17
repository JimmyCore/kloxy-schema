//! Typicals: a ready circuit the company draws again and again (a motor feeder, a heating feeder, a field feeder with
//! its terminals). One format for all of them: parts that name what is drawn (a package under the rails, a field
//! device, a saved macro), an option that switches parts on and off, and texts, article and channel that carry
//! placeholders which are filled from the engineering model of the aggregate the typical is placed for.
//!
//! This module is data only. The placeholders are the names of the engineering table columns (`aggregate.tag`,
//! `param.power_kw`, `point.S01.address` …); the project side fills them and says which it could not.

use crate::model::{Channel, Condition, Entry, Meta, ParamDef};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a part draws.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PartKind {
    /// package under the supply rails (name in the editor's list of packages)
    Kit { name: String },
    /// field device of the library with its terminals and cable (name or part of it, or a role word)
    Feeder { device: String },
    /// saved drawing of the company (`Makros/<file>`); an old `.ewd` macro too
    Macro { file: String },
    /// symbol of the company's principle library at a place relative to the origin of the typical, optionally an
    /// aggregate of the plant (AKS code and name; empty code: the part is no aggregate, like a shut-off valve)
    Symbol {
        symbol: String,
        at: [f64; 2],
        #[serde(default, skip_serializing_if = "String::is_empty")]
        aggregate_code: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        aggregate_name: String,
        /// where the text group stands (`above`, `below`, `left`, `right`); empty: the template decides
        #[serde(default, skip_serializing_if = "String::is_empty")]
        side: String,
    },
}

impl PartKind {
    /// What the part refers to, for messages.
    pub fn target(&self) -> &str {
        match self {
            PartKind::Kit { name } => name,
            PartKind::Feeder { device } => device,
            PartKind::Macro { file } => file,
            PartKind::Symbol { symbol, .. } => symbol,
        }
    }
}

/// One part of a typical.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TypicalPart {
    /// stable name inside the typical: a re-run and a regeneration find the same part again
    pub key: String,
    pub what: PartKind,
    /// the part is drawn only when the option has one of the values
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Condition>,
    /// text field of the drawn device (`description`, `tag`, `location`) → text with `{placeholders}`
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub texts: BTreeMap<String, String>,
    /// article number of the drawn device, or a placeholder (`{aggregate.article}`); empty: the planner chooses it
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub article: String,
    /// the controller channel the part's signal goes to; none: the part has no channel
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<Channel>,
    /// signal of the field device, or a placeholder (`{point.X01.signal}`); empty: the article says it
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signal: String,
}

/// An aggregate type (and variant) the typical is meant for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bind {
    /// id of the aggregate type in the catalog
    pub aggregate_type: String,
    /// variant of the circuit (`Stern-Dreieck`, `Frequenzumrichter`); empty: any
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub variant: String,
}

/// One end of a pipe: the connection point of a part (by its index) or a free point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PipeEnd {
    Port { part: String, port: usize },
    At { at: [f64; 2] },
}

/// A pipe between two ends, drawn in the colour and style of its medium.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pipe {
    pub from: PipeEnd,
    pub to: PipeEnd,
    /// name in the media table (`Heizung Vorlauf`)
    pub medium: String,
    /// a flow arrow in the direction from → to
    #[serde(default, skip_serializing_if = "is_false")]
    pub arrow: bool,
    /// the short code of the medium beside the pipe
    #[serde(default, skip_serializing_if = "is_false")]
    pub label: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// A short text at a place relative to the origin of the typical.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub at: [f64; 2],
    pub text: String,
}

/// A typical of the company.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Typical {
    #[serde(flatten)]
    pub meta: Meta,
    pub name: String,
    /// other names a planner or the AI may use for it
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// aggregate types it is the circuit of; empty: it is picked by name only
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub binds: Vec<Bind>,
    /// choices that switch parts (with or without bypass, with or without service switch)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<ParamDef>,
    pub parts: Vec<TypicalPart>,
    /// pipes between the parts of a principle typical
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pipes: Vec<Pipe>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl Entry for Typical {
    const DIR: &'static str = "bausteine";
    const KIND: &'static str = "baustein";
    fn meta(&self) -> &Meta {
        &self.meta
    }
    fn meta_mut(&mut self) -> &mut Meta {
        &mut self.meta
    }
}

/// Words compared without case, dashes and slashes.
fn norm(s: &str) -> String {
    s.to_lowercase().replace(['-', '_', '/'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The names between braces in a text: `Pumpe {aggregate.tag} ({param.power_kw} kW)` → `aggregate.tag`, `param.power_kw`.
pub fn placeholders(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else { break };
        let name = after[..close].trim();
        if !name.is_empty() && !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
        rest = &after[close + 1..];
    }
    out
}

impl Typical {
    /// The value of an option: the one given, else its default, else empty.
    pub fn option_value(&self, key: &str, given: &BTreeMap<String, String>) -> String {
        given.get(key).cloned().or_else(|| self.options.iter().find(|o| o.key == key).and_then(|o| o.default.clone())).unwrap_or_default()
    }

    /// The parts a placement with these options draws, in the order of the typical. An option that is not allowed is
    /// refused with what it may be.
    pub fn parts_for(&self, given: &BTreeMap<String, String>) -> Result<Vec<&TypicalPart>, String> {
        for (k, v) in given {
            let Some(o) = self.options.iter().find(|o| &o.key == k) else { return Err(format!("«{k}» ist keine Option von {}.", self.name)) };
            if !o.choices.is_empty() && !o.choices.contains(v) {
                return Err(format!("«{v}» ist bei «{}» nicht möglich: {}.", o.label, o.choices.join(", ")));
            }
        }
        Ok(self.parts.iter().filter(|p| p.when.as_ref().is_none_or(|c| c.equals.contains(&self.option_value(&c.param, given)))).collect())
    }

    /// Every placeholder of the typical, with the part it stands in.
    pub fn all_placeholders(&self) -> Vec<(&str, String)> {
        let mut out = Vec::new();
        for p in &self.parts {
            for t in p.texts.values().map(String::as_str).chain([p.article.as_str(), p.signal.as_str()]) {
                for n in placeholders(t) {
                    out.push((p.key.as_str(), n));
                }
            }
        }
        out
    }

    /// Whether `want` is the name or an alias, ignoring case and dashes.
    pub fn is_named(&self, want: &str) -> bool {
        let w = norm(want);
        std::iter::once(self.name.as_str()).chain(self.aliases.iter().map(String::as_str)).any(|n| norm(n) == w)
    }
}

/// The typical for a name: exact (name or alias) first, then one whose name is contained in the wish or contains it.
pub fn find<'a>(list: &'a [Typical], want: &str) -> Option<&'a Typical> {
    let w = norm(want);
    let names = |t: &'a Typical| std::iter::once(t.name.as_str()).chain(t.aliases.iter().map(String::as_str)).map(norm).collect::<Vec<_>>();
    list.iter().find(|t| t.is_named(want)).or_else(|| list.iter().find(|t| names(t).iter().any(|n| !n.is_empty() && (w.contains(n.as_str()) || n.contains(w.as_str())))))
}

/// An id from a name: lower case, letters and digits, dashes between words (`Pumpe 3~` → `pumpe-3`).
pub fn id_from_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        let c = match c {
            'ä' => "ae".to_string(),
            'ö' => "oe".to_string(),
            'ü' => "ue".to_string(),
            c if c.is_ascii_alphanumeric() => c.to_string(),
            _ => String::new(),
        };
        if c.is_empty() {
            if !out.is_empty() && !out.ends_with('-') {
                out.push('-');
            }
        } else {
            out.push_str(&c);
        }
    }
    out.trim_end_matches('-').to_string()
}

/// A typical of the first format: the company file `Typicals/*.json` (one object or a list), German keys, each part a
/// package or a field device.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Legacy {
    name: String,
    beschreibung: String,
    alias: Vec<String>,
    teile: Vec<LegacyPart>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LegacyPart {
    paket: String,
    feldgeraet: String,
}

impl Typical {
    /// Typicals of a company file of the first format. A part has either a package or a field device. An entry
    /// without name or parts is an error that names it, so a broken file is not read as empty.
    pub fn from_legacy(text: &str) -> Result<Vec<Typical>, String> {
        let list: Vec<Legacy> = match serde_json::from_str::<Vec<Legacy>>(text) {
            Ok(v) => v,
            Err(_) => vec![serde_json::from_str::<Legacy>(text).map_err(|e| format!("Der Baustein ist nicht lesbar: {e}"))?],
        };
        list.into_iter().map(Typical::from_one_legacy).collect()
    }

    fn from_one_legacy(l: Legacy) -> Result<Typical, String> {
        if l.name.trim().is_empty() {
            return Err("Ein Baustein hat keinen Namen.".into());
        }
        let mut parts = Vec::new();
        for (i, p) in l.teile.iter().enumerate() {
            let what = match (p.paket.trim(), p.feldgeraet.trim()) {
                ("", "") => return Err(format!("{}: Teil {} hat weder Paket noch Feldgerät.", l.name, i + 1)),
                (k, "") => PartKind::Kit { name: k.into() },
                ("", f) => PartKind::Feeder { device: f.into() },
                _ => return Err(format!("{}: Teil {} hat Paket und Feldgerät, es darf nur eines sein.", l.name, i + 1)),
            };
            parts.push(TypicalPart { key: format!("t{}", i + 1), what, when: None, texts: BTreeMap::new(), article: String::new(), channel: None, signal: String::new() });
        }
        if parts.is_empty() {
            return Err(format!("{}: der Baustein hat keine Teile.", l.name));
        }
        Ok(Typical {
            meta: Meta::new(&id_from_name(&l.name)),
            name: l.name.trim().into(),
            aliases: l.alias,
            description: l.beschreibung,
            binds: Vec::new(),
            options: Vec::new(),
            parts,
            pipes: Vec::new(),
            notes: Vec::new(),
            note: String::new(),
        })
    }
}

fn builtin_one(name: &str, description: &str, aliases: &[&str], kit: &str) -> Typical {
    Typical {
        meta: Meta::new(&id_from_name(name)),
        name: name.into(),
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
        description: description.into(),
        binds: Vec::new(),
        options: Vec::new(),
        parts: vec![TypicalPart { key: "t1".into(), what: PartKind::Kit { name: kit.into() }, when: None, texts: BTreeMap::new(), article: String::new(), channel: None, signal: String::new() }],
        pipes: Vec::new(),
        notes: Vec::new(),
        note: String::new(),
    }
}

/// The typicals the program brings: the circuits of its packages under their usual names.
pub fn builtin() -> Vec<Typical> {
    vec![
        builtin_one(
            "Pumpe 3~",
            "Motorschutzschalter, Klemmen U V W PE, Drehstrommotor",
            &["Motor 3~", "Ventilator 3~", "Umwälzpumpe 3~", "Drehstrompumpe", "Pumpe Drehstrom", "Ventilator Drehstrom"],
            "Motorabgang 3~",
        ),
        builtin_one("Heizung 3~", "Leitungsschutz 3-polig, Klemmen, Heizung 3PE", &["Elektroheizung", "Heizregister 3~"], "Heizung 3~"),
        builtin_one("Abgang 3~", "Leitungsschutz 3-polig, Klemmen L1 L2 L3 N PE, Abgang", &["Verbraucher 3~"], "Abgang 3~"),
        builtin_one("Abgang 1~", "Leitungsschutz 1-polig, Klemmen L N PE, Abgang", &["Pumpe 1~", "Motor 1~", "Ventilator 1~", "Verbraucher 1~", "Steckdose"], "Abgang 1~"),
    ]
}
