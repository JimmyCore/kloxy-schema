use super::*;
use crate::{Aggregate, Id, Plant};
use kxcatalog::{repository::EngineeringCatalog, Channel};

impl Item {
    pub(super) fn configure(&self, a: &mut Aggregate, cat: &dyn EngineeringCatalog) -> Result<(), String> {
        let ty = cat.aggregate_type(&a.aggregate_type).ok_or("Aggregattyp fehlt.")?;
        let (key, value) = match self.kind {
            Kind::Pump if a.code == "PU" => {
                let Some(Value::Number(n)) = self.fields[&Property::Power].selected.value else { return Err("Leistung fehlt.".into()) };
                if !ty.params.iter().any(|p| p.key == "power_kw") {
                    return Err("Leistung im Katalog nicht unterstützt.".into());
                }
                ("power_kw", n.to_string())
            }
            Kind::Valve if a.code == "MV" => {
                let Some(Value::Text(signal)) = &self.fields[&Property::Actuation].selected.value else { return Err("Stellsignal fehlt.".into()) };
                let compatible = ty.params.iter().any(|p| p.key == "actuation" && p.choices.contains(signal))
                    || ty.expected_points(&a.params).iter().any(|p| p.template.signal == *signal && matches!(p.template.channel, Channel::Ao | Channel::Do));
                if !compatible {
                    return Err("Stellsignal im Katalog nicht belegt.".into());
                }
                ("actuation", signal.clone())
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

impl Project {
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
