//! Commissioning records stay with their plant. A changed test definition invalidates its result.
use crate::{Id, Plant, Project};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Open,
    Passed,
    Failed,
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultRow {
    pub state: State,
    pub actual: String,
    pub tester: String,
    pub date: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Test {
    pub id: String,
    pub subject: String,
    pub action: String,
    pub expected: String,
    pub definition: String,
    pub result: ResultRow,
    pub outdated: bool,
}

impl Test {
    fn same_requirement(&self, other: &Self) -> bool {
        self.subject == other.subject && self.action == other.action && self.expected == other.expected && self.definition == other.definition
    }
}

pub type Records = BTreeMap<String, Test>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Protocol {
    pub project: String,
    pub baseline: String,
    pub plant: Id<Plant>,
    pub code: String,
    pub name: String,
    pub tests: Vec<Test>,
}

impl Protocol {
    pub fn ready(&self) -> bool {
        !self.tests.is_empty() && self.tests.iter().all(|t| t.result.state == State::Passed && !t.outdated)
    }

    /// Reconcile by stable ID, never by row order. Reject a stale or partial return as one unit.
    pub fn reconcile(&self, returned: Self) -> Result<Records, String> {
        if self.baseline != returned.baseline
            || self.project != returned.project
            || self.plant != returned.plant
            || self.code != returned.code
            || self.name != returned.name
            || self.tests.len() != returned.tests.len()
        {
            return Err("Prüfprotokoll gehört zu einem anderen Anlagenstand.".into());
        }
        let mut rows: Records = returned.tests.into_iter().map(|t| (t.id.clone(), t)).collect();
        for current in &self.tests {
            let t = rows.get_mut(&current.id).ok_or("Prüfpunkt fehlt oder ist doppelt.")?;
            if !t.same_requirement(current) {
                return Err(format!("{} hat sich geändert. Protokoll neu erstellen.", current.subject));
            }
            let r = &t.result;
            if r.state != State::Open
                && (r.tester.trim().is_empty()
                    || r.actual.trim().is_empty()
                    || serde_json::from_value::<crate::Date>(serde_json::Value::String(r.date.clone())).is_err()
                    || (r.state == State::Failed && r.note.trim().is_empty()))
            {
                return Err(format!("{}: Prüfer, Datum, Istwert und bei Mängeln eine Notiz angeben.", t.subject));
            }
            t.outdated = current.outdated && r.state == State::Open;
        }
        Ok(rows)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Connection {
    pub station: u32,
    pub slot: u16,
    pub module: String,
    pub channel: String,
    pub device: String,
    pub terminals: Vec<String>,
}

impl Project {
    pub fn protocol(&self, id: Id<Plant>) -> Result<Protocol, String> {
        self.protocol_with_connections(id, &BTreeMap::new())
    }

    /// The drawing supplies the connection of each point. Keep legacy definitions for
    /// unconnected points, and invalidate both point and function tests after rewiring.
    pub fn protocol_with_connections(&self, id: Id<Plant>, connections: &BTreeMap<String, Vec<Connection>>) -> Result<Protocol, String> {
        let plant = self.objects().plants.get(id).ok_or("Anlage fehlt.")?;
        let station = plant.station.and_then(|s| self.objects().stations.get(s)).map(|s| s.bacnet_device);
        let equipment: BTreeMap<_, _> = self.objects().aggregates.iter().filter(|(_, a)| a.plant == id).map(|(_, a)| (a.tag(), a)).collect();
        let contract = |point: &crate::DataPoint| equipment.get(point.aggregate.trim()).map(|a| (&a.article, &a.article_key, &a.interface, &a.connection, &a.aggregate_type, a.type_seen, &a.params));
        let definition = |point: &crate::DataPoint, original: String| -> Result<String, String> {
            let path = connections.get(&point.key(&plant.code));
            let device = contract(point);
            if path.is_none() && station.is_none() && device.is_none() {
                return Ok(original);
            }
            serde_json::to_string(&(original, path, station, device)).map_err(|e| e.to_string())
        };
        let mut tests = Vec::new();
        let mut add = |key: String, subject: String, action: String, expected: String, definition: String| {
            let prior = plant.commissioning.get(&key);
            let mut test = Test { id: key, subject, action, expected, definition, result: ResultRow::default(), outdated: false };
            if let Some(old) = prior {
                if old.same_requirement(&test) {
                    test.result = old.result.clone();
                    test.outdated = old.outdated;
                } else {
                    test.outdated = true;
                }
            }
            tests.push(test);
        };
        for (pid, p) in self.objects().data_points.iter().filter(|(_, d)| d.plant == id) {
            add(
                format!("dp-{}", pid.as_u32()),
                p.key(&plant.code),
                format!("{} · Feldgerät, Kanal und Anzeige vergleichen", p.text),
                format!("{} {} · {} {} · {}", p.io.code(), p.signal, p.bacnet.code(), p.bacnet_instance, p.address),
                definition(p, serde_json::to_string(&(plant.code.as_str(), p)).map_err(|e| e.to_string())?)?,
            );
        }
        let mut keys = std::collections::BTreeSet::new();
        for f in &plant.description.functions {
            if f.key.trim().is_empty() || !keys.insert(&f.key) {
                return Err("Funktionsschlüssel fehlen oder sind doppelt.".into());
            }
            let point = f.point.and_then(|pid| self.objects().data_points.get(pid)).filter(|p| p.plant == id);
            if f.point.is_some() && point.is_none() {
                return Err(format!("{}: Datenpunkt fehlt.", f.key));
            }
            let action = match f.kind {
                crate::functions::Kind::Alarm => "Alarm auslösen und quittieren",
                crate::functions::Kind::Interlock => "Verriegelung auslösen und zurücknehmen",
                crate::functions::Kind::Setpoint => "Sollwert und Grenzen prüfen",
                crate::functions::Kind::Mode => "Betriebsart wechseln",
                crate::functions::Kind::Loop => "Regelabweichung und Reaktion prüfen",
                crate::functions::Kind::Schedule => "Schaltzeiten prüfen",
            };
            add(
                format!("fn-{}", f.key),
                format!("{} · {}", f.key, point.map(|d| d.key(&plant.code)).unwrap_or_default()),
                action.into(),
                self.control_expectation(plant, f, format!("{} {} {} {}", f.text, f.value, f.priority, [f.min, f.max].into_iter().flatten().map(|n| n.to_string()).collect::<Vec<_>>().join(" … ")))?,
                {
                    // Serialize the signal set once. Nested JSON strings grow exponentially with the number of channels.
                    let mut signals = BTreeMap::new();
                    for pid in f.point.into_iter().chain(f.clauses.iter().flat_map(crate::feedback::Clause::points)).chain(f.feedback.iter().flat_map(|v| v.roles().map(|(_, p, _)| p))) {
                        let signal = self.objects().data_points.get(pid).filter(|p| p.plant == id).ok_or("Funktionssignal fehlt oder gehört zu einer anderen Anlage.")?;
                        signals.insert(pid.as_u32(), (signal, contract(signal), connections.get(&signal.key(&plant.code))));
                    }
                    serde_json::to_string(&(&plant.code, f, station, signals)).map_err(|e| e.to_string())?
                },
            );
        }
        let baseline = serde_json::to_string(&plant.commissioning.iter().map(|(id, t)| (id, &t.result)).collect::<Vec<_>>()).map_err(|e| e.to_string())?;
        Ok(Protocol { baseline, project: format!("{} · {}", self.head().number, self.head().name), plant: id, code: plant.code.clone(), name: plant.name.clone(), tests })
    }
}
