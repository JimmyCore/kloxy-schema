use super::*;
use crate::{Edit, Id, Object, Plant, Space};
type Coverage = BTreeMap<Id<Plant>, BTreeSet<Id<Space>>>;
impl Planning {
    fn coverage(&self) -> Coverage {
        let mut links = Coverage::new();
        for item in self.items.values().filter(|x| matches!(x.kind, Kind::Room | Kind::RoomType)) {
            let template = item.parent.as_ref().and_then(|p| self.items.get(p));
            let plants = item.served_by.iter().chain(template.into_iter().flat_map(|x| &x.served_by));
            for key in plants {
                let Some(ObjectId::Plant(plant)) = self.items[key].binding else { continue };
                for space in item.binding.iter().chain(&item.zones) {
                    if let ObjectId::Space(s) = space {
                        links.entry(plant).or_default().insert(*s);
                    }
                }
            }
        }
        links
    }
    pub(super) fn sync_served_rooms(&self, project: &mut Project, schematic: Option<Id<crate::Schematic>>) -> Result<Delta, String> {
        let before = project.planning.coverage();
        let after = self.coverage();
        let mut delta = Delta::default();
        for id in before.keys().chain(after.keys()).copied().collect::<BTreeSet<_>>() {
            if before.get(&id) == after.get(&id) {
                continue;
            }
            let mut plant = project.objects().plants.get(id).ok_or("Anlage fehlt.")?.clone();
            if !plant.belongs_to(schematic) {
                return Err("Versorgung ausserhalb des Schemas.".into());
            }
            let empty = BTreeSet::new();
            let old = before.get(&id).unwrap_or(&empty);
            let new = after.get(&id).unwrap_or(&empty);
            if old.iter().any(|s| !plant.serves.contains(s)) {
                return Err("Versorgung hat sich geändert. Zuordnung prüfen.".into());
            }
            plant.serves.retain(|s| !old.contains(s) || new.contains(s));
            let mut changed = old.difference(new).next().is_some();
            for &s in new.difference(old) {
                if !plant.serves.contains(&s) {
                    plant.serves.push(s);
                    changed = true;
                }
            }
            if changed {
                delta = delta.then(project.apply(&Edit::Set(id.into(), Object::Plant(plant))).map_err(|e| e.to_string())?.delta);
            }
        }
        Ok(delta)
    }
}
