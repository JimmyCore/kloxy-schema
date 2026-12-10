//! The project: head, objects and attribute values, changed only through operations.

use crate::edit::User;
use crate::kinds::{Object, ObjectId, ObjectRef, Tables};
use crate::{invariants, Applied, AttributeDef, Edit, EditError, Head, Id, OfferStatus, OrderStatus, Plant, PlantStatus, Progress, Value};
use std::collections::BTreeMap;

/// A whole project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Project {
    head: Head,
    objects: Tables,
    /// company attribute values, owned by the object that holds them
    values: BTreeMap<(ObjectId, Id<AttributeDef>), Value>,
}

/// What it takes to roll back one operation.
enum Undo {
    Unadd(ObjectId),
    Put(ObjectId, Object),
    Restore(ObjectId, Object, Vec<((ObjectId, Id<AttributeDef>), Value)>),
    Head(Head),
    Value((ObjectId, Id<AttributeDef>), Option<Value>),
}

impl Project {
    pub fn new() -> Project {
        Project::default()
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
    pub fn value(&self, on: ObjectId, attribute: Id<AttributeDef>) -> Option<&Value> {
        self.values.get(&(on, attribute))
    }

    /// Every attribute value: holder, attribute, value.
    pub fn values(&self) -> impl Iterator<Item = (ObjectId, Id<AttributeDef>, &Value)> {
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
            if (points_here || ObjectId::from(*attr) == id) && *holder != id {
                out.push(User::Object(*holder));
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
        Ok(Applied { new })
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
                let held: Vec<_> = self.values.keys().filter(|(holder, _)| holder == id).copied().collect();
                let values = held.into_iter().filter_map(|k| self.values.remove(&k).map(|v| (k, v))).collect();
                let old = self.objects.remove(*id).ok_or(EditError::Missing(*id))?;
                (Undo::Restore(*id, old, values), None)
            }
            Edit::SetHead(h) => (Undo::Head(std::mem::replace(&mut self.head, h.clone())), None),
            Edit::SetValue { on, attribute, value } => {
                for id in [*on, ObjectId::from(*attribute)] {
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
