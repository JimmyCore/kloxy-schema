//! Plant-bound function descriptions. Only authored content is persisted with a plant.
use crate::{Id, ObjectId, ObjectKind, ObjectRef, Project};
use kxcatalog::repository::EngineeringCatalog;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Description {
    pub functions: Vec<Function>,
    pub devices: Vec<DeviceRole>,
    pub edits: BTreeMap<String, Override>,
    pub chapter: String,
    pub excerpt: bool,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceRole {
    pub role: String,
    pub tag: String,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Override {
    pub text: String,
    pub original: String,
    pub version: u32,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Mode,
    Interlock,
    Alarm,
    Setpoint,
    Loop,
    Schedule,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mode => "Betriebsart",
            Self::Interlock => "Verriegelung",
            Self::Alarm => "Alarm",
            Self::Setpoint => "Sollwert",
            Self::Loop => "Regelkreis",
            Self::Schedule => "Zeitprogramm",
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Function {
    pub key: String,
    pub kind: Kind,
    pub text: String,
    pub point: Option<Id<crate::DataPoint>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feedback: Option<crate::feedback::Feedback>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clauses: Vec<crate::feedback::Clause>,
    pub priority: String,
    pub value: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Block {
    pub key: String,
    pub title: String,
    pub plant_type: String,
    pub role: String,
    pub typical: String,
    pub text: String,
    pub version: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Paragraph {
    pub key: String,
    pub title: String,
    pub generated: String,
    pub text: String,
    pub version: u32,
    pub stale: bool,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Point {
    pub id: Id<crate::DataPoint>,
    pub key: String,
    pub text: String,
    pub functions: Vec<String>,
    pub io: String,
    pub signal: String,
    pub alarm_class: String,
    pub bacnet_instance: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Chapter {
    pub id: ObjectId,
    pub code: String,
    pub name: String,
    pub description: Description,
    pub paragraphs: Vec<Paragraph>,
    pub points: Vec<Point>,
    pub findings: Vec<String>,
    pub fields: BTreeMap<String, String>,
}

fn fill(text: &str, fields: &BTreeMap<String, String>, findings: &mut Vec<String>) -> String {
    let mut rest = text;
    let mut out = String::new();
    while let Some((prefix, tail)) = rest.split_once("{{") {
        out.push_str(prefix);
        let Some((path, next)) = tail.split_once("}}") else {
            findings.push("Platzhalter nicht geschlossen.".into());
            return out + "{{" + tail;
        };
        match fields.get(path.trim()).filter(|v| !v.trim().is_empty()) {
            Some(value) => out.push_str(value),
            None => {
                findings.push(format!("Unbekanntes oder leeres Feld „{path}“."));
                out.push_str(&format!("{{{{{path}}}}}"));
            }
        }
        rest = next;
    }
    out + rest
}

impl Chapter {
    fn add(&mut self, key: String, title: String, source: &str, version: u32, tags: Vec<String>) {
        let generated = fill(source, &self.fields, &mut self.findings);
        let own = self.description.edits.get(&key);
        let stale = own.is_some_and(|o| o.original != generated || o.version != version);
        let text = own.map_or_else(|| generated.clone(), |o| o.text.clone());
        let mut tags = tags;
        tags.extend(
            text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.')))
                .filter(|s| s.starts_with('-') && s.chars().any(|c| c.is_alphabetic()))
                .map(|s| s.trim_end_matches('.').to_string()),
        );
        tags.sort();
        tags.dedup();
        self.paragraphs.push(Paragraph { key, title, generated, text, version, stale, tags });
    }

    fn model(&mut self) {
        let mut keys = BTreeSet::new();
        for f in &self.description.functions {
            if f.key.trim().is_empty() || !keys.insert(&f.key) {
                self.findings.push(format!("Funktionsschlüssel „{}“ fehlt oder ist doppelt.", f.key));
            }
            if f.kind == Kind::Alarm && f.priority.trim().is_empty() {
                self.findings.push(format!("Alarm „{}“ ohne Priorität.", f.key));
            }
            if f.kind == Kind::Setpoint && f.value.parse::<f64>().map_or(true, |v| !v.is_finite() || f.min.is_some_and(|m| v < m) || f.max.is_some_and(|m| v > m)) {
                self.findings.push(format!("Sollwert „{}“ fehlt oder liegt ausserhalb der Grenzen.", f.key));
            }
            let prefix = format!("function.{}", f.key);
            for (name, value) in [("text", &f.text), ("value", &f.value), ("priority", &f.priority)] {
                self.fields.insert(format!("{prefix}.{name}"), value.clone());
            }
            for (n, clause) in f.clauses.iter().enumerate() {
                self.fields.insert(format!("{prefix}.clause.{n}"), format!("{} · {}", clause.source, clause.expected));
                if let Some(delay) = &clause.delay {
                    self.fields.insert(format!("{prefix}.clause.{n}.delay"), delay.to_string());
                }
                for id in clause.points() {
                    if let Some(point) = self.points.iter_mut().find(|p| p.id == id) {
                        if !point.functions.contains(&f.key) {
                            point.functions.push(f.key.clone())
                        }
                    }
                }
            }
            if let Some(feedback) = &f.feedback {
                self.fields.insert(format!("{prefix}.condition"), feedback.condition.label().into());
                if let Some(delay) = &feedback.delay {
                    self.fields.insert(format!("{prefix}.delay"), delay.to_string());
                }
                self.fields.insert(format!("{prefix}.source"), feedback.source.clone());
                self.findings.extend(feedback.unresolved.iter().map(|question| format!("{} · {question}", f.key)));
                for (role, id, _) in feedback.roles() {
                    if let Some(point) = self.points.iter_mut().find(|p| p.id == id) {
                        point.functions.push(f.key.clone());
                        self.fields.insert(format!("{prefix}.{role}"), point.key.clone());
                    }
                }
            }
            if let Some(p) = self.points.iter_mut().find(|p| Some(p.id) == f.point) {
                p.functions.push(f.key.clone());
                self.fields.insert(format!("{prefix}.point"), p.key.clone());
                if f.kind == Kind::Setpoint {
                    self.fields.insert(format!("point.{}.setpoint", p.key), f.value.clone());
                }
            } else if f.point.is_some() || (f.clauses.is_empty() && f.feedback.is_none() && matches!(f.kind, Kind::Alarm | Kind::Interlock)) {
                self.findings.push(format!("{} „{}“ ohne gültigen Datenpunkt.", f.kind.label(), f.key));
            }
        }
        for p in &mut self.points {
            p.functions.dedup()
        }
        if !self.description.functions.is_empty() {
            for p in self.points.iter().filter(|p| p.functions.is_empty()) {
                self.findings.push(format!("{} ohne Funktion.", p.key));
            }
        }
    }
}

impl Project {
    pub fn chapters(&self, cat: &dyn EngineeringCatalog, typicals: &[kxcatalog::Typical], blocks: &[Block]) -> Vec<Chapter> {
        let coverage = self.typical_coverage(typicals);
        let cols = crate::table::columns(ObjectKind::Plant);
        let mut chapters = Vec::new();
        for (id, plant) in self.objects().plants.iter() {
            let mut fields: BTreeMap<_, _> = cols.iter().zip(self.cells_of(ObjectRef::Plant(plant), &cols)).map(|(c, v)| (format!("plant.{}", c.key), v)).collect();
            fields.insert("plant.name".into(), plant.name.clone());
            fields.insert("plant.code".into(), plant.code.clone());
            let points = self
                .objects()
                .data_points
                .iter()
                .filter(|(_, d)| d.plant == id)
                .map(|(pid, d)| {
                    let key = d.key(&plant.code);
                    fields.insert(format!("point.{key}.text"), d.text.clone());
                    Point {
                        id: pid,
                        io: d.io.code().into(),
                        signal: d.signal.clone(),
                        key,
                        text: d.text.clone(),
                        functions: vec![],
                        alarm_class: d.alarm_class.clone(),
                        bacnet_instance: d.bacnet_instance,
                    }
                })
                .collect();
            let mut ch = Chapter { id: id.into(), code: plant.code.clone(), name: plant.name.clone(), description: plant.description.clone(), paragraphs: vec![], points, findings: vec![], fields };
            ch.model();
            let mut roles = BTreeMap::<String, Vec<_>>::new();
            for (aid, a) in self.objects().aggregates.iter().filter(|(_, a)| a.plant == id) {
                let mut names = BTreeSet::from([a.code.clone(), a.aggregate_type.clone(), a.tag()]);
                if let Some(alias) = match a.code.as_str() {
                    "PU" => Some("pump"),
                    "VE" | "VT" => Some("fan"),
                    "LE" | "LI" => Some("light"),
                    _ => None,
                } {
                    names.insert(alias.into());
                }
                if let Some(role) = a.params.get("role") {
                    names.insert(role.clone());
                }
                for role in names.into_iter().filter(|r| !r.is_empty()) {
                    roles.entry(role).or_default().push((aid, a));
                }
            }
            for (role, entries) in &roles {
                if let [(aid, a)] = entries.as_slice() {
                    ch.fields.insert(format!("role.{role}.tag"), a.tag());
                    if let Ok(values) = self.typical_values(cat, (*aid).into()) {
                        for (k, v) in values {
                            if !k.starts_with("plant.") {
                                ch.fields.insert(format!("role.{role}.{}", k.trim_start_matches("aggregate.")), v);
                            }
                        }
                    }
                }
            }
            let mut assigned = BTreeSet::new();
            let mut manual = BTreeMap::new();
            for binding in &plant.description.devices {
                let role = binding.role.trim();
                let tag = binding.tag.trim().trim_start_matches('-');
                if role.is_empty() || tag.is_empty() || !assigned.insert(role) {
                    ch.findings.push(format!("Geräterolle „{role}“ unvollständig oder doppelt."));
                    continue;
                }
                // An explicit device owns the complete role, including fields and links.
                let prefix = format!("role.{role}.");
                ch.fields.retain(|key, _| !key.starts_with(&prefix));
                if let Some(entries) = roles.get_mut(role) {
                    if entries.len() > 1 {
                        entries.retain(|(_, a)| a.tag().eq_ignore_ascii_case(tag));
                        if entries.len() != 1 {
                            entries.clear();
                            ch.findings.push(format!("Rolle {role} ist mehreren Aggregaten zugeordnet. Kennzeichen {tag} ist nicht eindeutig zuweisbar."));
                        }
                    }
                }
                manual.insert(role, format!("-{tag}"));
                ch.fields.insert(format!("role.{role}.tag"), format!("-{tag}"));
            }
            for b in blocks.iter().filter(|b| b.plant_type.is_empty() || b.plant_type == plant.plant_type) {
                if (b.role.is_empty() || (manual.contains_key(b.role.as_str()) && !roles.contains_key(&b.role))) && b.typical.is_empty() {
                    let tags = roles
                        .iter()
                        .filter(|(r, _)| !manual.contains_key(r.as_str()) && b.text.contains(&format!("role.{r}.")))
                        .flat_map(|(_, v)| v.iter().map(|(_, a)| a.tag()))
                        .collect::<BTreeSet<_>>();
                    let text = if b.role.is_empty() { b.text.clone() } else { b.text.replace("{{aggregate.tag}}", &format!("{{{{role.{}.tag}}}}", b.role)) };
                    ch.add(b.key.clone(), b.title.clone(), &text, b.version, tags.into_iter().collect());
                    continue;
                }
                for (aid, a) in self.objects().aggregates.iter().filter(|(_, a)| a.plant == id) {
                    if !b.role.is_empty() && !roles.get(&b.role).is_some_and(|v| v.iter().any(|(i, _)| *i == aid)) {
                        continue;
                    }
                    if !b.typical.is_empty() && !coverage.iter().any(|c| c.aggregate == ObjectId::Aggregate(aid) && c.typical.as_ref() == Some(&b.typical)) {
                        continue;
                    }
                    let explicit = manual.get(b.role.as_str());
                    let mut fields = ch.fields.clone();
                    fields.extend(self.typical_values(cat, aid.into()).unwrap_or_default());
                    let tag = explicit.cloned().unwrap_or_else(|| a.tag());
                    if explicit.is_some() {
                        fields.insert("aggregate.tag".into(), tag.clone());
                    }
                    std::mem::swap(&mut ch.fields, &mut fields);
                    ch.add(format!("{}:{}", b.key, aid.as_u32()), b.title.clone(), &b.text, b.version, vec![tag]);
                    ch.fields = fields;
                }
            }
            if !plant.description.chapter.is_empty() {
                ch.add("@chapter".into(), "Ergänzung".into(), &plant.description.chapter, 0, vec![]);
            }
            for (key, edit) in &plant.description.edits {
                if !ch.paragraphs.iter().any(|p| &p.key == key) {
                    ch.paragraphs.push(Paragraph { key: key.clone(), title: "Quelle entfallen".into(), generated: String::new(), text: edit.text.clone(), version: 0, stale: true, tags: vec![] });
                }
            }
            chapters.push(ch);
        }
        chapters.sort_by(|a, b| a.code.cmp(&b.code));
        chapters
    }
}

impl Description {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}
