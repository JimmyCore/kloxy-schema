//! What must hold for every project after every operation: every reference points at an object of the right kind,
//! keys name one object, the building structure nests, a sent offer states all its values, an order rests on an
//! accepted offer, attribute values fit their definition. [`crate::Project::apply`] runs it and rolls back a step that
//! breaks it, so it is the one place for these rules.

use crate::kinds::{Linked as _, ObjectId, ObjectKind, ObjectRef};
use crate::{EditError, OfferStatus, OrderKind, Project, SpaceKind, ValueType};
use std::collections::HashMap;

/// The first broken rule.
pub fn check(p: &Project) -> Result<(), EditError> {
    p.planning.validate(p).map_err(EditError::Broken)?;
    for r in p.head().refs() {
        if !p.objects().contains(r) {
            return Err(EditError::Dangling { from: "Der Projektkopf".into(), to: r });
        }
    }
    if let Some(site) = p.head().site.and_then(|s| p.objects().spaces.get(s)) {
        if site.kind != SpaceKind::Site {
            return Err(EditError::Broken(format!("Das Areal des Projekts muss ein Areal sein, «{}» ist ein {}.", site.code, site.kind.label())));
        }
    }
    let mut keys: HashMap<(ObjectKind, String), ObjectId> = HashMap::new();
    for (id, o) in p.objects().all() {
        for r in o.refs() {
            if !p.objects().contains(r) {
                return Err(EditError::Dangling { from: p.label(id), to: r });
            }
        }
        object(p, id, o)?;
        if let Some(key) = o.unique_key() {
            if let Some(prev) = keys.insert((id.kind(), key), id) {
                return Err(duplicate(p, id, prev, o));
            }
        }
    }
    // a plant code names one plant in each schematic, or in the whole project
    let scope = p.head().plant_scope;
    if let Some(c) = p.plant_clashes(scope).first() {
        let where_ = if scope == crate::PlantScope::Project { "im Projekt (Anlagenkennzeichen gelten im ganzen Projekt)" } else { "im selben Schema" };
        return Err(EditError::Broken(format!("Die Anlage {c} gibt es zweimal {where_}.")));
    }
    values(p)
}

fn duplicate(p: &Project, id: ObjectId, prev: ObjectId, o: ObjectRef<'_>) -> EditError {
    if let ObjectRef::Cabinet(c) = o {
        let place = p.objects().locations.get(c.location).map(|l| l.designation()).unwrap_or_default();
        return EditError::Broken(format!("Am Ort {place} steht schon {}.", p.label(prev)));
    }
    EditError::Duplicate { name: p.label(id), existing: p.label(prev) }
}

/// Rules of one object against the rest of the project.
fn object(p: &Project, id: ObjectId, o: ObjectRef<'_>) -> Result<(), EditError> {
    let t = p.objects();
    let broken = |text: String| Err(EditError::Broken(text));
    match o {
        ObjectRef::ProjectArticle(a) => {
            if a.article.trim().is_empty() && a.text.trim().is_empty() {
                return broken(format!("{}: ein Projektartikel braucht einen Artikel oder einen Text.", p.label(id)));
            }
            if a.quantity.is_nan() || a.quantity <= 0.0 {
                return broken(format!("{}: die Menge muss grösser als 0 sein.", p.label(id)));
            }
        }
        ObjectRef::DataPoint(d) => {
            if d.aggregate.trim().is_empty() || d.number == 0 {
                return broken(format!("{}: ein Datenpunkt braucht ein Aggregat und eine Nummer ab 1.", p.label(id)));
            }
            if d.io != crate::IoKind::Bus && d.io != d.function.io() {
                return broken(format!("{}: {} braucht {} oder einen Buswert, nicht {}.", p.label(id), d.function.label(), d.function.io().code(), d.io.code()));
            }
            if d.device.is_some() && d.io != crate::IoKind::Bus {
                return broken(format!("{}: ein Wert am Busgerät ist ein Buswert, kein {}.", p.label(id), d.io.code()));
            }
        }
        ObjectRef::Aggregate(a) => {
            if a.code.trim().is_empty() || a.number.trim().is_empty() {
                return broken(format!("{}: ein Aggregat braucht einen Code und eine Nummer (PU001).", p.label(id)));
            }
        }
        ObjectRef::Station(s) => {
            for (i, port) in s.ports.iter().enumerate() {
                if port.name.trim().is_empty() || s.ports[..i].iter().any(|q| q.name == port.name) {
                    return broken(format!("{}: jede Schnittstelle braucht einen eigenen Namen.", p.label(id)));
                }
            }
        }
        ObjectRef::BusSegment(s) => {
            if s.master_station.is_some() && s.master_gateway.is_some() {
                return broken(format!("{}: ein Segment hat entweder eine Station oder ein Gateway als Master.", p.label(id)));
            }
            if s.length_m.is_some_and(|l| l.is_nan() || l < 0.0) {
                return broken(format!("{}: die Länge darf nicht negativ sein.", p.label(id)));
            }
        }
        ObjectRef::BusDevice(d) => {
            if d.position > 0 && d.segment.is_none() {
                return broken(format!("{}: eine Stelle in der Linie braucht ein Segment.", p.label(id)));
            }
        }
        ObjectRef::Network(n) => {
            if n.vlan.is_some_and(|v| v == 0 || v > 4094) {
                return broken(format!("{}: ein VLAN liegt zwischen 1 und 4094.", p.label(id)));
            }
        }
        ObjectRef::Consumer(c) => {
            if c.power_kw.is_some_and(|w| w.is_nan() || w <= 0.0) {
                return broken(format!("{}: die Leistung muss grösser als 0 sein.", p.label(id)));
            }
        }
        ObjectRef::FieldCable(c) => {
            if c.from.object.is_some() && c.from.object == c.to.object && c.from.terminal == c.to.terminal {
                return broken(format!("{}: Anfang und Ende sind dasselbe.", p.label(id)));
            }
        }
        ObjectRef::Space(s) => {
            let parent = s.parent.and_then(|x| t.spaces.get(x)).map(|x| x.kind);
            if !s.kind.may_lie_in(parent) {
                let where_ = match (s.parent, parent) {
                    (Some(x), Some(k)) => format!("in {} ({})", p.label(x.into()), k.label()),
                    _ => "zuoberst".into(),
                };
                return broken(format!("{} ({}) kann nicht {where_} liegen.", p.label(id), s.kind.label()));
            }
        }
        ObjectRef::Cabinet(c) => {
            if let Some(l) = t.locations.get(c.location) {
                if l.level != crate::LocationLevel::Place {
                    return broken(format!("{} steht an einem Ort (+), nicht an {}.", p.label(id), l.designation()));
                }
            }
        }
        ObjectRef::Party(x) => {
            for c in &x.contacts {
                if let Some(person) = t.people.get(*c) {
                    if person.company.is_some_and(|pc| pc != x.company) {
                        return broken(format!("{} gehört nicht zu {}.", p.label((*c).into()), p.label(x.company.into())));
                    }
                }
            }
        }
        ObjectRef::Plant(x) => {
            if let ObjectId::Plant(plant) = id {
                for f in &x.description.functions {
                    use crate::feedback::Delay;
                    if f.clauses.iter().any(|c| matches!(c.delay, Some(Delay::Milliseconds(0) | Delay::Seconds(0) | Delay::Minutes(0)))) {
                        return Err(EditError::Broken("Verzögerung muss positiv sein.".into()));
                    }
                    if f.clauses.iter().flat_map(crate::feedback::Clause::points).any(|id| p.objects().data_points.get(id).is_none_or(|v| v.plant != plant)) {
                        return Err(EditError::Broken("Funktionssignal fehlt oder ist anlagenfremd.".into()));
                    }
                    if let Some(feedback) = &f.feedback {
                        feedback.validate(p, plant).map_err(EditError::Broken)?;
                    }
                }
            }
            for (i, a) in x.scopes.iter().enumerate() {
                if x.scopes[..i].iter().any(|b| b.scope == a.scope) {
                    return broken(format!("{}: «{}» ist zweimal vergeben.", p.label(id), a.scope.label()));
                }
            }
            for (i, d) in x.devices.iter().enumerate() {
                if d.tag.trim().is_empty() {
                    return broken(format!("{}: ein Gerät mit eigenen Leistungen braucht sein Kennzeichen.", p.label(id)));
                }
                if x.devices[..i].iter().any(|e| e.tag == d.tag) {
                    return broken(format!("{}: das Gerät -{} steht zweimal.", p.label(id), d.tag));
                }
                for (j, a) in d.scopes.iter().enumerate() {
                    if d.scopes[..j].iter().any(|b| b.scope == a.scope) {
                        return broken(format!("{} -{}: «{}» ist zweimal vergeben.", p.label(id), d.tag, a.scope.label()));
                    }
                }
            }
        }
        ObjectRef::Offer(x) => {
            if x.status != OfferStatus::Draft && !x.is_frozen() {
                return broken(format!("{} ist {}, aber nicht alle Mengen und Preise sind festgehalten.", p.label(id), x.status.label().to_lowercase()));
            }
        }
        ObjectRef::Order(x) => {
            if (x.kind == OrderKind::ChangeOrder) != x.parent.is_some() {
                let text = if x.parent.is_some() { "Nur ein Nachtrag gehört zu einem anderen Auftrag." } else { "Ein Nachtrag gehört zu einem Auftrag." };
                return broken(format!("{}: {text}", p.label(id)));
            }
            let mut seen = 0;
            let mut up = x.parent;
            while let Some(u) = up {
                seen += 1;
                if ObjectId::from(u) == id || seen > t.orders.len() {
                    return broken(format!("{}: die Nachträge bilden einen Kreis.", p.label(id)));
                }
                up = t.orders.get(u).and_then(|o| o.parent);
            }
            if let Some(offer) = x.offer.and_then(|o| t.offers.get(o).map(|v| (o, v))) {
                if offer.1.status != OfferStatus::Accepted {
                    return broken(format!("{} beruht auf {}, die nicht angenommen ist.", p.label(id), p.label(offer.0.into())));
                }
                if offer.1.customer != x.customer {
                    return broken(format!("{} hat einen anderen Kunden als {}.", p.label(id), p.label(offer.0.into())));
                }
            }
        }
        ObjectRef::Document(x) => {
            if x.sheet.is_some() && x.schematic.is_none() {
                return broken(format!("{}: ein Blatt gehört zu einem Schema.", p.label(id)));
            }
        }
        ObjectRef::AttributeDef(x) => {
            if matches!(&x.value_type, ValueType::Choice(o) if o.is_empty()) {
                return broken(format!("{}: eine Auswahl braucht mindestens einen Wert.", p.label(id)));
            }
        }
        ObjectRef::Location(l) => {
            if let Some(w) = l.within.and_then(|w| t.locations.get(w)) {
                if l.level != crate::LocationLevel::Place || w.level != crate::LocationLevel::Higher {
                    return broken(format!("{}: nur ein Ort (+) liegt in einem übergeordneten Ort (++), nicht in {}.", p.label(id), w.designation()));
                }
            }
        }
        ObjectRef::Schematic(s) => {
            let mut placed = std::collections::BTreeSet::new();
            for m in &s.article_mappings {
                if s.format != crate::SchematicFormat::Kloxy
                    || !placed.insert(m.placement)
                    || m.article.trim().is_empty()
                    || m.symbol.trim().is_empty()
                    || m.version == 0
                    || m.facts.is_empty()
                    || m.sources.is_empty()
                    || m.sources.iter().any(|r| r.observation().variant != m.variant || r.reviewer().is_none_or(|who| who.trim().is_empty()))
                {
                    return broken(format!("{}: Artikelzuordnung unvollständig oder doppelt.", p.label(id)));
                }
            }
            let path = s.file();
            if !path.is_empty() {
                if let Some((other, _)) = t.schematics.iter().find(|(o, x)| ObjectId::from(*o) != id && x.file().eq_ignore_ascii_case(&path)) {
                    return broken(format!("{} und {} zeigen auf dieselbe Datei {path}.", p.label(other.into()), p.label(id)));
                }
            }
        }
        ObjectRef::Company(_) | ObjectRef::Person(_) | ObjectRef::Trade(_) | ObjectRef::Issue(_) => {}
    }
    Ok(())
}

/// Every attribute value sits on the project or an existing object, as its definition says, and fits its type.
fn values(p: &Project) -> Result<(), EditError> {
    for (holder, attr, v) in p.values() {
        let Some(def) = p.objects().attributes.get(attr) else {
            return Err(EditError::Dangling { from: p.holder_label(holder), to: attr.into() });
        };
        if let Some(o) = holder.object().filter(|o| !p.objects().contains(*o)) {
            return Err(EditError::Dangling { from: p.label(attr.into()), to: o });
        }
        if !def.applies_to.holds(holder) {
            return Err(EditError::Broken(format!("Das Merkmal «{}» gilt für {}, nicht für {}.", def.name(), def.applies_to.label(), p.holder_label(holder))));
        }
        if !def.value_type.accepts(v) {
            return Err(EditError::Broken(format!("{}: «{}» erwartet {}.", p.holder_label(holder), def.name(), def.value_type.label())));
        }
        let targets = match v {
            crate::Value::Ref(r) => vec![*r],
            crate::Value::Refs(rs) => rs.clone(),
            _ => Vec::new(),
        };
        for r in targets {
            if !p.objects().contains(r) {
                return Err(EditError::Dangling { from: p.holder_label(holder), to: r });
            }
        }
    }
    Ok(())
}
