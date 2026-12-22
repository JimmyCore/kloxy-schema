use super::*;
use crate::{Aggregate, Id, Plant};
use kxcatalog::{repository::EngineeringCatalog, Channel};

impl Item {
    pub(super) fn configure(&self, a: &mut Aggregate, cat: &dyn EngineeringCatalog) -> Result<(), String> {
        let ty = cat.aggregate_type(&a.aggregate_type).ok_or("Aggregattyp fehlt.")?;
        if !self.role_matches(a) {
            return Err(format!("{}: Geräteprofil passt nicht.", a.tag()));
        }
        let (key, value) = match self.kind {
            Kind::Pump | Kind::Fan => {
                let Some(n) = self.fields[&Property::Power].selected.power_kw() else { return Err("Leistung fehlt.".into()) };
                if a.interface.as_ref().is_some_and(|i| !i.ranges.get("power_kw").is_some_and(|r| r.contains(n, "kW"))) {
                    return Err("Leistung ausserhalb des Geräteprofils.".into());
                }
                if !ty.params.iter().any(|p| p.key == "power_kw") {
                    return Err("Leistung im Katalog nicht unterstützt.".into());
                }
                ("power_kw", n.to_string())
            }
            Kind::Sensor | Kind::RoomDevice => return Ok(()),
            Kind::Valve | Kind::Damper => {
                let Some(Value::Text(signal)) = &self.fields[&Property::Actuation].selected.value else { return Err("Stellsignal fehlt.".into()) };
                let signal = super::decisions::actuation_code(signal);
                let declared = ty.params.iter().find(|p| p.key == "actuation");
                let allowed = declared.is_some_and(|p| p.choices.iter().any(|v| v == signal));
                let compatible = if matches!(signal, "2-10V" | "0-10V") {
                    let mut params = a.params.clone();
                    params.insert("actuation".into(), signal.into());
                    (declared.is_none() || allowed) && ty.expected_points(&params).iter().any(|p| p.template.signal == signal && p.template.channel == Channel::Ao)
                } else {
                    allowed || ty.expected_points(&a.params).iter().any(|p| p.template.signal == signal && matches!(p.template.channel, Channel::Ao | Channel::Do))
                };
                if !compatible {
                    return Err("Stellsignal im Katalog nicht belegt.".into());
                }
                ("actuation", signal.to_owned())
            }
            _ => return Err(format!("{}: Geräteart nicht unterstützt.", a.tag())),
        };
        if a.params.get(key).is_some_and(|v| v != &value) {
            return Err(format!("{}: Vorgabe für {key} widerspricht der Planung.", a.tag()));
        }
        a.params.insert(key.into(), value);
        Ok(())
    }
}

/// Planning evidence for the selected plant. Unresolved fields remain visible to readers.
#[derive(Serialize)]
pub struct PlanningContext<'a> {
    pub facts: BTreeMap<&'a str, &'a Item>,
    pub questions: Vec<Question>,
    pub revision: Option<String>,
    pub blocked: Option<String>,
}

impl Project {
    pub fn planning_context(&self, plant: Id<Plant>, equipment: Option<ObjectId>) -> Option<PlanningContext<'_>> {
        let items = self.planning.items();
        let (key, root) = items.iter().find(|(_, x)| x.binding == Some(ObjectId::Plant(plant)))?;
        let mut facts = BTreeMap::from([(key.as_str(), root)]);
        let types: BTreeSet<_> = items.iter().filter(|(_, x)| x.kind == Kind::RoomType && x.served_by.contains(key)).map(|(id, _)| id).collect();
        for (id, x) in items {
            let device = x.parent.as_ref() == Some(key) && equipment.is_none_or(|e| x.binding == Some(e));
            let room = equipment.is_none() && (x.served_by.contains(key) || x.parent.as_ref().is_some_and(|p| types.contains(p)));
            if device || room {
                facts.insert(id.as_str(), x);
                if let Some(p) = &x.parent {
                    facts.insert(p.as_str(), &items[p]);
                }
            }
        }
        let mut questions = self.planning_readiness(Target::Electrical, |id| facts.contains_key(id), &mut BTreeMap::new(), &mut BTreeMap::new()).questions;
        for q in &mut questions {
            q.affected.retain(|id| facts.contains_key(id.as_str()));
        }
        let (revision, blocked) = match self.requirement_revision(plant) {
            Ok(r) => (r, None),
            Err(e) => (None, Some(e)),
        };
        Some(PlanningContext { facts, questions, revision, blocked })
    }

    /// A proposal for one plant stays valid when a different plant is edited.
    pub fn requirement_revision(&self, plant: Id<Plant>) -> Result<Option<String>, String> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let scope = self.generation_requirements(plant)?;
        if scope.is_empty() {
            return Ok(None);
        }
        let mut h = DefaultHasher::new();
        serde_json::to_vec(&scope).map_err(|e| e.to_string())?.hash(&mut h);
        Ok(Some(format!("{:016x}", h.finish())))
    }
    /// The caller includes this scoped evidence in the release fingerprint.
    pub fn generation_requirements(&self, plant: Id<Plant>) -> Result<BTreeMap<&str, &Item>, String> {
        let mut out = BTreeMap::new();
        let items = self.planning.items();
        let Some((key, root)) = items.iter().find(|(_, x)| x.binding == Some(ObjectId::Plant(plant))) else { return Ok(out) };
        if !root.resolved() {
            return Err(format!("{key}: Medium offen."));
        }
        out.insert(key.as_str(), root);
        let mut types = BTreeSet::new();
        for (id, x) in items {
            if x.parent.as_ref() == Some(key) {
                let valid = matches!(x.binding,Some(ObjectId::Aggregate(a)) if self.objects().aggregates.get(a).is_some_and(|a|x.resolved()&&x.compatible(a)));
                if !valid {
                    return Err(format!("{id}: Gerät oder Zuordnung ungeklärt. Generierung zurückgestellt."));
                }
                out.insert(id, x);
            }
            if x.kind == Kind::RoomType && x.served_by.contains(key) {
                types.insert(id);
            }
        }
        for (id, x) in items {
            if x.served_by.contains(key) || x.parent.as_ref().is_some_and(|p| types.contains(p)) {
                let unknown = x.kind.keys().iter().any(|&k| self.planning.effective(id, k).is_none_or(|(_, v)| !v.approved()));
                let mismatched = x.quantity.is_some_and(|n| items.values().filter(|room| room.parent.as_ref() == Some(id) && room.binding.is_some()).count() != n as usize);
                if unknown || mismatched || x.kind == Kind::Room && x.binding.is_none() {
                    return Err(format!("{id}: Raumplanung ungeklärt."));
                }
                out.insert(id, x);
                if let Some(p) = &x.parent {
                    out.insert(p, &items[p]);
                }
            }
        }
        Ok(out)
    }
}
