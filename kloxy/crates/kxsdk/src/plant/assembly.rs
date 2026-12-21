//! Resolve approved equipment interfaces independently of catalogue and sheet order.
use super::generate::Origin;
use kxcatalog::{equipment::Role, Typical};
use kxproject::{ObjectId, Project};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// An individually documented field path. A bundle alone cannot justify a pin.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldPath {
    pub core: String,
    pub terminal: Option<String>,
    pub shielded: Option<bool>,
    #[serde(default)]
    pub reserves: BTreeSet<String>,
}

impl FieldPath {
    pub fn terminal(&self, model: &kxmodel::Sheet, devices: &kxmodel::Devices, pin: kxmodel::ElementId, owns: impl Fn(&kxmodel::Placement) -> bool) -> Result<kxmodel::ElementId, String> {
        let field = self;
        if field.core.trim().is_empty() || field.reserves.contains(&field.core) {
            return Err("Einzelader fehlt oder ist reserviert.".into());
        }
        let (device, index) = model.devices.iter().filter(|d| owns(d)).find_map(|d| d.pins.iter().position(|p| p.id == pin).map(|i| (d, i))).ok_or("Geräteanschluss fehlt.")?;
        let outer = kxmodel::termplan::PinAt { placement: device.placement.ok_or("Feldgerät fehlt.")?, index };
        let mut matching = kxmodel::termplan::terminal_links(model).into_iter().filter(|(_, links)| links.outer == Some(outer));
        let (Some((terminal, links)), None) = (matching.next(), matching.next()) else { return Err("Klemmenweg fehlt oder ist mehrdeutig.".into()) };
        let core = links.cable.ok_or("Kabelader fehlt.")?;
        let placed = |id| model.devices.iter().find(|d| owns(d) && d.placement == Some(id));
        let wire = placed(core.placement).and_then(|d| d.pins.get(core.index)).ok_or("Ader gehört nicht zum Abgang.")?;
        let term = placed(terminal).and_then(|d| d.pins.first()).ok_or("Klemme gehört nicht zum Abgang.")?;
        if wire.name.trim() != field.core || field.terminal.as_ref().is_some_and(|n| n != term.name.trim()) {
            return Err("Ader oder Klemmenanschluss stimmt nicht.".into());
        }

        let cable = devices.cable_of(core.placement).ok_or("Kabelzuordnung fehlt.")?;
        if field.shielded.is_some_and(|required| cable.attrs.shielded.as_ref().map(|v| v.value) != Some(required)) {
            return Err("Schirmangabe fehlt oder weicht ab.".into());
        }
        let spare = |name: &str| cable.cores.iter().any(|c| c.name == name && c.usage.as_ref().is_some_and(|u| u.value == kxmodel::CoreUse::Spare));
        if spare(&field.core) || field.reserves.iter().any(|name| !spare(name)) {
            return Err("Reserveader prüfen.".into());
        }
        Ok(term.id)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Circuit {
    pub id: String,
    pub version: u32,
    pub reviewed_by: String,
    pub ends: Vec<Port>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Port {
    pub plant: String,
    pub equipment: String,
    pub role: Role,
    pub variant: String,
    pub example: String,
    pub part: String,
    pub point: String,
    pub field: Option<FieldPath>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct End {
    pub field: Option<FieldPath>,
    pub origin: Origin,
    pub pin: String,
    pub point: String,
    pub plant: String,
    pub example: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Connection {
    pub id: String,
    pub version: u32,
    pub ends: Vec<End>,
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Composition {
    pub connections: Vec<Connection>,
    pub blocked: BTreeMap<String, String>,
}

impl Composition {
    pub fn is_empty(&self) -> bool {
        self.connections.is_empty() && self.blocked.is_empty()
    }
}

fn resolve(project: &Project, types: &[Typical], scope: &BTreeSet<ObjectId>, port: &Port) -> Result<End, String> {
    let data = project.objects();
    let mut found = data.aggregates.iter().filter(|(id, a)| scope.contains(&ObjectId::Aggregate(*id)) && a.tag() == port.equipment && data.plants.get(a.plant).is_some_and(|p| p.code == port.plant));
    let (Some((id, a)), None) = (found.next(), found.next()) else { return Err(format!("{}.{} fehlt oder ist mehrdeutig.", port.plant, port.equipment)) };
    let i = a.interface.as_ref().ok_or("Freigegebene Schnittstelle fehlt.")?;
    let variant = if a.connection == kxproject::Connection::Bus { "bus" } else { "wired" };
    if i.role != port.role || i.variant != port.variant || variant != port.variant || i.example != port.example || i.reviewed_by.trim().is_empty() || i.example.trim().is_empty() {
        return Err(format!("{} · Rolle, Variante oder Prüfmuster passt nicht.", port.equipment));
    }
    let mut matching = types.iter().filter(|t| t.meta.id == i.typical);
    let (Some(t), None) = (matching.next(), matching.next()) else { return Err("Baustein fehlt oder ist mehrdeutig.".into()) };
    if !i.matches_typical(t, &a.aggregate_type) || t.parts_for(&BTreeMap::new())?.iter().filter(|p| p.key == port.part).count() != 1 {
        return Err(format!("{} · Bausteinversion oder Teil fehlt.", port.part));
    }
    let pin = i.pins.get(&port.point).filter(|p| !p.trim().is_empty()).ok_or("Anschluss ist nicht belegt.")?;
    Ok(End {
        field: port.field.clone(),
        origin: Origin { aggregate: ObjectId::Aggregate(id), typical: i.typical.clone(), version: i.typical_version, part: port.part.clone() },
        pin: pin.clone(),
        point: port.point.clone(),
        plant: port.plant.clone(),
        example: port.example.clone(),
    })
}

pub fn compose(project: &Project, types: &[Typical], scope: &BTreeSet<ObjectId>, plant: &str, circuits: &[Circuit]) -> Composition {
    let mut out = Composition::default();
    let mut claims: BTreeMap<_, BTreeSet<String>> = BTreeMap::new();
    let mut ids = BTreeSet::new();
    for circuit in circuits.iter().filter(|c| c.ends.iter().any(|e| e.plant == plant)) {
        let id = &circuit.id;
        if !ids.insert(id) || id.trim().is_empty() || circuit.version == 0 || circuit.reviewed_by.trim().is_empty() || circuit.ends.len() < 2 {
            out.blocked.insert(id.clone(), "Verbindung unvollständig, doppelt oder ungeprüft.".into());
            continue;
        }
        let mut ends = Vec::new();
        for port in &circuit.ends {
            match resolve(project, types, scope, port) {
                Ok(end) => ends.push(end),
                Err(reason) => {
                    out.blocked
                        .entry(id.clone())
                        .and_modify(|e| {
                            if reason < *e {
                                e.clone_from(&reason)
                            }
                        })
                        .or_insert(reason);
                }
            }
        }
        ends.sort();
        for e in &ends {
            if !claims.entry((e.origin.clone(), e.pin.clone())).or_default().insert(id.clone()) {
                out.blocked.insert(id.clone(), "Doppelter Anschluss.".into());
            }
        }
        out.connections.push(Connection { id: id.clone(), version: circuit.version, ends });
    }
    for group in claims.values().filter(|g| g.len() > 1) {
        for id in group {
            out.blocked.insert(id.clone(), "Anschluss ist mehreren Verbindungen zugeordnet.".into());
        }
    }
    out.connections.retain(|c| !out.blocked.contains_key(&c.id));
    out.connections.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

#[test]
fn stable_across_plants_and_rejects_incompatible_roles() {
    use crate::plant::sheet_plan::tests::{catalog, project, pump_typical};
    use kxproject::{Edit, Object};
    let mut p = project(&catalog(1), &["H02", "H01"]);
    let mut t = pump_typical();
    t.meta.version = 2;
    t.meta.status = kxcatalog::Status::Released;
    t.binds[0].variant = "wired".into();
    let aggregates = p.objects().aggregates.iter().filter(|(_, a)| a.code == "PU").map(|(id, a)| (ObjectId::from(id), a.clone())).collect::<Vec<_>>();
    let mut scope = BTreeSet::new();
    for (id, mut a) in aggregates {
        scope.insert(id);
        a.interface = Some(Box::new(kxcatalog::equipment::Interface {
            role: Role::Pump,
            type_version: 1,
            typical: "pump".into(),
            typical_version: 2,
            variant: "wired".into(),
            article_version: 1,
            example: "pair".into(),
            reviewed_by: "Reviewer".into(),
            pins: BTreeMap::from([("R".into(), "14".into()), ("B".into(), "13".into())]),
            ports: vec![],
            ranges: BTreeMap::new(),
        }));
        p.apply(&Edit::Set(id, Object::Aggregate(a))).unwrap();
    }
    let port = |plant: &str, point: &str| Port {
        field: None,
        plant: plant.into(),
        equipment: "PU001".into(),
        role: Role::Pump,
        variant: "wired".into(),
        example: "pair".into(),
        part: "motor".into(),
        point: point.into(),
    };
    let mut links = vec![
        Circuit { id: "return".into(), version: 1, reviewed_by: "Reviewer".into(), ends: vec![port("H01", "R"), port("H02", "B")] },
        Circuit { id: "supply".into(), version: 1, reviewed_by: "Reviewer".into(), ends: vec![port("H01", "B"), port("H02", "R")] },
    ];
    let run = |links: &[Circuit]| compose(&p, std::slice::from_ref(&t), &scope, "H01", links);
    let first = run(&links);
    assert_eq!(first.connections.len(), 2, "{first:?}");
    links.reverse();
    links[0].ends.reverse();
    assert_eq!(run(&links), first);
    links[0].ends[0].role = Role::Fan;
    let blocked = run(&links);
    assert_eq!(blocked.connections.len(), 1);
    assert!(blocked.blocked.contains_key("supply"));
    links[0].ends[0] = port("H02", "B");
    assert!(run(&links).connections.is_empty());
}
