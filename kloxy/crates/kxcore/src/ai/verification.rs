//! Check the reviewed endpoints on the current drawing, including reopened copies.
use crate::docs::trace::Evidence;
use crate::workspace::Workspace;
use kxagents::intent::{Clause, Requirement};
use kxmodel::{
    sim::{self, Operator},
    PlacementId,
};

impl Workspace {
    pub fn verify_requirements(&mut self, clauses: &[Clause]) -> Vec<String> {
        let mut devices = Vec::new();
        let mut out = Vec::new();
        if clauses.is_empty() {
            out.push("Keine prüfbaren Vorgaben.".into());
        }
        for clause in clauses {
            let issue = match &clause.requirement {
                Requirement::Placement(e) | Requirement::Circuit(e) => {
                    if let Err(reason) = e.validate() {
                        Some(reason)
                    } else {
                        devices.push(e.clone());
                        None
                    }
                }
                Requirement::Unresolved(reason) => Some(format!("Nicht geprüft · {reason}")),
                Requirement::Medium { aggregate, page, port, peer, medium } => self
                    .equipment_trace(*aggregate)
                    .and_then(|trace| {
                        let observed = trace.facts.iter().filter(|f| matches!(f,Evidence::Port{page:p,pin,..} if p==page&&pin==port)).collect::<Vec<_>>();
                        match observed.as_slice() {
                            [Evidence::Port { media, peers, connected: true, .. }] if media.as_slice() == std::slice::from_ref(medium) && peers.contains(peer) => Ok(()),
                            _ => Err(format!("{} · Blatt {page} · Anschluss {port} nach {peer} mit {medium} erwartet, gefunden {observed:?}", aggregate.code())),
                        }
                    })
                    .err(),
                Requirement::Binding { point, key, address, bus } => self
                    .equipment_trace(*point)
                    .and_then(|trace| {
                        let observed = trace.facts.iter().find(|f| matches!(f,Evidence::Point{id,..} if id==&point.code()));
                        if let Some(Evidence::Point { key: actual, channels, bus: device, address: value, .. }) = observed {
                            let found = match channels.as_slice() {
                                [channel] if device.is_none() => Some(format!("{} {}", channel.module, channel.channel)),
                                [] if device.is_some() => Some(value.clone()),
                                _ => None,
                            };
                            if actual == key && device == bus && found.as_ref() == Some(address) && !trace.gaps.contains(&format!("binding:{}", point.code())) {
                                return Ok(());
                            }
                        }
                        Err(format!("{} · {key} {bus:?} {address} erwartet, gefunden {observed:?}", point.code()))
                    })
                    .err(),
                Requirement::Switching { contact, coil, actuated, energized } => self
                    .doc
                    .potentials()
                    .and_then(|pot| {
                        let input = PlacementId::from_i64(*contact);
                        let output = PlacementId::from_i64(*coil);
                        if pot.facts.get(&input).and_then(sim::operator_of) != Some(Operator::Manual)
                            || pot.facts.get(&output).and_then(sim::operator_of) != Some(Operator::Coil)
                            || !pot.sym_pins.contains_key(&input)
                            || !pot.sym_pins.contains_key(&output)
                        {
                            return Err(format!("Schalter {contact} und Spule {coil} nicht simulierbar."));
                        }
                        let mut state = sim::SimState::default();
                        if *actuated {
                            state.actuated.insert(input);
                        }
                        let result = sim::simulate(&pot, &state);
                        let actual = result.coils_on.contains(&output);
                        if !result.stable || !result.shorts.is_empty() || !result.timers.is_empty() {
                            return Err("Schaltzustand nicht verifiziert.".into());
                        }
                        if actual != *energized {
                            return Err(format!("Schalter {contact} · Spule {coil} erwartet {energized}, gefunden {actual}."));
                        }
                        Ok(())
                    })
                    .err(),
            };
            if let Some(reason) = issue {
                out.push(format!("{} · {reason}", clause.reference));
            }
        }
        if !devices.is_empty() {
            out.extend(self.verify_devices(&devices, &self.doc.point_channels()));
        }
        out
    }
}
