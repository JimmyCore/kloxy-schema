//! Plant types: what a plant of one kind (a mixed heating circuit, an air handling unit) consists of. The aggregates
//! it has, the options a planner chooses when the plant is made, and how an option sets a parameter or the connection
//! of an aggregate. Making a plant from a type gives its aggregates; their data points follow from the aggregate types.

use crate::model::{Condition, Entry, Meta, ParamDef};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One kind of aggregate in a plant type, once or several times.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TypeAggregate {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<Box<crate::equipment::Interface>>,
    /// AKS code of the aggregate (`PU`)
    pub code: String,
    /// name of the aggregate in the plant (`Umwälzpumpe`); empty: the name of the aggregate type
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// id of the aggregate type in the catalog
    pub aggregate_type: String,
    /// how many of them the plant has
    #[serde(default = "one")]
    pub count: u32,
    /// parameter values of the aggregate type, set for this aggregate
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, String>,
    /// parameter of the aggregate type → option of the plant type that gives its value
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub from_options: BTreeMap<String, String>,
    /// article number of the aggregate; empty: the planner chooses it
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub article: String,
    /// article number when the aggregate is on a bus (the pump with the Modbus interface); empty: `article`
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bus_article: String,
    /// the option whose value (`wired`, `bus`) says how the aggregate reaches the station; none: wired
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_option: Option<String>,
    /// the aggregate is there only when the option has one of the values
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Condition>,
}

fn one() -> u32 {
    1
}

/// A plant type of the company.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlantType {
    #[serde(flatten)]
    pub meta: Meta,
    pub name: String,
    /// trades it is offered for: `H`, `L`, `K` …
    #[serde(default)]
    pub trades: Vec<String>,
    /// the options of the plant (connection of the pump, with or without mixer)
    #[serde(default)]
    pub options: Vec<ParamDef>,
    #[serde(default)]
    pub aggregates: Vec<TypeAggregate>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl Entry for PlantType {
    fn meta(&self) -> &Meta {
        &self.meta
    }
    fn meta_mut(&mut self) -> &mut Meta {
        &mut self.meta
    }
}

/// An aggregate a plant of this type gets, with its number in the plant.
#[derive(Clone, Debug, PartialEq)]
pub struct PlannedAggregate {
    pub interface: Option<Box<crate::equipment::Interface>>,
    pub code: String,
    /// running number within the code, as written (`001`)
    pub number: String,
    pub name: String,
    pub aggregate_type: String,
    pub article: String,
    pub params: BTreeMap<String, String>,
    /// `wired` or `bus`
    pub connection: String,
}

impl PlantType {
    /// The value of an option: the one given, else its default, else empty.
    pub fn option_value(&self, key: &str, given: &BTreeMap<String, String>) -> String {
        given.get(key).cloned().or_else(|| self.options.iter().find(|o| o.key == key).and_then(|o| o.default.clone())).unwrap_or_default()
    }

    /// The aggregates of a plant with these options, in the order of the type, numbered per code from 001. An option
    /// that is not allowed is refused with what it may be.
    pub fn plan(&self, given: &BTreeMap<String, String>) -> Result<Vec<PlannedAggregate>, String> {
        for (k, v) in given {
            let Some(o) = self.options.iter().find(|o| &o.key == k) else { return Err(format!("«{k}» ist keine Option von {}.", self.name)) };
            if !o.choices.is_empty() && !o.choices.contains(v) {
                return Err(format!("«{v}» ist bei «{}» nicht möglich: {}.", o.label, o.choices.join(", ")));
            }
        }
        let mut out: Vec<PlannedAggregate> = Vec::new();
        let mut numbers: BTreeMap<&str, u32> = BTreeMap::new();
        for a in &self.aggregates {
            if let Some(c) = &a.when {
                if !c.equals.contains(&self.option_value(&c.param, given)) {
                    continue;
                }
            }
            let mut params = a.params.clone();
            for (param, option) in &a.from_options {
                let v = self.option_value(option, given);
                if !v.is_empty() {
                    params.insert(param.clone(), v);
                }
            }
            let connection = match a.connection_option.as_deref().map(|o| self.option_value(o, given)) {
                Some(v) if v == "bus" => "bus",
                _ => "wired",
            };
            for _ in 0..a.count.max(1) {
                let n = numbers.entry(a.code.as_str()).or_default();
                *n += 1;
                out.push(PlannedAggregate {
                    interface: a.interface.clone(),
                    code: a.code.clone(),
                    number: format!("{:03}", *n),
                    name: a.name.clone(),
                    aggregate_type: a.aggregate_type.clone(),
                    article: if connection == "bus" && !a.bus_article.is_empty() { a.bus_article.clone() } else { a.article.clone() },
                    params: params.clone(),
                    connection: connection.into(),
                });
            }
        }
        Ok(out)
    }
}
