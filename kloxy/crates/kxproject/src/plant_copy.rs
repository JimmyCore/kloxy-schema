//! Copying a plant with what hangs on it.

use crate::{Aggregate, BusDevice, DataPoint, Delta, Edit, Id, Object, ObjectId, Plant, Project};
use std::collections::BTreeMap;

impl Project {
    /// Copies the plant `from` as a plant with `code` and `name` (the name of the original when empty): its settings, its
    /// aggregates, their bus devices (not yet on a bus, without address) and its data points on the new aggregates and
    /// devices. All or none. Gives the new plant and what changed.
    pub fn copy_plant(&mut self, from: Id<Plant>, code: &str, name: &str) -> Result<(Id<Plant>, Vec<Delta>), String> {
        let mut source = self.objects().plants.get(from).cloned().ok_or("Die Anlage gibt es nicht (mehr).")?;
        let code = code.trim().trim_start_matches('=').trim();
        if code.is_empty() {
            return Err("Der Anlagencode darf nicht leer sein.".into());
        }
        let backup = self.clone();
        let result = (|| {
            let mut deltas = Vec::new();
            let name = if name.trim().is_empty() { source.name.clone() } else { name.trim().to_string() };
            let description = std::mem::take(&mut source.description);
            let applied = self.apply(&Edit::Add(Object::Plant(Plant { code: code.to_string(), name, commissioning: Default::default(), ..source }))).map_err(|e| e.to_string())?;
            let plant = match applied.new {
                Some(ObjectId::Plant(p)) => p,
                _ => return Err("Die Anlage wurde nicht angelegt.".to_string()),
            };
            deltas.push(applied.delta);
            let mut aggregates: BTreeMap<Id<Aggregate>, Id<Aggregate>> = BTreeMap::new();
            let originals: Vec<(Id<Aggregate>, Aggregate)> = self.objects().aggregates.iter().filter(|(_, a)| a.plant == from).map(|(i, a)| (i, a.clone())).collect();
            for (old, a) in originals {
                let applied = self.apply(&Edit::Add(Object::Aggregate(Aggregate { plant, ..a }))).map_err(|e| e.to_string())?;
                if let Some(ObjectId::Aggregate(new)) = applied.new {
                    aggregates.insert(old, new);
                }
                deltas.push(applied.delta);
            }
            let mut devices: BTreeMap<Id<BusDevice>, Id<BusDevice>> = BTreeMap::new();
            let originals: Vec<(Id<BusDevice>, BusDevice)> =
                self.objects().bus_devices.iter().filter(|(_, d)| d.aggregate.is_some_and(|a| aggregates.contains_key(&a))).map(|(i, d)| (i, d.clone())).collect();
            for (old, d) in originals {
                let name = if d.name.trim().is_empty() { String::new() } else { format!("{} {code}", d.name.trim()) };
                let copy = BusDevice { name, segment: None, position: 0, address: String::new(), aggregate: d.aggregate.and_then(|a| aggregates.get(&a).copied()), ..d };
                let applied = self.apply(&Edit::Add(Object::BusDevice(copy))).map_err(|e| e.to_string())?;
                if let Some(ObjectId::BusDevice(new)) = applied.new {
                    devices.insert(old, new);
                }
                deltas.push(applied.delta);
            }
            let mut copied = BTreeMap::new();
            let points: Vec<(Id<DataPoint>, DataPoint)> = self.objects().data_points.iter().filter(|(_, d)| d.plant == from).map(|(id, d)| (id, d.clone())).collect();
            for (original, d) in points {
                let device = d.device.and_then(|x| devices.get(&x).copied());
                let applied = self.apply(&Edit::Add(Object::DataPoint(DataPoint { plant, device, ..d }))).map_err(|e| e.to_string())?;
                if let Some(ObjectId::DataPoint(new)) = applied.new {
                    copied.insert(original, new);
                }
                deltas.push(applied.delta);
            }
            let mut cloned = self.objects().plants.get(plant).cloned().ok_or("Anlage fehlt.")?;
            cloned.description = description;
            if !cloned.description.is_empty() {
                // A copied plant has no placements of its own yet. Keep the roles for rebinding.
                for binding in &mut cloned.description.devices {
                    binding.tag.clear();
                }
                for f in &mut cloned.description.functions {
                    f.point = f.point.and_then(|id| copied.get(&id).copied());
                    for clause in &mut f.clauses {
                        for id in clause.signal.iter_mut().chain(&mut clause.depends_on) {
                            *id = copied.get(id).copied().ok_or("Funktionssignal fehlt.")?;
                        }
                    }
                    if let Some(feedback) = &mut f.feedback {
                        for id in [&mut feedback.command, &mut feedback.observed, &mut feedback.indication] {
                            *id = copied.get(id).copied().ok_or("Datenpunkt der Rückmeldung konnte nicht kopiert werden.")?;
                        }
                    }
                }
                cloned.description.edits = cloned
                    .description
                    .edits
                    .into_iter()
                    .map(|(key, value)| {
                        let mapped = key.rsplit_once(':').and_then(|(prefix, n)| aggregates.get(&Id::from_u32(n.parse().ok()?)).map(|id| format!("{prefix}:{}", id.as_u32())));
                        (mapped.unwrap_or(key), value)
                    })
                    .collect();
                deltas.push(self.apply(&Edit::Set(plant.into(), Object::Plant(cloned))).map_err(|e| e.to_string())?.delta);
            }
            Ok((plant, deltas))
        })();
        if result.is_err() {
            *self = backup;
        }
        result
    }
}
