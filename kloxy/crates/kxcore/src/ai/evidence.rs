//! Evidence is derived from the same checks as the acceptance gate.
pub mod assertions;
pub mod control;
pub mod functions;
pub mod heating;
mod obligations;
mod path;
mod requirements;
pub mod training;
use crate::docs::trace::Evidence;
use crate::workspace::Workspace;
use kxagents::intent::{Clause, Requirement};
#[cfg(test)]
pub(crate) use path::inspect as inspect_path;
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Clone, Serialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Verified,
    Failed,
    Unverified,
}

#[derive(Clone, Serialize)]
pub struct Finding {
    pub source: kxagents::intent::Origin,
    pub field: &'static str,
    pub reference: String,
    pub objects: Vec<String>,
    pub expected: Requirement,
    pub observed: Value,
    pub status: Status,
    pub reasons: Vec<String>,
    pub action: &'static str,
}

impl Finding {
    fn new(clause: &Clause) -> Self {
        let field = match &clause.requirement {
            Requirement::Binding { .. } => "io.assignment",
            Requirement::Path { .. } => "physical.path",
            Requirement::Medium { .. } => "process.medium",
            Requirement::Placement(_) => "layout.placement",
            Requirement::Circuit(_) => "circuit.links",
            Requirement::Switching { .. } => "control.switching",
            Requirement::Unresolved(_) => "requirements.evidence",
        };
        Self {
            source: clause.origin.clone(),
            field,
            reference: clause.reference.clone(),
            objects: vec![],
            expected: clause.requirement.clone(),
            observed: Value::Null,
            status: Status::Unverified,
            reasons: vec![],
            action: "review",
        }
    }

    fn measured(&mut self, observed: Value, errors: Vec<String>) {
        self.observed = observed;
        self.reasons = errors;
        self.status = if self.reasons.is_empty() { Status::Verified } else { Status::Failed };
        if self.status == Status::Verified {
            self.action = "none";
        }
    }
}

impl Workspace {
    pub fn reviewed_evidence(&mut self, task: u64) -> Vec<Finding> {
        let Some(intent) = self.ai.sessions.iter().find(|s| s.id == task).and_then(|s| s.intent.clone()) else { return vec![] };
        let mut rows = self.check_clauses(&intent.clauses);
        let Some(si) = self.session_index(task) else { return rows };
        let attempts = &self.ai.sessions[si].repair_attempts;
        if attempts.len() < 3 && self.owner_of(si) == task && self.may_call(si, "engineering_repair", &json!({})).is_ok() {
            for (clause, row) in intent.clauses.iter().zip(&mut rows) {
                if row.status != Status::Failed || clause.origin == kxagents::intent::Origin::Protected || attempts.contains(&row.reference) {
                    continue;
                }
                let supported = match &clause.requirement {
                    Requirement::Binding { bus: Some(_), .. } => true,
                    Requirement::Circuit(e) | Requirement::Placement(e) if self.doc.proposal.current.as_ref().is_some_and(|p| p.session_id == task) => {
                        e.article.is_some()
                            || e.links.is_empty() && (e.label.is_some() || e.at.is_some())
                            || e.links.len() == 1 && e.links.values().all(|ends| ends.len() == 1 || !ends.is_empty() && ends.iter().all(|t| t.page != e.page && t.page == ends[0].page))
                    }
                    _ => false,
                };
                if supported {
                    row.action = "request_repair";
                }
            }
        }
        rows
    }

    pub(super) fn check_clauses(&mut self, clauses: &[Clause]) -> Vec<Finding> {
        let mut rows = Vec::with_capacity(clauses.len());
        let mut channels = None;
        for clause in clauses {
            let mut row = Finding::new(clause);
            match &clause.requirement {
                Requirement::Path { pins, forbidden } => {
                    row.objects = pins.iter().map(|p| format!("{}/{}/{}", p.page, p.tag, p.pin)).collect();
                    match path::inspect(self, pins, *forbidden) {
                        Ok((observed, errors)) => row.measured(observed, errors),
                        Err(reason) => row.reasons.push(reason),
                    }
                }
                Requirement::Unresolved(reason) => row.reasons.push(format!("Nicht geprüft · {reason}")),
                Requirement::Binding { point, key, address, bus, station, slot } => {
                    row.objects.push(point.code());
                    match self.equipment_trace(*point) {
                        Err(reason) => row.reasons.push(reason),
                        Ok(trace) => {
                            let actual = trace.facts.iter().find(|f| matches!(f,Evidence::Point{id,..} if id==&point.code()));
                            let matches = if let Some(Evidence::Point { key: actual_key, channels, bus: device, address: value, .. }) = actual {
                                let found = match channels.as_slice() {
                                    [channel] if device.is_none() && station.is_none_or(|s| s == channel.station) && slot.is_none_or(|s| s == channel.slot) => {
                                        Some(format!("{} {}", channel.module, channel.channel))
                                    }
                                    [] if device.is_some() && station.is_none() && slot.is_none() => Some(value.clone()),
                                    _ => None,
                                };
                                actual_key == key && device == bus && found.as_ref() == Some(address) && !trace.gaps.contains(&format!("binding:{}", point.code()))
                            } else {
                                false
                            };
                            let errors = if matches { vec![] } else { vec![format!("{} · {key} {bus:?} {address} erwartet, gefunden {actual:?}", point.code())] };
                            row.measured(json!(actual), errors);
                        }
                    }
                }
                Requirement::Medium { aggregate, page, port, peer, medium } => {
                    row.objects = vec![aggregate.code(), format!("{page}/{port}"), format!("{page}/{peer}")];
                    match self.equipment_trace(*aggregate) {
                        Err(reason) => row.reasons.push(reason),
                        Ok(trace) => {
                            let observed = trace.facts.iter().filter(|f| matches!(f,Evidence::Port{page:p,pin,..} if p==page&&pin==port)).collect::<Vec<_>>();
                            let ok = matches!(observed.as_slice(),[Evidence::Port { media, peers, connected: true, .. }] if media.as_slice() == std::slice::from_ref(medium) && peers.contains(peer));
                            let errors = if ok { vec![] } else { vec![format!("{} · Blatt {page} · Anschluss {port} nach {peer} mit {medium} erwartet, gefunden {observed:?}", aggregate.code())] };
                            row.measured(json!(observed), errors);
                        }
                    }
                }
                Requirement::Placement(e) | Requirement::Circuit(e) => {
                    row.objects.push(format!("{}/{}", e.page, e.tag));
                    if let Err(reason) = e.validate() {
                        row.reasons.push(reason);
                    } else {
                        let mut observed = Value::Null;
                        let assigned = channels.get_or_insert_with(|| self.doc.point_channels());
                        let errors = self.inspect_devices(std::slice::from_ref(e), assigned, Some(&mut observed));
                        if observed.is_null()
                            && !errors.is_empty()
                            && matches!(clause.requirement, Requirement::Placement(_))
                            && e.at.is_some()
                            && self.doc.model(e.page).is_some_and(|sheet| sheet.devices.iter().chain(&sheet.locked_devices).all(|d| d.tag() != e.tag))
                        {
                            row.measured(json!({"page":e.page,"tag":e.tag,"present":false}), errors);
                        } else if observed.is_null() {
                            row.reasons = errors;
                        } else {
                            if let Some(id) = observed["element"].as_u64() {
                                row.objects.push(format!("{}/{id}", e.page));
                            }
                            row.measured(observed, errors);
                        }
                    }
                }
                Requirement::Switching { contact, coil, actuated, energized } => {
                    row.objects = vec![format!("placement:{contact}"), format!("placement:{coil}")];
                    match self.doc.potentials().and_then(|p| super::verification::coil_state(&p, *contact, *coil, *actuated)) {
                        Err(reason) => row.reasons.push(reason),
                        Ok(actual) => {
                            let errors = if actual == *energized { vec![] } else { vec![format!("Schalter {contact} · Spule {coil} erwartet {energized}, gefunden {actual}.")] };
                            row.measured(json!({"energized":actual}), errors);
                        }
                    }
                }
            }
            rows.push(row);
        }
        rows
    }
}
