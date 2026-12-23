//! Provisional facts live in the project until a planner explicitly binds them.
mod changes;
mod coverage;
mod decisions;
mod impact;
pub mod rooms;
pub mod selection;
use crate::{Delta, EditError, ObjectId, Project, SpaceKind};
pub use changes::{Action, Authority, Choice, Request};
pub use impact::{Change, Impact, Preview, Question, Readiness, Snapshot, Target};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Plant,
    Pump,
    Valve,
    Fan,
    Damper,
    Sensor,
    RoomDevice,
    RoomType,
    Room,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Property {
    Communication,
    Power,
    Actuation,
    Medium,
    Heating,
    Cooling,
    Ventilation,
    Shading,
    Sensor,
    Actuator,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Flag(bool),
    Number(f64),
    Text(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Open,
    Proposed,
    Default,
    Derived,
    Confirmed,
    Conflict,
    Excluded,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub document: String,
    pub version: String,
    pub location: String,
    pub author: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub value: Option<Value>,
    #[serde(default)]
    pub unit: String,
    pub source: Source,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    #[serde(default)]
    pub prior: Option<Status>,
    pub status: Status,
    pub selected: Evidence,
    /// Matching citations at the time of import, retained across later edits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corroborations: Vec<Evidence>,
    #[serde(default)]
    pub alternatives: Vec<Evidence>,
    #[serde(default)]
    pub reviewed_by: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub deferred: bool,
    #[serde(default)]
    pub rejected: Vec<Evidence>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub kind: Kind,
    pub name: String,
    pub parent: Option<String>,
    pub quantity: Option<u32>,
    pub binding: Option<ObjectId>,
    pub zones: BTreeSet<ObjectId>,
    pub served_by: BTreeSet<String>,
    pub fields: BTreeMap<Property, Decision>,
    pub origin: Source,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Planning {
    pub(crate) items: BTreeMap<String, Item>,
}

pub(crate) type Changes = BTreeMap<String, (Option<Item>, Option<Item>)>;
impl Project {
    pub fn planning(&self) -> &Planning {
        &self.planning
    }

    pub(crate) fn adopt_planning(&mut self, own: &Project) -> Result<Delta, EditError> {
        let mut merged = self.planning.clone();
        for (key, item) in &own.planning.items {
            if item.binding.is_some() || !item.zones.is_empty() || merged.items.get(key).is_some_and(|v| v != item) {
                return Err(EditError::Broken(format!("{key}: Zuordnung der Planung vor dem Verknüpfen prüfen.")));
            }
            merged.items.insert(key.clone(), item.clone());
        }
        merged.validate(self).map_err(EditError::Broken)?;
        Ok(self.replace_planning(merged))
    }
    fn replace_planning(&mut self, next: Planning) -> Delta {
        if next == self.planning {
            return Delta::default();
        }
        let prior = std::mem::replace(&mut self.planning, next);
        let mut planning = Changes::new();
        for (id, new) in &self.planning.items {
            if !prior.items.contains_key(id) {
                planning.insert(id.clone(), (None, Some(new.clone())));
            }
        }
        for (id, old) in prior.items {
            let new = self.planning.items.get(&id);
            if new != Some(&old) {
                planning.insert(id, (Some(old), new.cloned()));
            }
        }
        Delta { planning, ..Delta::default() }
    }
}

impl Planning {
    pub fn empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn items(&self) -> &BTreeMap<String, Item> {
        &self.items
    }
    pub fn effective(&self, id: &str, key: Property) -> Option<(&str, &Decision)> {
        let (local, item) = self.items.get_key_value(id)?;
        if let Some(value) = item.fields.get(&key) {
            return Some((local, value));
        }
        if item.kind != Kind::Room {
            return None;
        }
        let (base, template) = self.items.get_key_value(item.parent.as_ref()?)?;
        Some((base, template.fields.get(&key)?))
    }
    pub(crate) fn validate(&self, p: &Project) -> Result<(), String> {
        let mut bound = BTreeSet::new();
        for (id, item) in &self.items {
            if id.trim() != id || id.is_empty() || id.len() > 96 || id.chars().any(char::is_control) || item.name.trim().is_empty() {
                return Err(format!("{id}: Kennung oder Name fehlt."));
            }
            item.origin.validate()?;
            let parent = item.parent.as_ref().and_then(|s| self.items.get(s));
            let expected = match item.kind {
                Kind::Room => Some(Kind::RoomType),
                Kind::Pump | Kind::Valve | Kind::Fan | Kind::Damper | Kind::Sensor | Kind::RoomDevice => Some(Kind::Plant),
                _ => None,
            };
            if parent.map(|v| v.kind) != expected || item.parent.is_some() != expected.is_some() {
                return Err(format!("{id}: Ungültige übergeordnete Planung."));
            }
            if (item.kind == Kind::RoomType) != item.quantity.is_some() {
                return Err(format!("{id}: Anzahl beim Raumtyp angeben."));
            }
            if let Some(obj) = item.binding {
                let valid = match (obj, item.kind) {
                    (ObjectId::Space(s), Kind::Room) => p.objects().spaces.get(s).is_some_and(|r| r.kind == SpaceKind::Room),
                    (ObjectId::Plant(s), Kind::Plant) => p.objects().plants.get(s).is_some(),
                    (ObjectId::Aggregate(a), Kind::Pump | Kind::Valve | Kind::Fan | Kind::Damper | Kind::Sensor | Kind::RoomDevice) => {
                        p.objects().aggregates.get(a).is_some_and(|a| parent.and_then(|v| v.binding) == Some(ObjectId::Plant(a.plant)))
                    }
                    _ => false,
                };
                if !valid || !bound.insert(obj) {
                    return Err(format!("{id}: Zuordnung {} fehlt oder ist doppelt.", obj.code()));
                }
            }
            if item.zones.iter().any(|z| !matches!(z,ObjectId::Space(s) if p.objects().spaces.get(*s).is_some_and(|x|x.kind==SpaceKind::Zone)))
                || item.served_by.iter().any(|id| self.items.get(id).is_none_or(|v| v.kind != Kind::Plant))
            {
                return Err(format!("{id}: Zone oder versorgende Anlage fehlt."));
            }
            for (&key, d) in &item.fields {
                d.validate(item.kind, key).map_err(|e| format!("{id} · {key:?}: {e}"))?;
            }
        }
        Ok(())
    }
}

mod requirements;
pub use requirements::PlanningContext;
