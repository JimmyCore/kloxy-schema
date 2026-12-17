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
use kxcatalog::{Catalog, Channel, PartKind, Typical};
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
    pub fn typical_values(&self, cat: &Catalog, aggregate: ObjectId) -> Result<BTreeMap<String, String>, String> {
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
    pub fn fill_typical(&self, cat: &Catalog, typical: &Typical, aggregate: ObjectId, options: &BTreeMap<String, String>) -> Result<Filled, String> {
        let Some(ObjectRef::Aggregate(a)) = self.get(aggregate) else { return Err(format!("{} ist kein Aggregat.", aggregate.code())) };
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
