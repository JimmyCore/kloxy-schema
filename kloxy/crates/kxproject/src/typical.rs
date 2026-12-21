//! Filling a typical for one aggregate: which parts the options draw, and the texts, article, signal and channel of
//! each part with its placeholders replaced by what the engineering model knows. A placeholder the model cannot fill
//! is reported with the part it stands in; its text is left out, never drawn with the braces in it.
//!
//! The names are those of the engineering tables: `aggregate.<column>` (`aggregate.tag`, `aggregate.name`),
//! `plant.<column>`, `param.<key>` (the aggregate's own value, else its article's, else the type's default),
//! `article.<maker|typ|name|data key>`, `point.<code>.<column>` (`point.S01.address`) and `option.<key>`.

use crate::derive::{product_of, value_of};
use crate::table::columns;
use crate::{ObjectId, ObjectKind, ObjectRef, Project};
use kxcatalog::typical::placeholders;
use kxcatalog::{repository::EngineeringCatalog, Channel, PartKind, Typical};
use std::collections::BTreeMap;

/// One part, filled.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct FilledPart {
    pub key: String,
    pub what: PartKind,
    /// text field → text; a field with an unfilled placeholder is not here
    pub texts: BTreeMap<String, String>,
    pub article: String,
    pub signal: String,
    pub channel: Option<Channel>,
}

/// A placeholder the model could not fill.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Unfilled {
    /// key of the part it stands in
    pub part: String,
    /// `texts.description`, `article` or `signal`
    pub field: String,
    pub placeholder: String,
    /// German reason for the planner
    pub why: String,
}

/// What a typical gives for one aggregate.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Filled {
    pub typical: String,
    pub aggregate: ObjectId,
    pub parts: Vec<FilledPart>,
    pub unfilled: Vec<Unfilled>,
}

impl Project {
    /// Everything a placeholder can name for `aggregate`, by name. A value that is empty is not in the map.
    pub fn typical_values(&self, cat: &dyn EngineeringCatalog, aggregate: ObjectId) -> Result<BTreeMap<String, String>, String> {
        let Some(ObjectRef::Aggregate(a)) = self.get(aggregate) else { return Err(format!("{} ist kein Aggregat.", aggregate.code())) };
        let mut out = BTreeMap::new();
        let mut put = |name: String, value: String| {
            if !value.trim().is_empty() {
                out.insert(name, value.trim().to_string());
            }
        };
        let cols = columns(ObjectKind::Aggregate);
        for (c, v) in cols.iter().zip(self.cells_of(ObjectRef::Aggregate(a), &cols)) {
            put(format!("aggregate.{}", c.key), v);
        }
        put("aggregate.tag".into(), a.tag());
        if let Some(plant) = self.objects().plants.get(a.plant) {
            let cols = columns(ObjectKind::Plant);
            for (c, v) in cols.iter().zip(self.cells_of(ObjectRef::Plant(plant), &cols)) {
                put(format!("plant.{}", c.key), v);
            }
        }
        let ty = cat.aggregate_type(&a.aggregate_type);
        let keys = ty.iter().flat_map(|t| t.params.iter().map(|p| p.key.clone())).chain(a.params.keys().cloned());
        for k in keys {
            if let Some(v) = value_of(cat, a, &k) {
                put(format!("param.{k}"), v);
            }
        }
        if let Some(p) = product_of(cat, a) {
            put("article.maker".into(), p.maker.clone());
            put("article.typ".into(), p.typ.clone());
            put("article.name".into(), p.name.clone());
            for (k, v) in &p.data {
                put(format!("article.{k}"), v.clone());
            }
        }
        let tag = a.tag();
        let cols = columns(ObjectKind::DataPoint);
        for (_, d) in self.objects().data_points.iter().filter(|(_, d)| d.plant == a.plant && d.aggregate == tag) {
            for (c, v) in cols.iter().zip(self.cells_of(ObjectRef::DataPoint(d), &cols)) {
                put(format!("point.{}.{}", d.code(), c.key), v);
            }
        }
        Ok(out)
    }

    /// The parts `typical` draws for `aggregate` with these options, filled from the model. An option that is not
    /// allowed is refused. The typical must be one the aggregate's type is bound to, or not bound at all.
    pub fn fill_typical(&self, cat: &dyn EngineeringCatalog, typical: &Typical, aggregate: ObjectId, options: &BTreeMap<String, String>) -> Result<Filled, String> {
        let Some(ObjectRef::Aggregate(a)) = self.get(aggregate) else { return Err(format!("{} ist kein Aggregat.", aggregate.code())) };
        if let Some(pin) = &a.interface {
            if !pin.matches_typical(typical, &a.aggregate_type) {
                return Err(format!("{}: Gebundene Bausteinversion oder Variante fehlt.", a.tag()));
            }
        }
        if !typical.binds.is_empty() && !typical.binds.iter().any(|b| b.aggregate_type == a.aggregate_type) {
            return Err(format!("Der Baustein «{}» ist nicht für {} gedacht.", typical.name, if a.aggregate_type.is_empty() { a.tag() } else { a.aggregate_type.clone() }));
        }
        let parts = typical.parts_for(options)?;
        let mut values = self.typical_values(cat, aggregate)?;
        for o in &typical.options {
            let v = typical.option_value(&o.key, options);
            if !v.is_empty() {
                values.insert(format!("option.{}", o.key), v);
            }
        }
        let mut unfilled = Vec::new();
        let mut fill = |part: &str, field: &str, text: &str| -> Option<String> {
            let mut out = text.to_string();
            let mut ok = true;
            for name in placeholders(text) {
                match values.get(&name) {
                    Some(v) => out = out.replace(&format!("{{{name}}}"), v),
                    None => {
                        ok = false;
                        let why = if name.split('.').next().is_some_and(|s| ["aggregate", "plant", "param", "article", "point", "option"].contains(&s)) {
                            format!("«{name}» ist beim Aggregat nicht ausgefüllt.")
                        } else {
                            format!("«{name}» gibt es nicht im Anlagenmodell.")
                        };
                        unfilled.push(Unfilled { part: part.into(), field: field.into(), placeholder: name, why });
                    }
                }
            }
            ok.then_some(out)
        };
        let mut filled = Vec::new();
        for p in parts {
            let texts = p.texts.iter().filter_map(|(f, t)| fill(&p.key, &format!("texts.{f}"), t).map(|v| (f.clone(), v))).collect();
            filled.push(FilledPart {
                key: p.key.clone(),
                what: p.what.clone(),
                texts,
                article: fill(&p.key, "article", &p.article).unwrap_or_default(),
                signal: fill(&p.key, "signal", &p.signal).unwrap_or_default(),
                channel: p.channel,
            });
        }
        Ok(Filled { typical: typical.meta.id.clone(), aggregate, parts: filled, unfilled })
    }
}

/// A text of a drawing with what the model could say in it.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Proposal {
    /// key of the text in the drawing
    pub key: String,
    /// the text with the placeholders in it
    pub template: String,
    /// the placeholders it uses
    pub names: Vec<String>,
}

fn rank(name: &str) -> u8 {
    match name {
        "aggregate.tag" => 0,
        "aggregate.name" => 1,
        n if n.starts_with("param.") => 2,
        "aggregate.article" => 3,
        n if n.starts_with("article.") => 4,
        n if n.starts_with("point.") => 5,
        n if n.starts_with("aggregate.") => 6,
        n if n.starts_with("plant.") => 7,
        _ => 8,
    }
}

/// Whether `value` stands in `text` as a word of its own at byte `at`.
fn is_word_at(text: &str, at: usize, value: &str) -> bool {
    let before = text[..at].chars().next_back();
    let after = text[at + value.len()..].chars().next();
    !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
}

/// Which texts of a hand-drawn group say what the model knows about the aggregate it was drawn for: the tag, the name, the
/// power, the article, a command address. The longest value is looked for first, so a name is not cut by a shorter value
/// inside it; a value several names have goes to the most specific one. Texts that say nothing of the model are not listed.
pub fn propose(values: &BTreeMap<String, String>, texts: &[(String, String)]) -> Vec<Proposal> {
    let mut by_value: BTreeMap<&str, &str> = BTreeMap::new();
    for (name, value) in values {
        let v = value.trim();
        if v.chars().count() < 2 || (v.len() < 3 && v.chars().all(|c| c.is_ascii_digit())) {
            continue;
        }
        match by_value.get(v) {
            Some(old) if rank(old) <= rank(name) => {}
            _ => {
                by_value.insert(v, name);
            }
        }
    }
    let mut candidates: Vec<(&str, &str)> = by_value.into_iter().collect();
    candidates.sort_by(|a, b| b.0.chars().count().cmp(&a.0.chars().count()).then(rank(a.1).cmp(&rank(b.1))).then(a.1.cmp(b.1)));
    let mut out = Vec::new();
    for (key, text) in texts {
        let mut now = text.clone();
        let mut names: Vec<String> = Vec::new();
        for (value, name) in &candidates {
            let mut from = 0;
            while let Some(i) = now[from..].find(value).map(|i| i + from) {
                let inside = now[..i].rfind('{').is_some_and(|o| !now[o..i].contains('}'));
                if !inside && is_word_at(&now, i, value) {
                    now.replace_range(i..i + value.len(), &format!("{{{name}}}"));
                    from = i + name.len() + 2;
                    if !names.iter().any(|n| n == name) {
                        names.push(name.to_string());
                    }
                } else {
                    from = i + value.len();
                }
            }
        }
        if now != *text {
            out.push(Proposal { key: key.clone(), template: now, names });
        }
    }
    out
}

/// How one aggregate is drawn.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Covered {
    pub aggregate: ObjectId,
    /// `H12.PU001`
    pub tag: String,
    pub aggregate_type: String,
    /// `wired` or `bus`
    pub connection: String,
    /// id of the typical that draws it; none: drawn by hand
    pub typical: Option<String>,
}

impl Project {
    /// For every aggregate the typical that draws it, or none. A typical is bound by aggregate type and variant; a variant
    /// that names the connection (`wired`, `bus`) fits only aggregates connected that way, one without variant fits all
    /// of its type, and the one that names the connection is preferred.
    pub fn typical_coverage(&self, typicals: &[kxcatalog::Typical]) -> Vec<Covered> {
        let mut out = Vec::new();
        for (id, a) in self.objects().aggregates.iter() {
            let connection = match a.connection {
                crate::Connection::Bus => "bus",
                _ => "wired",
            };
            let fits = |t: &&kxcatalog::Typical, exact: bool| t.binds.iter().any(|b| b.aggregate_type == a.aggregate_type && if exact { b.variant == connection } else { b.variant.is_empty() });
            let typical = match &a.interface {
                Some(pin) => typicals.iter().find(|t| pin.matches_typical(t, &a.aggregate_type)),
                None => typicals.iter().find(|t| fits(t, true)).or_else(|| typicals.iter().find(|t| fits(t, false))),
            }
            .map(|t| t.meta.id.clone());
            out.push(Covered { aggregate: ObjectId::Aggregate(id), tag: self.cell_name(ObjectId::Aggregate(id)), aggregate_type: a.aggregate_type.clone(), connection: connection.into(), typical });
        }
        out
    }
}
