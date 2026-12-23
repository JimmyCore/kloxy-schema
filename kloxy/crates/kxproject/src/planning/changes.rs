use super::*;
use crate::{
    derive::{DeriveRules, NewPlant},
    Id, Schematic,
};
use kxcatalog::repository::EngineeringCatalog;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Authority {
    Planner,
    Proposal,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub revision: String,
    pub actions: Vec<Action>,
    #[serde(default)]
    pub target: Target,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Add {
        id: String,
        kind: Kind,
        name: String,
        parent: Option<String>,
        quantity: Option<u32>,
        source: Source,
    },
    Count {
        id: String,
        quantity: u32,
        source: Source,
    },
    Set {
        id: String,
        key: Property,
        status: Status,
        evidence: Evidence,
        #[serde(default)]
        reason: String,
    },
    Inherit {
        id: String,
        key: Property,
    },
    Review {
        id: String,
        key: Property,
        choice: Choice,
    },
    Match {
        id: String,
        room: Option<ObjectId>,
        guid: Option<String>,
    },
    Serve {
        id: String,
        plants: BTreeSet<String>,
        zones: BTreeSet<ObjectId>,
    },
    Bind {
        id: String,
        object: ObjectId,
    },
    Promote {
        id: String,
        code: String,
        plant_type: String,
        options: BTreeMap<String, String>,
        tags: BTreeMap<String, String>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Accept(usize),
    Reject(usize),
    Defer,
    Reopen,
}

impl Action {
    pub fn id(&self) -> &str {
        match self {
            Self::Add { id, .. }
            | Self::Count { id, .. }
            | Self::Set { id, .. }
            | Self::Inherit { id, .. }
            | Self::Review { id, .. }
            | Self::Match { id, .. }
            | Self::Serve { id, .. }
            | Self::Bind { id, .. }
            | Self::Promote { id, .. } => id,
        }
    }
}
impl Project {
    /// Build on an isolated copy so even a failing last row cannot publish an earlier row.
    pub fn plan_batch(&mut self, request: &Request, authority: Authority, actor: &str, schematic: Option<Id<Schematic>>, cat: &dyn EngineeringCatalog, rules: &DeriveRules) -> Result<Delta, String> {
        if request.revision != self.planning_revision() {
            return Err("Projekt geändert. Vorschau erneuern.".into());
        }
        if request.actions.len() > 2000 || actor.trim().is_empty() {
            return Err("Benutzer fehlt oder mehr als 2000 Änderungen.".into());
        }
        let mut next = self.clone();
        let mut plan = self.planning.clone();
        let mut delta = Delta::default();
        for (i, action) in request.actions.iter().enumerate() {
            let context = |e: String| format!("Zeile {} · {} · {e}", i + 1, action.id());
            if let Action::Promote { id, code, plant_type, options, tags } = action {
                if authority != Authority::Planner || request.actions.len() != 1 {
                    return Err(context("Anlagenerstellung einzeln freigeben.".into()));
                }
                let draft = plan.items.get(id).filter(|x| x.kind == Kind::Plant).ok_or_else(|| context("Anlage fehlt.".into()))?;
                if !draft.resolved() {
                    return Err(context("Medium bestätigen.".into()));
                }
                let devices: Vec<_> = plan.items.iter().filter(|(_, x)| x.parent.as_ref() == Some(id)).map(|(key, _)| key.clone()).collect();
                if devices.len() != tags.len() || devices.iter().any(|k| !tags.contains_key(k)) {
                    return Err(context("Jedes Gerät genau einmal zuordnen.".into()));
                }
                for key in &devices {
                    if !plan.items[key].resolved() {
                        return Err(context(format!("{key}: offene Geräteangaben.")));
                    }
                }
                if let Some(ObjectId::Plant(existing)) = draft.binding {
                    let same_plant = self.objects().plants.get(existing).is_some_and(|p| p.belongs_to(schematic) && p.code == *code && p.plant_type == *plant_type && p.options == *options);
                    let same_tags = tags.iter().all(|(key, tag)| {
                        let Some(ObjectId::Aggregate(id)) = plan.items[key].binding else { return false };
                        self.objects().aggregates.get(id).is_some_and(|a| a.plant == existing && a.tag() == *tag && plan.items[key].compatible(a))
                    });
                    if same_plant && same_tags {
                        return Ok(delta);
                    }
                    return Err(context("Anlage bereits zugeordnet.".into()));
                }
                let ty = cat.offered_plant_types().into_iter().find(|t| t.meta.id == *plant_type).ok_or_else(|| context("Anlagentyp fehlt.".into()))?;
                if ty.options.iter().any(|o| !options.contains_key(&o.key)) {
                    return Err(context("Alle Optionen einschliesslich Vorgaben bestätigen.".into()));
                }
                let (made, changes) = next
                    .make_plant_with(cat, &NewPlant { schematic, plant_type, code, name: &draft.name, options }, rules, |a| {
                        if let Some((key, _)) = tags.iter().find(|(_, t)| **t == a.tag()) {
                            plan.items[key].configure(a, cat)?;
                        }
                        Ok(())
                    })
                    .map_err(context)?;
                for change in changes {
                    delta = delta.then(change);
                }
                plan.items.get_mut(id).unwrap().binding = Some(ObjectId::Plant(made.plant));
                for key in devices {
                    let mut matches = next.objects().aggregates.iter().filter(|(_, a)| a.plant == made.plant && a.tag() == tags[&key]);
                    let Some((agg, a)) = matches.next() else { return Err(context(format!("{key}: Aggregat fehlt."))) };
                    if matches.next().is_some() || !plan.items[&key].compatible(a) {
                        return Err(context(format!("{key}: Auswahl widerspricht der Planung.")));
                    }
                    plan.items.get_mut(&key).unwrap().binding = Some(ObjectId::Aggregate(agg));
                }
            } else {
                if let Some(x) = plan.items.get(action.id()) {
                    let owner = x.binding.or_else(|| x.parent.as_ref().and_then(|k| plan.items.get(k)?.binding));
                    let outside = match owner {
                        Some(ObjectId::Plant(id)) => self.objects().plants.get(id).is_none_or(|p| !p.belongs_to(schematic)),
                        Some(obj) => !self.belongs_to(obj, schematic),
                        _ => false,
                    };
                    if outside {
                        return Err(context("Anlage ausserhalb des Schemas.".into()));
                    }
                }
                plan.change(self, action, authority, actor, schematic).map_err(context)?;
            }
        }
        plan.validate(&next)?;
        delta = delta.then(plan.sync_served_rooms(&mut next, schematic)?);
        delta = delta.then(next.replace_planning(plan));
        *self = next;
        Ok(delta)
    }
}

impl Planning {
    fn change(&mut self, p: &Project, a: &Action, authority: Authority, actor: &str, schematic: Option<Id<Schematic>>) -> Result<(), String> {
        let id = a.id();
        if authority == Authority::Proposal && !matches!(a, Action::Add { .. } | Action::Set { status: Status::Proposed, .. }) {
            return Err("Nur Entwürfe und Vorschläge erlaubt.".into());
        }
        if let Action::Add { kind, name, parent, quantity, source, .. } = a {
            source.validate()?;
            if let Some(old) = self.items.get_mut(id) {
                if old.kind == *kind && old.parent == *parent && old.quantity == *quantity {
                    if old.name == *name {
                        return Ok(());
                    }
                    if authority == Authority::Planner && *kind == Kind::Room && old.origin.document == source.document && old.origin.version != source.version {
                        if let Some(ObjectId::Space(room)) = old.binding {
                            if p.objects().spaces.get(room).is_some_and(|r| r.kind == SpaceKind::Room && r.code == *name && !r.ifc_guid.trim().is_empty()) {
                                old.name.clone_from(name);
                                old.origin.clone_from(source);
                                return Ok(());
                            }
                        }
                    }
                }
                return Err("Kennung belegt. Abweichende Angaben prüfen.".into());
            }
            if let Some(parent) = parent {
                if !self.items.contains_key(parent) {
                    return Err(format!("Übergeordnete Kennung {parent} fehlt."));
                }
            }
            self.items.insert(
                id.into(),
                Item {
                    kind: *kind,
                    name: name.clone(),
                    parent: parent.clone(),
                    quantity: *quantity,
                    origin: source.clone(),
                    fields: BTreeMap::new(),
                    binding: None,
                    zones: BTreeSet::new(),
                    served_by: BTreeSet::new(),
                },
            );
            return Ok(());
        }
        let item = self.items.get_mut(id).ok_or("Kennung fehlt.")?;
        match a {
            Action::Count { quantity, source, .. } => {
                if item.kind != Kind::RoomType {
                    return Err("Anzahl nur beim Raumtyp ändern.".into());
                }
                source.validate()?;
                item.quantity = Some(*quantity);
                item.origin = source.clone();
            }
            Action::Set { key, status, evidence, reason, .. } => {
                if *status == Status::Conflict || *status == Status::Derived {
                    return Err("Berechneten Status nicht direkt setzen.".into());
                }
                evidence.validate(*key).map_err(|e| format!("{key:?}: {e}"))?;
                let mut d = Decision {
                    corroborations: vec![],
                    status: *status,
                    selected: evidence.clone(),
                    alternatives: vec![],
                    reviewed_by: String::new(),
                    reason: reason.clone(),
                    deferred: false,
                    rejected: vec![],
                    prior: None,
                };
                if d.approved() {
                    d.reviewed_by = actor.into();
                }
                d.validate(item.kind, *key).map_err(|e| format!("{key:?}: {e}"))?;
                if let Some(current) = item.fields.get_mut(key) {
                    if matches!(status, Status::Proposed | Status::Default) {
                        if *status == Status::Default && current.status == Status::Open {
                            return Ok(());
                        }
                        current.suggest(evidence.clone());
                        return Ok(());
                    }
                    if current.status == Status::Conflict {
                        return Err("Widerspruch zuerst mit Beleg klären.".into());
                    }
                    if current.selected == d.selected && current.status == d.status && current.reason == d.reason {
                        return Ok(());
                    }
                    d.corroborations = current.corroborations.clone();
                    d.rejected = current.rejected.clone();
                    if current.selected != d.selected {
                        d.rejected.push(current.selected.clone());
                    }
                }
                item.fields.insert(*key, d);
            }
            Action::Inherit { key, .. } => {
                if item.kind != Kind::Room {
                    return Err("Nur Raumabweichungen zurücksetzen.".into());
                }
                item.fields.remove(key);
            }
            Action::Review { key, choice, .. } => {
                let d = item.fields.get_mut(key).ok_or("Feld fehlt.")?;
                match *choice {
                    Choice::Defer if !d.approved() => d.deferred = true,
                    Choice::Defer => return Err("Bereits entschieden.".into()),
                    Choice::Reopen => {
                        if std::mem::take(&mut d.deferred) {
                            return Ok(());
                        }
                        if let Some(e) = d.rejected.pop() {
                            d.suggest(e);
                        }
                    }
                    Choice::Accept(i) => {
                        if i > 0 {
                            if i > d.alternatives.len() {
                                return Err("Vorschlag fehlt.".into());
                            }
                            let selected = d.alternatives.remove(i - 1);
                            d.rejected.push(std::mem::replace(&mut d.selected, selected));
                        }
                        d.rejected.append(&mut d.alternatives);
                        d.status = if d.selected.value.is_some() {
                            Status::Confirmed
                        } else if d.prior == Some(Status::Excluded) {
                            Status::Excluded
                        } else {
                            Status::Open
                        };
                        d.prior = None;
                        d.reviewed_by = actor.into();
                        d.deferred = false;
                    }
                    Choice::Reject(i) => {
                        if i == 0 && d.status == Status::Proposed {
                            d.rejected.push(d.selected.clone());
                            d.selected.value = None;
                            d.selected.unit.clear();
                            d.status = Status::Open;
                        } else if i > 0 && i <= d.alternatives.len() {
                            d.rejected.push(d.alternatives.remove(i - 1));
                            if d.alternatives.is_empty() {
                                d.status = d.prior.take().unwrap_or(Status::Open);
                            }
                        } else {
                            return Err("Vorschlag fehlt.".into());
                        }
                        d.deferred = false;
                    }
                }
            }
            Action::Match { room, guid, .. } => {
                if item.kind != Kind::Room {
                    return Err("Raum erwartet.".into());
                }
                let object = match (room, guid) {
                    (Some(id), None) => *id,
                    (None, Some(g)) if !g.trim().is_empty() => {
                        let mut rooms = p.objects().spaces.iter().filter(|(_, s)| s.kind == SpaceKind::Room && s.ifc_guid == *g);
                        let Some((s, _)) = rooms.next() else { return Err("IFC GlobalId fehlt.".into()) };
                        if rooms.next().is_some() {
                            return Err("IFC GlobalId nicht eindeutig.".into());
                        }
                        ObjectId::Space(s)
                    }
                    _ => return Err("Raum oder IFC GlobalId angeben.".into()),
                };
                bind(item, object)?;
            }
            Action::Serve { plants, zones, .. } => {
                if !matches!(item.kind, Kind::Room | Kind::RoomType) {
                    return Err("Raum oder Raumtyp erwartet.".into());
                }
                item.served_by = plants.clone();
                item.zones = zones.clone();
            }
            Action::Bind { object, .. } => {
                if let ObjectId::Plant(plant) = object {
                    if p.objects().plants.get(*plant).is_none_or(|v| !v.belongs_to(schematic)) {
                        return Err("Anlage ausserhalb des Schemas.".into());
                    }
                }
                bind(item, *object)?;
            }
            Action::Add { .. } | Action::Promote { .. } => unreachable!(),
        }
        Ok(())
    }
}
fn bind(item: &mut Item, object: ObjectId) -> Result<(), String> {
    if item.binding.is_some_and(|old| old != object) {
        return Err("Bereits anderweitig zugeordnet.".into());
    }
    item.binding = Some(object);
    Ok(())
}
