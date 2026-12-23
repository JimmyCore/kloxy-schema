use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    #[default]
    Brief,
    Principle,
    Hardware,
    Electrical,
    Workshop,
}

#[derive(Debug, Serialize)]
pub struct Question {
    pub id: String,
    pub key: Option<Property>,
    pub affected: Vec<String>,
    pub source: Source,
    pub blocker: bool,
    pub deferred: bool,
    pub action: String,
    pub choices: Vec<Variant>,
}
#[derive(Debug, Serialize)]
pub struct Variant {
    pub value: &'static str,
    pub consequence: &'static str,
    pub reject_if: &'static str,
}
#[derive(Debug, Default, Serialize)]
pub struct Readiness {
    pub target: Target,
    pub questions: Vec<Question>,
}
#[derive(Debug, Serialize)]
pub struct Count {
    pub planned: u32,
    pub assigned: usize,
    pub remaining: usize,
    pub excess: usize,
}
#[derive(Debug, Serialize)]
pub struct Snapshot {
    pub revision: String,
    pub items: BTreeMap<String, Item>,
    pub names: BTreeMap<String, String>,
    pub counts: BTreeMap<String, Count>,
    pub readiness: Readiness,
}
#[derive(Debug, Serialize)]
pub struct Change {
    pub id: String,
    pub before: Option<Item>,
    pub after: Item,
}
#[derive(Debug, Default, Serialize)]
pub struct Impact {
    pub changes: Vec<Change>,
    pub affected: BTreeSet<String>,
    pub preserved: BTreeSet<String>,
    pub objects: BTreeSet<ObjectId>,
    pub points: BTreeMap<String, String>,
    pub checks: BTreeSet<String>,
}
#[derive(Debug, Serialize)]
pub struct Preview {
    pub snapshot: Snapshot,
    pub impact: Impact,
}

impl Kind {
    pub fn keys(self) -> &'static [Property] {
        use Property::*;
        match self {
            Self::Pump | Self::Fan => &[Communication, Power],
            Self::Sensor | Self::RoomDevice => &[Communication],
            Self::Valve | Self::Damper => &[Actuation],
            Self::Plant => &[Medium],
            _ => &[Heating, Cooling, Ventilation, Shading, Sensor, Actuator, Actuation],
        }
    }
}
impl Item {
    pub(super) fn resolved(&self) -> bool {
        self.kind.keys().iter().all(|k| self.fields.get(k).is_some_and(Decision::approved))
    }
    pub(super) fn role_matches(&self, a: &crate::Aggregate) -> bool {
        use kxcatalog::equipment::Role;
        let Some(i) = &a.interface else { return matches!((self.kind, a.code.as_str()), (Kind::Pump, "PU") | (Kind::Valve, "MV")) };
        i.type_version == a.type_seen
            && matches!(
                (self.kind, i.role),
                (Kind::Pump, Role::Pump) | (Kind::Valve, Role::Valve) | (Kind::Fan, Role::Fan) | (Kind::Damper, Role::Damper) | (Kind::Sensor, Role::Sensor) | (Kind::RoomDevice, Role::RoomDevice)
            )
    }
    pub fn compatible(&self, a: &crate::Aggregate) -> bool {
        if !self.role_matches(a) {
            return false;
        }
        self.fields.iter().all(|(key, d)| match (key, &d.selected.value) {
            (Property::Communication, Some(Value::Text(s))) => s == a.connection.code(),
            (Property::Power, Some(Value::Number(_))) => a.params.get("power_kw").and_then(|s| s.parse::<f64>().ok()) == d.selected.power_kw(),
            (Property::Actuation, Some(Value::Text(s))) => {
                a.params.get("actuation").map(String::as_str) == Some(super::decisions::actuation_code(s)) && (*s == "bus") == (a.connection == crate::Connection::Bus)
            }
            _ => false,
        })
    }
}
fn variants(key: Property) -> Vec<Variant> {
    key.choices()
        .iter()
        .map(|&value| {
            let (consequence, reject_if) = match value {
                "bus" => ("Busgerät, Profil und Adresse prüfen", "Kein kompatibles Profil oder Segment"),
                "wired" => ("Hardwarekanäle je Signal prüfen", "Gerät hat keine Einzelkontakte"),
                "2-10V" => ("Analogausgang und Skalierung 2–10 V prüfen", "Bereich oder Skalierung nicht belegt"),
                "3-point" => ("Ausgänge für Auf und Zu prüfen", "Keine Dreipunktansteuerung"),
                "on-off" => ("Schaltausgang prüfen", "Stetige Regelung erforderlich"),
                _ => ("Analogausgang prüfen", "Spannungsbereich unpassend"),
            };
            Variant { value, consequence, reject_if }
        })
        .collect()
}
impl Preview {
    pub fn include_missing(&mut self, p: &Project, cat: &dyn kxcatalog::repository::EngineeringCatalog) {
        let readiness = &mut self.snapshot.readiness;
        if readiness.target < Target::Hardware {
            return;
        }
        for (id, item) in p.planning.items() {
            if let Some(ObjectId::Plant(plant)) = item.binding {
                for m in p.missing(cat, plant) {
                    readiness.questions.push(Question {
                        id: id.clone(),
                        key: None,
                        affected: vec![m.object.code()],
                        source: item.origin.clone(),
                        blocker: true,
                        deferred: false,
                        action: m.text,
                        choices: vec![],
                    });
                }
            }
        }
        readiness.questions.sort_by_key(|q| (!q.blocker, q.deferred, std::cmp::Reverse(q.affected.len())));
    }
}
impl Project {
    pub fn planning_revision(&self) -> String {
        let mut h = DefaultHasher::new();
        self.to_text().hash(&mut h);
        format!("{:016x}", h.finish())
    }
    pub fn planning_snapshot(&self, target: Target) -> Snapshot {
        let mut names = BTreeMap::new();
        let mut counts = BTreeMap::new();
        let readiness = self.planning_readiness(target, |_| true, &mut names, &mut counts);
        Snapshot { revision: self.planning_revision(), items: self.planning.items.clone(), names, counts, readiness }
    }

    pub fn scoped_readiness(&self, target: Target, include: impl Fn(&str) -> bool) -> Readiness {
        self.planning_readiness(target, include, &mut BTreeMap::new(), &mut BTreeMap::new())
    }

    fn planning_readiness(&self, target: Target, include: impl Fn(&str) -> bool, names: &mut BTreeMap<String, String>, counts: &mut BTreeMap<String, Count>) -> Readiness {
        let items = &self.planning.items;
        let mut children: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (id, x) in items {
            if let Some(parent) = x.parent.as_ref().filter(|_| include(id)) {
                children.entry(parent).or_default().push(id.clone())
            }
        }
        let mut questions = vec![];
        for (id, item) in items {
            if !include(id) {
                continue;
            }
            let members = children.get(id.as_str()).map_or(&[][..], Vec::as_slice);
            if let Some(o) = item.binding {
                names.insert(id.clone(), self.label(o));
            }
            let mut issue = |action: &str, blocker: bool, affected: Vec<String>| {
                questions.push(Question { id: id.clone(), key: None, affected, source: item.origin.clone(), blocker, deferred: false, action: action.into(), choices: vec![] })
            };
            if let Some(planned) = item.quantity {
                let assigned = members.iter().filter(|k| items[*k].binding.is_some()).count();
                let remaining = (planned as usize).saturating_sub(assigned);
                let excess = assigned.saturating_sub(planned as usize);
                if excess > 0 || remaining > 0 {
                    issue("Raumliste mit der Sollzahl abgleichen", excess > 0 || target >= Target::Electrical, members.to_vec())
                }
                counts.insert(id.clone(), Count { planned, assigned, remaining, excess });
            }
            if item.binding.is_none() && item.kind != Kind::RoomType {
                issue("Projektobjekt zuordnen", target >= Target::Hardware, vec![id.clone()])
            }
            if let Some(ObjectId::Aggregate(a)) = item.binding {
                if self.objects().aggregates.get(a).is_none_or(|a| !item.compatible(a)) {
                    issue("Geräteauswahl mit der Planung abgleichen", target >= Target::Hardware, vec![id.clone()])
                }
            }
            if target == Target::Workshop && item.kind == Kind::Plant {
                issue("Normprüfung und Werkstattfreigabe nachweisen", true, vec![id.clone()])
            }
            for &key in item.kind.keys() {
                let d = item.fields.get(&key);
                if d.is_some_and(Decision::approved) || item.kind == Kind::Room && d.is_none() {
                    continue;
                }
                let affected = if item.kind == Kind::RoomType { members.iter().filter(|k| !items[*k].fields.contains_key(&key)).cloned().collect() } else { vec![id.clone()] };
                let conflict = d.is_some_and(|v| v.status == Status::Conflict);
                let blocker = target >= Target::Hardware || target >= Target::Principle && (key == Property::Medium || conflict);
                let action = if conflict {
                    "Belege vergleichen und entscheiden"
                } else if key == Property::Power {
                    "Leistung für Dimensionierung in kW bestätigen"
                } else {
                    "Anforderung klären und bestätigen"
                };
                questions.push(Question {
                    id: id.clone(),
                    key: Some(key),
                    affected,
                    source: d.map_or(&item.origin, |d| &d.selected.source).clone(),
                    blocker,
                    deferred: d.is_some_and(|d| d.deferred),
                    action: action.into(),
                    choices: variants(key),
                });
            }
        }
        questions.sort_by_key(|q| (!q.blocker, q.deferred, std::cmp::Reverse(q.affected.len()), q.choices.is_empty()));
        Readiness { target, questions }
    }
    pub fn planning_preview(&self, after: &Self, target: Target) -> Preview {
        let mut impact = Impact::default();
        let items = &after.planning.items;
        let mut plants = BTreeSet::new();
        for (id, item) in items {
            let before = self.planning.items.get(id);
            let changed = before != Some(item);
            if changed {
                impact.changes.push(Change { id: id.clone(), before: before.cloned(), after: item.clone() });
            }
            let mut affected = changed;
            if item.kind == Kind::Room {
                let parent = item.parent.as_ref().unwrap();
                let base = &items[parent];
                for &key in item.kind.keys() {
                    if self.planning.effective(id, key) != after.planning.effective(id, key) {
                        affected = true;
                    } else if item.fields.contains_key(&key) && self.planning.effective(parent, key) != after.planning.effective(parent, key) {
                        impact.preserved.insert(id.clone());
                    }
                }
                if self.planning.items.get(parent).is_none_or(|old| old.served_by != base.served_by || old.zones != base.zones) {
                    affected = true
                }
                if affected {
                    plants.extend(base.served_by.iter().cloned());
                }
            }
            if affected {
                impact.affected.insert(id.clone());
                plants.extend(item.served_by.iter().cloned());
                if let Some(old) = before {
                    plants.extend(old.served_by.iter().cloned())
                }
                if item.kind == Kind::Plant {
                    plants.insert(id.clone());
                }
            }
        }
        let mut tags = BTreeSet::new();
        for (id, x) in items {
            if impact.affected.contains(id) || plants.contains(id) || x.parent.as_ref().is_some_and(|p| plants.contains(p)) {
                if let Some(old) = self.planning.items.get(id) {
                    impact.objects.extend(old.binding);
                    impact.objects.extend(&old.zones);
                }
                impact.objects.extend(x.binding);
                impact.objects.extend(&x.zones);
                if let Some(ObjectId::Aggregate(a)) = x.binding {
                    if let Some(a) = after.objects().aggregates.get(a) {
                        tags.insert((a.plant, a.tag()));
                    }
                }
            }
        }
        for (id, a) in after.objects().aggregates.iter() {
            if impact.objects.contains(&ObjectId::Plant(a.plant)) {
                impact.objects.insert(id.into());
            }
        }
        for (pid, p) in after.objects().data_points.iter() {
            if tags.contains(&(p.plant, p.aggregate.clone())) || impact.objects.contains(&ObjectId::Plant(p.plant)) {
                impact.points.insert(ObjectId::DataPoint(pid).code(), format!("{} {} {}", p.aggregate, p.code(), p.io.code()));
            }
        }
        if !impact.changes.is_empty() {
            impact.checks.insert("Mengen und Anforderungen prüfen".into());
        }
        if !impact.objects.is_empty() {
            impact.checks.insert("Datenpunktliste, I/O, Schema und Freigabe prüfen".into());
        }
        Preview { snapshot: after.planning_snapshot(target), impact }
    }
}
