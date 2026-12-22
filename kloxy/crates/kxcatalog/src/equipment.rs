//! Released interfaces are copied into the project. Catalogue edits cannot reinterpret a pin.
pub mod evidence;
use crate::{Catalog, PipeEnd, Status, TypeAggregate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Pump,
    Valve,
    Fan,
    Damper,
    Sensor,
    RoomDevice,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Interface {
    pub role: Role,
    pub type_version: u32,
    pub typical: String,
    pub typical_version: u32,
    pub variant: String,
    pub article_version: u32,
    pub example: String,
    pub reviewed_by: String,
    pub pins: BTreeMap<String, String>,
    #[serde(default)]
    pub ports: Vec<Port>,
    #[serde(default)]
    pub ranges: BTreeMap<String, Range>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Port {
    pub part: String,
    pub port: usize,
    pub medium: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Range {
    pub unit: String,
    pub min: f64,
    pub max: f64,
}
impl Range {
    pub fn contains(&self, value: f64, unit: &str) -> bool {
        self.unit == unit && !unit.trim().is_empty() && self.min.is_finite() && self.max.is_finite() && (self.min..=self.max).contains(&value)
    }
}
impl Interface {
    pub fn matches_typical(&self, t: &crate::Typical, ty: &str) -> bool {
        t.meta.id == self.typical && t.meta.version == self.typical_version && t.meta.status == Status::Released && t.binds.iter().any(|b| b.aggregate_type == ty && b.variant == self.variant)
    }
}
impl Catalog {
    pub fn check_interface(&self, a: &TypeAggregate, i: &Interface) -> Result<(), String> {
        let released = |m: &crate::Meta, v| m.status == Status::Released && v > 0 && m.version == v;
        let ty = self.aggregate_type(&a.aggregate_type).filter(|t| released(&t.meta, i.type_version)).ok_or("Typversion nicht freigegeben")?;
        let t = self.typicals.iter().find(|t| t.meta.id == i.typical && released(&t.meta, i.typical_version)).ok_or("Bausteinversion fehlt")?;
        if !i.matches_typical(t, &a.aggregate_type) {
            return Err("Variante passt nicht zum Typ".into());
        }
        if i.example.trim().is_empty() || i.reviewed_by.trim().is_empty() {
            return Err("Geprüftes Beispiel fehlt".into());
        }
        if i.pins.values().collect::<std::collections::BTreeSet<_>>().len() != i.pins.len() {
            return Err("Pin mehrfach zugeordnet".into());
        }
        if i.pins.is_empty() || ty.datapoints.iter().any(|d| d.required && !i.pins.contains_key(&d.key)) {
            return Err("Pflichtpunkte und Pins prüfen".into());
        }
        for article in std::iter::once(&a.article).chain(Some(&a.bus_article).filter(|s| !s.is_empty())) {
            let mut products = self
                .products
                .iter()
                .filter(|p| (&p.article_no == article || &p.meta.id == article) && !article.is_empty() && p.aggregate_type == a.aggregate_type && released(&p.meta, i.article_version));
            let p = products.next().ok_or("Artikelversion passt nicht")?;
            if products.next().is_some() {
                return Err("Artikelversion mehrdeutig".into());
            }
            for (key, pin) in &i.pins {
                if key.trim().is_empty() || pin.trim().is_empty() || !ty.datapoints.iter().any(|d| d.key == *key) || !p.connection.as_ref().is_some_and(|c| c.terminals.iter().any(|x| x.name == *pin))
                {
                    return Err(format!("Punkt {key} oder Pin {pin} fehlt"));
                }
            }
        }
        for port in &i.ports {
            let matches = |end: &PipeEnd| matches!(end,PipeEnd::Port{part,port:n} if part==&port.part && *n==port.port);
            if port.medium.trim().is_empty() || !t.parts.iter().any(|p| p.key == port.part) || !t.pipes.iter().any(|p| p.medium == port.medium && (matches(&p.from) || matches(&p.to))) {
                return Err(format!("Medienanschluss {} fehlt", port.part));
            }
        }
        for (key, r) in &i.ranges {
            if !ty.params.iter().any(|p| p.key == *key && r.contains(r.min, &p.unit)) {
                return Err(format!("Bereich oder Einheit für {key} ungültig"));
            }
        }
        if matches!(i.role, Role::Pump | Role::Fan) && !i.ranges.contains_key("power_kw") {
            return Err("Leistungsbereich fehlt".into());
        }
        Ok(())
    }
}
