//! Authored requirements are kept independently of the generator's arguments.
use kxsdk::api::tools::ExpectedDevice;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Request,
    Clause,
    Company,
    Protected,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Requirement {
    /// Ordered physical pins, including terminal sides and sheet continuations.
    Path {
        pins: Vec<kxsdk::api::tools::Endpoint>,
        forbidden: bool,
    },
    Medium {
        aggregate: kxproject::ObjectId,
        page: i64,
        port: u32,
        peer: u32,
        medium: String,
    },
    Binding {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        station: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slot: Option<u16>,
        point: kxproject::ObjectId,
        key: String,
        address: String,
        bus: Option<String>,
    },
    Switching {
        contact: i64,
        coil: i64,
        actuated: bool,
        energized: bool,
    },
    Placement(ExpectedDevice),
    Circuit(ExpectedDevice),
    Unresolved(String),
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Clause {
    pub origin: Origin,
    pub reference: String,
    pub requirement: Requirement,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub plants: BTreeSet<String>,
    pub clauses: Vec<Clause>,
    pub revision: String,
}

impl Intent {
    pub fn reconcile(&self, codes: &[String], revision: &str, expected: &mut Vec<ExpectedDevice>) -> Result<(), String> {
        if self.revision.is_empty() || revision != self.revision {
            return Err("Quellen geändert. Auftrag erneut prüfen.".into());
        }
        if self.plants.is_empty() || self.plants != codes.iter().cloned().collect() || !self.clauses.iter().any(|c| c.origin == Origin::Request) {
            return Err("Anlagen oder Auftrag nicht vollständig erfasst.".into());
        }
        let mut merged = expected.clone();
        for clause in &self.clauses {
            if clause.reference.trim().is_empty() {
                return Err("Quellenverweis fehlt.".into());
            }
            let device = match &clause.requirement {
                Requirement::Path { pins, forbidden } => {
                    if pins.len() < 2
                        || pins.len() > 128
                        || (*forbidden && pins.len() != 2)
                        || pins.iter().any(|p| p.pin.trim().is_empty() || p.tag.trim().is_empty())
                        || pins.iter().collect::<BTreeSet<_>>().len() != pins.len()
                    {
                        return Err(format!("{} · Anschlusspfad ungültig.", clause.reference));
                    }
                    continue;
                }
                Requirement::Binding { station, slot, bus, .. } if (station.is_none() && slot.is_some()) || (bus.is_some() && station.is_some()) => {
                    return Err("Widersprüchliche Stationsvorgabe.".into())
                }
                Requirement::Medium { .. } | Requirement::Binding { .. } | Requirement::Switching { .. } => continue,
                Requirement::Unresolved(reason) => return Err(format!("{} · {reason}", clause.reference)),
                Requirement::Circuit(d) if d.links.is_empty() && d.assignments.is_empty() && d.forbidden.is_empty() => return Err(format!("{} · Verbindungsvorgabe fehlt.", clause.reference)),
                Requirement::Placement(d) | Requirement::Circuit(d) => d,
            };
            device.validate()?;
            if device.source != clause.reference {
                return Err(format!("{} · Quellenverweis stimmt nicht überein.", clause.reference));
            }
            for other in &merged {
                if conflict(device, other) {
                    return Err(format!("{} und {} widersprechen sich.", device.source, other.source));
                }
            }
            if !merged.contains(device) {
                merged.push(device.clone());
            }
        }
        *expected = merged;
        Ok(())
    }
}

fn conflict(a: &ExpectedDevice, b: &ExpectedDevice) -> bool {
    if a.assignments.iter().any(|(k, v)| b.assignments.get(k).is_some_and(|w| w != v)) {
        return true;
    }
    if a.page != b.page || a.tag != b.tag {
        return false;
    }
    a.symbol != b.symbol
        || a.at.zip(b.at).is_some_and(|(x, y)| x != y)
        || a.label.as_ref().zip(b.label.as_ref()).is_some_and(|(x, y)| x != y)
        || [(a, b), (b, a)].iter().any(|(x, y)| {
            x.links.iter().any(|(pin, ends)| {
                y.links.get(pin).is_some_and(|other| other.len() != ends.len() || ends.iter().any(|e| !other.contains(e)))
                    || y.forbidden.get(pin).is_some_and(|bad| ends.iter().any(|e| bad.contains(e)))
            })
        })
}

#[test]
fn reopened_intent_keeps_the_destination_and_blocks_conflicting_evidence() {
    let device: ExpectedDevice = serde_json::from_value(serde_json::json!({"source":"brief","page":1,"tag":"K1","symbol":"coil","links":{"A1":[{"page":1,"tag":"S3","pin":"2"}]}})).unwrap();
    let codes = ["H01".to_string()];
    let original =
        Intent { plants: codes.clone().into(), revision: "a".into(), clauses: vec![Clause { origin: Origin::Request, reference: "brief".into(), requirement: Requirement::Circuit(device.clone()) }] };
    let intent: Intent = serde_json::from_slice(&serde_json::to_vec(&original).unwrap()).unwrap();
    let mut placement = device.clone();
    placement.links.clear();
    let mut supplied = vec![placement.clone()];
    intent.reconcile(&codes, "a", &mut supplied).unwrap();
    assert!(supplied.contains(&device));
    assert!(intent.reconcile(&codes, "b", &mut supplied).is_err());
    placement.links.insert("A1".into(), vec![]);
    assert!(intent.reconcile(&codes, "a", &mut vec![placement.clone()]).is_err());
    placement.links.clear();
    let mut only = intent;
    only.clauses[0].requirement = Requirement::Placement(placement);
    only.reconcile(&codes, "a", &mut vec![]).unwrap();
}
