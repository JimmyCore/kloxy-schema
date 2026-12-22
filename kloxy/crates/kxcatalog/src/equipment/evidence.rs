//! Manufacturer observations are distinct from project choices and from a graphic's pins.
use crate::{ConnRole, Current, Product};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub maker: String,
    pub series: String,
    pub order: String,
    pub market: String,
    pub revision: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Contact {
    Lead,
    Terminal,
    Pin,
    Port,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "field", rename_all = "snake_case", deny_unknown_fields)]
pub enum Fact {
    Supply {
        millivolts: u32,
        current: Current,
    },
    Protocol {
        name: String,
    },
    Endpoint {
        kind: Contact,
        name: String,
        role: ConnRole,
        function: String,
    },
    /// Exact device-side signal code, independent of a controller's supported spans.
    Signal {
        function: String,
        code: String,
    },
    Scaling {
        function: String,
        low: i64,
        high: i64,
        unit: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub variant: Variant,
    pub source: String,
    pub page: u32,
    pub fact: Fact,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    observation: Observation,
    reviewer: Option<String>,
}

impl Record {
    pub fn observation(&self) -> &Observation {
        &self.observation
    }
    pub fn reviewer(&self) -> Option<&str> {
        self.reviewer.as_deref()
    }
}

fn valid(s: &str) -> bool {
    !s.is_empty() && s.trim() == s && s.len() <= 1024 && !s.chars().any(char::is_control)
}

impl Fact {
    fn valid(&self) -> bool {
        match self {
            Self::Supply { millivolts, .. } => *millivolts > 0,
            Self::Protocol { name } => valid(name),
            Self::Endpoint { name, function, .. } => valid(name) && valid(function),
            Self::Signal { function, code } => valid(function) && valid(code),
            Self::Scaling { function, low, high, unit } => valid(function) && low != high && valid(unit),
        }
    }

    fn same_field(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Supply { .. }, Self::Supply { .. }) | (Self::Protocol { .. }, Self::Protocol { .. }) => true,
            (Self::Endpoint { kind: a, name: x, .. }, Self::Endpoint { kind: b, name: y, .. }) => a == b && x == y,
            (Self::Signal { function: x, .. }, Self::Signal { function: y, .. }) | (Self::Scaling { function: x, .. }, Self::Scaling { function: y, .. }) => x == y,
            _ => false,
        }
    }
}

impl Observation {
    pub(crate) fn validate(&self, product: &Product) -> Result<(), String> {
        let v = &self.variant;
        if ![&v.maker, &v.series, &v.order, &v.market, &v.revision, &self.source].iter().all(|s| valid(s)) || self.page == 0 || !self.fact.valid() {
            return Err("Unvollständiger Produktbeleg.".into());
        }
        if !v.maker.eq_ignore_ascii_case(product.maker.trim()) || !v.order.eq_ignore_ascii_case(product.order_number.trim()) {
            return Err("Hersteller oder Bestellnummer weicht vom Beleg ab.".into());
        }
        Ok(())
    }
}

impl Product {
    /// Import cannot approve. Validate the entire batch before changing this draft.
    pub fn observe(&mut self, batch: Vec<Observation>) -> Result<usize, String> {
        for item in &batch {
            item.validate(self)?;
        }
        let before = self.evidence.len();
        for observation in batch {
            if !self.evidence.iter().any(|e| e.observation == observation) {
                self.evidence.push(Record { observation, reviewer: None });
            }
        }
        Ok(self.evidence.len() - before)
    }

    /// Review the exact value and location shown by the host, never a mutable row number.
    pub fn review_observation(&mut self, item: &Observation, reviewer: &str) -> Result<(), String> {
        item.validate(self)?;
        if !valid(reviewer) {
            return Err("Prüfer fehlt.".into());
        }
        let row = self.evidence.iter_mut().find(|e| &e.observation == item).ok_or("Produktbeleg wurde geändert.")?;
        if row.reviewer.is_some() {
            return Err("Beleg bereits geprüft.".into());
        }
        row.reviewer = Some(reviewer.into());
        Ok(())
    }

    /// Conflicting sources block the field even when one was already reviewed.
    /// A different revision never contributes a missing value.
    pub fn verified_facts(&self, variant: &Variant) -> Result<Vec<&Fact>, String> {
        let mut facts: Vec<&Fact> = Vec::new();
        let mut pending = false;
        for row in self.evidence.iter().filter(|r| &r.observation.variant == variant) {
            row.observation.validate(self)?;
            let next = &row.observation.fact;
            if facts.iter().any(|f| f.same_field(next) && *f != next) {
                return Err("Widersprüchliche Produktbelege.".into());
            }
            if !facts.contains(&next) {
                facts.push(next);
            }
            pending |= !row.reviewer.as_deref().is_some_and(valid);
        }
        if facts.is_empty() {
            return Err("Variantenbeleg fehlt.".into());
        }
        if pending {
            return Err("Produktbeleg noch nicht geprüft.".into());
        }
        Ok(facts)
    }
}
