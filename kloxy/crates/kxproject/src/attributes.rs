//! Attributes a company defines on the project or on an object kind (`Garantie bis` on plants). Their values belong to
//! the project or the object that holds them.

use crate::edit::Holder;
use crate::kinds::{Linked, Object, ObjectId, ObjectKind};
use crate::{Date, Delta, Edit, Money, Project, Value, ValueType};
use std::path::Path;

/// What an attribute is set on: the project itself or every object of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AttributeOf {
    Project,
    Objects(ObjectKind),
}

impl AttributeOf {
    /// Stable key for files and the SDK: `project` or the code of the kind.
    pub fn code(self) -> &'static str {
        match self {
            AttributeOf::Project => "project",
            AttributeOf::Objects(k) => k.code(),
        }
    }

    pub fn from_code(code: &str) -> Option<AttributeOf> {
        if code == "project" {
            return Some(AttributeOf::Project);
        }
        ObjectKind::ALL.iter().copied().find(|k| k.code() == code).map(AttributeOf::Objects)
    }

    /// German, for the UI.
    pub fn label(self) -> &'static str {
        match self {
            AttributeOf::Project => "Projekt",
            AttributeOf::Objects(k) => k.label(),
        }
    }

    /// Every choice, the project first.
    pub fn all() -> Vec<AttributeOf> {
        std::iter::once(AttributeOf::Project).chain(ObjectKind::ALL.iter().copied().map(AttributeOf::Objects)).collect()
    }

    /// May `holder` hold a value of an attribute set on this?
    pub fn holds(self, holder: Holder) -> bool {
        match (self, holder) {
            (AttributeOf::Project, Holder::Project) => true,
            (AttributeOf::Objects(k), Holder::Object(o)) => o.kind() == k,
            _ => false,
        }
    }
}

crate::id::by_code!(AttributeOf, "eine Art von Objekt oder «project»");

impl From<ObjectKind> for AttributeOf {
    fn from(k: ObjectKind) -> AttributeOf {
        AttributeOf::Objects(k)
    }
}

/// The definition of an attribute.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AttributeDef {
    /// stable key (`warranty_until`), unique per object kind
    pub key: String,
    /// German label for the UI
    pub label: String,
    pub applies_to: AttributeOf,
    pub value_type: ValueType,
    /// reported as missing where empty; never blocks entering data
    pub required: bool,
}

impl Default for AttributeDef {
    fn default() -> Self {
        AttributeDef { key: String::new(), label: String::new(), applies_to: AttributeOf::Objects(ObjectKind::Plant), value_type: ValueType::Text, required: false }
    }
}

impl Linked for AttributeDef {
    fn refs(&self) -> Vec<ObjectId> {
        Vec::new()
    }

    fn name(&self) -> String {
        if self.label.is_empty() {
            self.key.clone()
        } else {
            self.label.clone()
        }
    }

    fn unique_key(&self) -> Option<String> {
        (!self.key.is_empty()).then(|| format!("{} {}", self.applies_to.code(), self.key))
    }
}

/// The attributes the company defines, kept as `merkmale.json` in the company folder. Every project follows them when
/// it opens and when they change: a new one is added, a changed one takes the new label and type. One the company
/// removes stays in the projects that have it, with its values.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CompanyAttributes {
    pub attributes: Vec<AttributeDef>,
}

/// What following the company's attributes did to a project.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Followed {
    pub added: usize,
    pub updated: usize,
    /// German, one per attribute the project could not take (its values do not fit the new type)
    pub kept: Vec<String>,
}

impl Followed {
    pub fn is_empty(&self) -> bool {
        self.added == 0 && self.updated == 0 && self.kept.is_empty()
    }

    /// German, one sentence; empty when nothing happened.
    pub fn message(&self) -> String {
        let mut parts = Vec::new();
        if self.added + self.updated > 0 {
            parts.push(format!("Merkmale der Firma: {} neu, {} nachgeführt.", self.added, self.updated));
        }
        parts.extend(self.kept.iter().cloned());
        parts.join(" ")
    }
}

impl CompanyAttributes {
    pub const FILE: &'static str = "merkmale.json";

    /// The attributes of the company folder `dir`; a missing file is none.
    pub fn load(dir: &Path) -> Result<CompanyAttributes, String> {
        let path = dir.join(Self::FILE);
        match std::fs::read_to_string(&path) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("Merkmale {}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(CompanyAttributes::default()),
            Err(e) => Err(format!("Merkmale {}: {e}", path.display())),
        }
    }

    /// Writes them to the company folder `dir`, through a temporary file so a reader never sees half of it.
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let path = dir.join(Self::FILE);
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| format!("Merkmale {}: {e}", path.display()))
    }

    pub fn find(&self, of: AttributeOf, key: &str) -> Option<&AttributeDef> {
        self.attributes.iter().find(|a| a.applies_to == of && a.key == key)
    }

    /// Adds `def` (`old` none) or replaces the attribute `old`; refused with a German reason.
    pub fn set(&mut self, old: Option<(AttributeOf, &str)>, def: AttributeDef) -> Result<(), String> {
        problem(&def)?;
        let at = match old {
            Some((of, key)) => Some(self.attributes.iter().position(|a| a.applies_to == of && a.key == key).ok_or_else(|| format!("Das Merkmal {key} gibt es nicht mehr."))?),
            None => None,
        };
        if self.attributes.iter().enumerate().any(|(i, a)| Some(i) != at && a.applies_to == def.applies_to && a.key == def.key) {
            return Err(format!("{} hat schon ein Merkmal «{}».", def.applies_to.label(), def.key));
        }
        match at {
            Some(i) => self.attributes[i] = def,
            None => self.attributes.push(def),
        }
        Ok(())
    }

    /// Removes the attribute; false when there is none.
    pub fn remove(&mut self, of: AttributeOf, key: &str) -> bool {
        let n = self.attributes.len();
        self.attributes.retain(|a| !(a.applies_to == of && a.key == key));
        self.attributes.len() != n
    }

    /// Brings `p` up to these attributes: adds the missing ones, updates the changed ones (matched by object kind and
    /// key), removes nothing. Returns what it did and the changes, for undo.
    pub fn follow(&self, p: &mut Project) -> (Followed, Vec<Delta>) {
        let mut done = Followed::default();
        let mut deltas = Vec::new();
        for def in &self.attributes {
            let here = p.objects().attributes.iter().find(|(_, a)| a.applies_to == def.applies_to && a.key == def.key).map(|(id, a)| (id, a.clone()));
            let edit = match here {
                None => Edit::Add(Object::AttributeDef(def.clone())),
                Some((_, a)) if a == *def => continue,
                Some((id, _)) => Edit::Set(id.into(), Object::AttributeDef(def.clone())),
            };
            match p.apply(&edit) {
                Ok(a) => {
                    if matches!(edit, Edit::Add(_)) {
                        done.added += 1;
                    } else {
                        done.updated += 1;
                    }
                    deltas.push(a.delta);
                }
                Err(e) => done.kept.push(format!("Merkmal «{}» nicht nachgeführt: {e}", def.name())),
            }
        }
        (done, deltas)
    }
}

/// Why `def` cannot be saved, in German.
pub fn problem(def: &AttributeDef) -> Result<(), String> {
    let key = &def.key;
    let ok = key.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !ok {
        return Err(format!("Der Schlüssel «{key}» geht nicht: Kleinbuchstaben, Ziffern und _ , zuerst ein Buchstabe (z. B. garantie_bis)."));
    }
    if def.label.trim().is_empty() {
        return Err("Das Merkmal braucht eine Bezeichnung.".into());
    }
    if matches!(&def.value_type, ValueType::Choice(o) if o.iter().all(|x| x.trim().is_empty())) {
        return Err("Eine Auswahl braucht mindestens einen Wert.".into());
    }
    Ok(())
}

/// The value `text` means for an attribute of type `t`, as the user types it (`30.06.2028`, `1'250.50`, `ja`); `None`
/// for an empty text. A reference names an object of the project.
pub fn parse_value(t: &ValueType, text: &str, p: &Project) -> Result<Option<Value>, String> {
    let s = text.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let bad = || format!("«{s}» ist kein Wert für {}.", t.label());
    let number = |s: &str| s.replace(['\'', ' ', '\u{2019}'], "").replace(',', ".").parse::<f64>().ok().filter(|n| n.is_finite());
    let v = match t {
        ValueType::Text => Value::Text(s.to_string()),
        ValueType::Number { unit } => Value::Number(number(s.strip_suffix(unit.as_str()).unwrap_or(s).trim()).ok_or_else(bad)?),
        ValueType::Bool => match s.to_lowercase().as_str() {
            "ja" | "j" | "true" | "1" | "x" => Value::Bool(true),
            "nein" | "n" | "false" | "0" => Value::Bool(false),
            _ => return Err(bad()),
        },
        ValueType::Date => Value::Date(parse_date(s).ok_or_else(bad)?),
        ValueType::Money => {
            let n = number(s.trim_start_matches("CHF").trim_end_matches(".-").trim()).ok_or_else(bad)?;
            Value::Money(Money((n * 100.0).round() as i64))
        }
        ValueType::Choice(options) => Value::Text(options.iter().find(|o| o.eq_ignore_ascii_case(s)).cloned().ok_or_else(bad)?),
        ValueType::Ref(kind) => {
            let hits: Vec<ObjectId> = p.objects().all().into_iter().filter(|(id, o)| id.kind() == *kind && (o.name() == s || p.label(*id) == s)).map(|(id, _)| id).collect();
            match hits.as_slice() {
                [one] => Value::Ref(*one),
                [] => return Err(format!("Im Projekt gibt es kein Objekt «{s}» der Art {}.", kind.label())),
                _ => return Err(format!("«{s}» ist nicht eindeutig.")),
            }
        }
    };
    Ok(Some(v))
}

/// `31.12.2026`, `31.12.26` or `2026-12-31`.
fn parse_date(s: &str) -> Option<Date> {
    let n = |x: &str| x.trim().parse::<u16>().ok();
    if let [y, m, d] = s.split('-').collect::<Vec<_>>()[..] {
        return Date::new(n(y)?, u8::try_from(n(m)?).ok()?, u8::try_from(n(d)?).ok()?);
    }
    let [d, m, y] = s.split('.').collect::<Vec<_>>()[..] else { return None };
    let y = n(y)?;
    Date::new(if y < 100 { 2000 + y } else { y }, u8::try_from(n(m)?).ok()?, u8::try_from(n(d)?).ok()?)
}

/// A value as the user reads and types it back: Swiss dates and amounts, `ja`/`nein`, the name of a referenced object.
pub fn value_text(v: &Value, p: &Project) -> String {
    let name = |id: &ObjectId| p.objects().get(*id).map(|o| o.name()).unwrap_or_default();
    match v {
        Value::Text(t) => t.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => (if *b { "ja" } else { "nein" }).into(),
        Value::Date(d) => d.to_string(),
        Value::Money(m) => m.to_string(),
        Value::Rate(r) => r.to_string(),
        Value::Ref(id) => name(id),
        Value::Refs(ids) => ids.iter().map(name).collect::<Vec<_>>().join(", "),
    }
}
