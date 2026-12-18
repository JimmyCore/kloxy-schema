//! Plan key changes against a candidate project before the open drawing or project file is touched.
//! The PLC remains the owner of assignments. A channel here is only a scoped observation.
use crate::{DataPoint, Id, ObjectId, Project, Schematic};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Channel {
    pub station: u32,
    pub slot: u16,
    pub channel: String,
}
pub type Bindings = BTreeMap<String, Vec<Channel>>;

#[derive(Debug, PartialEq, Eq)]
pub enum Finding {
    Outside(ObjectId),
    Ambiguous(String),
    Occupied(String),
    SignalChanged(String),
}
impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Outside(id) => write!(f, "{} gehört zu einem anderen Schema.", id.code()),
            Self::Ambiguous(key) => write!(f, "{key} ist nicht eindeutig."),
            Self::Occupied(key) => write!(f, "{key} ist bereits einem Kanal zugeordnet."),
            Self::SignalChanged(key) => write!(f, "{key} · zuerst den Kanal lösen, bevor sich Signal oder E/A-Klasse ändern."),
        }
    }
}

/// Stable identity and external key are checked together, including after a rename.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct State {
    pub point: DataPoint,
    pub key: String,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Change {
    pub id: ObjectId,
    pub old: Option<String>,
    pub next: Option<State>,
    pub channel: Option<Channel>,
}

pub struct Request<'a> {
    pub schematic: Option<Id<Schematic>>,
    pub before: &'a Project,
    pub candidate: &'a Project,
    pub bindings: &'a Bindings,
}

impl Project {
    /// Resolve an external code only within the open schematic. Never pick the first of several matches.
    pub fn point_plant(&self, code: &str, schematic: Option<Id<Schematic>>) -> Result<Option<Id<crate::Plant>>, Finding> {
        let code = code.trim().trim_start_matches('=').trim();
        if code.is_empty() {
            return Ok(None);
        }
        let mut matching = self.plants_of(schematic).filter(|(_, p)| p.code.trim().eq_ignore_ascii_case(code));
        let first = matching.next().map(|(id, _)| id);
        if matching.next().is_some() {
            return Err(Finding::Ambiguous(code.to_owned()));
        }
        Ok(first)
    }

    pub fn point_state(&self, id: Id<DataPoint>) -> Option<State> {
        let t = self.objects();
        let point = t.data_points.get(id)?;
        Some(State { point: point.clone(), key: point.key(&t.plants.get(point.plant)?.code) })
    }

    pub fn next_point_number_except(&self, d: &DataPoint, except: Option<ObjectId>) -> u32 {
        self.objects()
            .data_points
            .iter()
            .filter(|(id, x)| Some(ObjectId::from(*id)) != except && x.plant == d.plant && x.aggregate.trim() == d.aggregate.trim() && x.function == d.function)
            .map(|(_, x)| x.number)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
    }
}

impl Request<'_> {
    pub fn plan(&self) -> Result<Vec<Change>, Finding> {
        let before = self.before.objects();
        let after = self.candidate.objects();
        let mut renamed = BTreeMap::new();
        for (id, old) in before.aggregates.iter() {
            let Some(new) = after.aggregates.get(id) else { continue };
            if old.tag() == new.tag() && old.plant == new.plant {
                continue;
            }
            let key = (old.plant, old.tag());
            if renamed.insert(key.clone(), new).is_some() {
                return Err(Finding::Ambiguous(key.1));
            }
        }
        let ids: BTreeSet<_> = before.data_points.iter().chain(after.data_points.iter()).map(|(id, _)| id).collect();
        let mut occupied = BTreeSet::new();
        let mut collisions = BTreeSet::new();
        let mut changes = Vec::new();
        for id in ids {
            let prior = self.before.point_state(id);
            let mut next = self.candidate.point_state(id);
            if let (Some(old), Some(new)) = (&prior, &mut next) {
                let point = &mut new.point;
                if point.aggregate == old.point.aggregate && point.plant == old.point.plant {
                    if let Some(a) = renamed.get(&(point.plant, point.aggregate.trim().to_owned())) {
                        point.aggregate = a.tag();
                        point.plant = a.plant;
                        new.key = point.key(&after.plants.get(a.plant).ok_or(Finding::Outside(id.into()))?.code);
                    }
                }
            }
            let local = |project: &Project, state: &State| project.objects().plants.get(state.point.plant).is_some_and(|p| p.belongs_to(self.schematic));
            let visible = next.as_ref().is_none_or(|n| local(self.candidate, n));
            if let Some(n) = next.as_ref().filter(|_| visible) {
                if !occupied.insert(n.key.clone()) {
                    collisions.insert(n.key.clone());
                }
            }
            if prior == next {
                continue;
            }
            if !visible || prior.as_ref().is_some_and(|o| !local(self.before, o)) {
                return Err(Finding::Outside(id.into()));
            }
            for (project, state) in [(self.before, prior.as_ref()), (self.candidate, next.as_ref())] {
                if let Some(s) = state {
                    let plant = project.objects().plants.get(s.point.plant).ok_or(Finding::Outside(id.into()))?;
                    if project.point_plant(&plant.code, self.schematic)? != Some(s.point.plant) {
                        return Err(Finding::Outside(id.into()));
                    }
                }
            }
            let old = prior.as_ref().map(|o| o.key.clone());
            let bindings = old.as_ref().and_then(|k| self.bindings.get(k)).map(Vec::as_slice).unwrap_or_default();
            let channel = match bindings {
                [] => None,
                [one] => Some(one.clone()),
                _ => return Err(Finding::Ambiguous(old.unwrap_or_default())),
            };
            if let Some(n) = &next {
                if old.as_ref() != Some(&n.key) && self.bindings.contains_key(&n.key) {
                    return Err(Finding::Occupied(n.key.clone()));
                }
                if channel.is_some() && prior.as_ref().is_some_and(|o| o.point.io.class() != n.point.io.class() || o.point.signal != n.point.signal) {
                    return Err(Finding::SignalChanged(n.key.clone()));
                }
            }
            changes.push(Change { id: id.into(), old, next, channel });
        }
        for change in &changes {
            if let Some(n) = &change.next {
                if collisions.contains(&n.key) {
                    return Err(Finding::Ambiguous(n.key.clone()));
                }
            }
        }
        Ok(changes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Edit, Object, Plant, PointFunction};
    #[test]
    fn arc_h01_typed_plan_does_not_mutate_and_refuses_ambiguous_channel() {
        let mut p = Project::new();
        let Some(ObjectId::Plant(plant)) = p.apply(&Edit::Add(Object::Plant(Plant { code: "H01".into(), ..Default::default() }))).unwrap().new else { panic!() };
        let mut candidate = p.clone();
        let d = DataPoint { plant, aggregate: "PU001".into(), function: PointFunction::Alarm, number: 1, ..Default::default() };
        let id = candidate.apply(&Edit::Add(Object::DataPoint(d))).unwrap().new.unwrap();
        let empty = Bindings::new();
        let added = Request { before: &p, candidate: &candidate, schematic: None, bindings: &empty }.plan().unwrap();
        assert_eq!(added[0].id, id);
        assert_eq!(added[0].next.as_ref().unwrap().key, "H01.PU001.A01");
        assert!(p.get(id).is_none());
        let channel = Channel { station: 1, slot: 0, channel: "E2".into() };
        let occupied = Bindings::from([("H01.PU001.A01".into(), vec![channel.clone()])]);
        assert!(matches!(Request { before: &p, candidate: &candidate, schematic: None, bindings: &occupied }.plan(), Err(Finding::Occupied(_))));
        let bound = Bindings::from([("H01.PU001.A01".into(), vec![channel.clone(), channel])]);
        assert!(matches!(Request { before: &candidate, candidate: &p, schematic: None, bindings: &bound }.plan(), Err(Finding::Ambiguous(_))));
    }
}
