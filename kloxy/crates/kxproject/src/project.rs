//! The project: head, objects and attribute values, changed only through operations.

use crate::edit::{Delta, Holder, Merged, User};
use crate::kinds::{Object, ObjectId, ObjectRef, Tables};
use crate::{invariants, Applied, AttributeDef, Edit, EditError, Head, Id, OfferStatus, OrderStatus, Plant, PlantStatus, Progress, Value};
use std::collections::BTreeMap;

/// A whole project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Project {
    pub(crate) revision: crate::file::Revision,
    pub(crate) planning: crate::planning::Planning,
    head: Head,
    objects: Tables,
    /// company attribute values, owned by the project or the object that holds them
    values: BTreeMap<(Holder, Id<AttributeDef>), Value>,
}

/// What it takes to roll back one operation.
enum Undo {
    Unadd(ObjectId),
    Put(ObjectId, Object),
    Restore(ObjectId, Object, Vec<((Holder, Id<AttributeDef>), Value)>),
    Head(Head),
    Value((Holder, Id<AttributeDef>), Option<Value>),
}

impl Project {
    pub fn new() -> Project {
        Project::default()
    }

    /// A project from what a file holds; the reader checks the invariants.
    pub(crate) fn from_parts(head: Head, objects: Tables, values: BTreeMap<(Holder, Id<AttributeDef>), Value>) -> Project {
        Project { head, objects, values, revision: Default::default(), planning: Default::default() }
    }

    pub fn head(&self) -> &Head {
        &self.head
    }

    pub fn objects(&self) -> &Tables {
        &self.objects
    }

    pub fn get(&self, id: ObjectId) -> Option<ObjectRef<'_>> {
        self.objects.get(id)
    }

    /// The value of attribute `attribute` on `on`.
    pub fn value(&self, on: Holder, attribute: Id<AttributeDef>) -> Option<&Value> {
        self.values.get(&(on, attribute))
    }

    /// Every attribute value: holder, attribute, value.
    pub fn values(&self) -> impl Iterator<Item = (Holder, Id<AttributeDef>, &Value)> {
        self.values.iter().map(|((o, a), v)| (*o, *a, v))
    }

    /// How a person recognises the object: kind and name (`Anlage «=H12 Heizgruppe Nord»`).
    pub fn label(&self, id: ObjectId) -> String {
        let name = match self.objects.get(id) {
            Some(ObjectRef::Party(p)) => {
                let company = self.objects.companies.get(p.company).map(|c| c.name.clone()).unwrap_or_default();
                let trade = p.trade.and_then(|t| self.objects.trades.get(t)).map(|t| format!(" {}", t.name)).unwrap_or_default();
                format!("{}{trade} {company}", p.role.label())
            }
            Some(o) => o.name(),
            None => String::new(),
        };
        if name.trim().is_empty() {
            format!("{} {}", id.kind().label(), id.number())
        } else {
            format!("{} «{}»", id.kind().label(), name.trim())
        }
    }

    /// The project or the label of the object.
    pub fn holder_label(&self, h: Holder) -> String {
        match h {
            Holder::Project => "Projekt".into(),
            Holder::Object(id) => self.label(id),
        }
    }

    pub fn user_label(&self, u: User) -> String {
        match u {
            User::Head => "Projektkopf".into(),
            User::Object(id) => self.label(id),
        }
    }

    /// Who refers to `id`: the head, objects, and holders of attribute values that point at it or, for an attribute
    /// definition, hold a value of it. Each user once, in order.
    pub fn uses(&self, id: ObjectId) -> Vec<User> {
        let mut out = Vec::new();
        if self.head.refs().contains(&id) {
            out.push(User::Head);
        }
        for (other, o) in self.objects.all() {
            if other != id && o.refs().contains(&id) {
                out.push(User::Object(other));
            }
        }
        for ((holder, attr), v) in &self.values {
            let points_here = matches!(v, Value::Ref(r) if *r == id) || matches!(v, Value::Refs(rs) if rs.contains(&id));
            if (points_here || ObjectId::from(*attr) == id) && *holder != Holder::Object(id) {
                out.push(match holder {
                    Holder::Project => User::Head,
                    Holder::Object(o) => User::Object(*o),
                });
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// The status of a plant: its progress once work started, else ordered or offered when an order or a sent offer
    /// covers it.
    pub fn plant_status(&self, plant: Id<Plant>) -> Option<PlantStatus> {
        let p = self.objects.plants.get(plant)?;
        Some(match p.progress {
            Progress::Commissioned => PlantStatus::Commissioned,
            Progress::InProgress => PlantStatus::InProgress,
            Progress::Planned if self.objects.orders.iter().any(|(_, o)| o.status != OrderStatus::Cancelled && o.plants.contains(&plant)) => PlantStatus::Ordered,
            Progress::Planned if self.objects.offers.iter().any(|(_, o)| matches!(o.status, OfferStatus::Sent | OfferStatus::Accepted) && o.covers(plant)) => PlantStatus::Offered,
            Progress::Planned => PlantStatus::Planned,
        })
    }

    /// Applies `edit`. When it would break an invariant, nothing changes and the error says why.
    pub fn apply(&mut self, edit: &Edit) -> Result<Applied, EditError> {
        let (undo, new) = self.change(edit)?;
        if let Err(e) = invariants::check(self) {
            self.roll_back(undo);
            return Err(e);
        }
        Ok(Applied { new, delta: self.delta_of(undo) })
    }

    /// Takes back what `delta` did, where it is still as `delta` left it.
    pub fn revert(&mut self, delta: &Delta) -> Result<Merged, EditError> {
        self.merge(delta, false)
    }

    /// Does again what `delta` did, where it is still as before `delta`.
    pub fn reapply(&mut self, delta: &Delta) -> Result<Merged, EditError> {
        self.merge(delta, true)
    }

    /// Moves every part of `delta` from one side to the other where it still is on the first; all or nothing.
    fn merge(&mut self, delta: &Delta, forward: bool) -> Result<Merged, EditError> {
        let saved = self.clone();
        let mut m = Merged::default();
        for (id, before, after) in &delta.objects {
            let (from, to) = pick(forward, before, after);
            if &self.objects.object(*id) == from {
                self.objects.put(*id, to.clone());
                m.applied += 1;
            } else {
                m.kept += 1;
            }
        }
        for (id, (before, after)) in &delta.planning {
            let (from, to) = pick(forward, before, after);
            if m.kept > 0 || self.planning.items.get(id) != from.as_ref() {
                *self = saved;
                return Err(EditError::Broken(format!("{id}: Planung oder zugeordnete Objekte inzwischen geändert.")));
            }
            if let Some(item) = to {
                self.planning.items.insert(id.clone(), item.clone());
            } else {
                self.planning.items.remove(id);
            }
            m.applied += 1;
        }
        if let Some((before, after)) = &delta.head {
            let (from, to) = pick(forward, before, after);
            if &self.head == from {
                self.head = to.clone();
                m.applied += 1;
            } else {
                m.kept += 1;
            }
        }
        for (key, before, after) in &delta.values {
            let (from, to) = pick(forward, before, after);
            if self.values.get(key) == from.as_ref() {
                match to {
                    Some(v) => self.values.insert(*key, v.clone()),
                    None => self.values.remove(key),
                };
                m.applied += 1;
            } else {
                m.kept += 1;
            }
        }
        if let Err(e) = invariants::check(self) {
            *self = saved;
            return Err(e);
        }
        Ok(m)
    }

    /// The delta of a step that just went through, from what it takes to roll it back.
    fn delta_of(&self, undo: Undo) -> Delta {
        let mut d = Delta::default();
        match undo {
            Undo::Unadd(id) => d.objects.push((id, None, self.objects.object(id))),
            Undo::Put(id, old) => d.objects.push((id, Some(old), self.objects.object(id))),
            Undo::Restore(id, old, values) => {
                d.objects.push((id, Some(old), None));
                d.values.extend(values.into_iter().map(|(k, v)| (k, Some(v), None)));
            }
            Undo::Head(old) => d.head = Some((old, self.head.clone())),
            Undo::Value(key, old) => d.values.push((key, old, self.values.get(&key).cloned())),
        }
        d
    }

    fn change(&mut self, edit: &Edit) -> Result<(Undo, Option<ObjectId>), EditError> {
        Ok(match edit {
            Edit::Add(o) => {
                let id = self.objects.insert(o.clone());
                (Undo::Unadd(id), Some(id))
            }
            Edit::Set(id, o) => {
                if o.kind() != id.kind() {
                    return Err(EditError::WrongKind { id: *id, given: o.kind() });
                }
                let old = self.objects.get(*id).ok_or(EditError::Missing(*id))?;
                self.check_change(*id, old, o.as_ref())?;
                let old = self.objects.replace(*id, o.clone()).ok_or(EditError::Missing(*id))?;
                (Undo::Put(*id, old), None)
            }
            Edit::Remove(id) => {
                if !self.objects.contains(*id) {
                    return Err(EditError::Missing(*id));
                }
                let users = self.uses(*id);
                if !users.is_empty() {
                    let users = users.into_iter().map(|u| (u, self.user_label(u))).collect();
                    return Err(EditError::InUse { object: *id, name: self.label(*id), users });
                }
                let held: Vec<_> = self.values.keys().filter(|(holder, _)| *holder == Holder::Object(*id)).copied().collect();
                let values = held.into_iter().filter_map(|k| self.values.remove(&k).map(|v| (k, v))).collect();
                let old = self.objects.remove(*id).ok_or(EditError::Missing(*id))?;
                (Undo::Restore(*id, old, values), None)
            }
            Edit::SetHead(h) => (Undo::Head(std::mem::replace(&mut self.head, h.clone())), None),
            Edit::SetValue { on, attribute, value } => {
                for id in on.object().into_iter().chain([ObjectId::from(*attribute)]) {
                    if !self.objects.contains(id) {
                        return Err(EditError::Missing(id));
                    }
                }
                let key = (*on, *attribute);
                let old = match value {
                    Some(v) => self.values.insert(key, v.clone()),
                    None => self.values.remove(&key),
                };
                (Undo::Value(key, old), None)
            }
        })
    }

    /// Rules on the change itself, beside the invariants of the result: a sent offer is frozen.
    fn check_change(&self, id: ObjectId, old: ObjectRef<'_>, new: ObjectRef<'_>) -> Result<(), EditError> {
        if let (ObjectRef::Offer(a), ObjectRef::Offer(b)) = (old, new) {
            if !a.status.may_become(b.status) {
                return Err(EditError::Broken(format!("{} kann nicht von «{}» zu «{}» wechseln.", self.label(id), a.status.label(), b.status.label())));
            }
            let same_but_status = crate::Offer { status: a.status, ..b.clone() } == *a;
            if a.status != OfferStatus::Draft && !same_but_status {
                return Err(EditError::Broken(format!("{} ist versandt und eingefroren; nur der Status kann noch ändern. Für Änderungen eine neue Version anlegen.", self.label(id))));
            }
        }
        Ok(())
    }

    fn roll_back(&mut self, undo: Undo) {
        match undo {
            Undo::Unadd(id) => self.objects.unadd(id),
            Undo::Put(id, old) => {
                self.objects.replace(id, old);
            }
            Undo::Restore(id, old, values) => {
                self.objects.restore(id, old);
                self.values.extend(values);
            }
            Undo::Head(h) => self.head = h,
            Undo::Value(key, old) => {
                match old {
                    Some(v) => self.values.insert(key, v),
                    None => self.values.remove(&key),
                };
            }
        }
    }
}

/// `(from, to)` of a change: before to after, or back.
fn pick<T>(forward: bool, before: T, after: T) -> (T, T) {
    if forward {
        (before, after)
    } else {
        (after, before)
    }
}
