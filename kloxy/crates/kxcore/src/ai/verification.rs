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
                Requirement::Switching { contact, coil, actuated, energized } => self.doc.potentials().and_then(|pot| switching(&pot, *contact, *coil, *actuated, *energized)).err(),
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

fn switching(pot: &kxmodel::Potentials, contact: i64, coil: i64, actuated: bool, energized: bool) -> Result<(), String> {
    let input = PlacementId::from_i64(contact);
    let output = PlacementId::from_i64(coil);
    let unknown = || format!("Schalter {contact} und Spule {coil} nicht simulierbar.");
    let facts = pot.facts.get(&input).ok_or_else(unknown)?;
    let pins = pot.sym_pins.get(&input).ok_or_else(unknown)?;
    let names = pins.iter().map(|p| p.2.clone()).collect::<Vec<_>>();
    if sim::operator_of(facts) != Some(Operator::Manual)
        || pot.root_of(input) != input
        || pins.len() != 2
        || sim::paths(&names, &facts.name).is_empty()
        || pot.facts.get(&output).and_then(sim::operator_of) != Some(Operator::Coil)
        || !pot.sym_pins.get(&output).is_some_and(|p| p.len() == 2)
    {
        return Err(unknown());
    }
    let mut state = sim::SimState::default();
    if actuated {
        state.actuated.insert(input);
    }
    let result = sim::simulate(pot, &state);
    let actual = result.coils_on.contains(&output);
    if !result.stable || !result.shorts.is_empty() || result.timers.contains_key(&output) {
        return Err(unknown());
    }
    if actual != energized {
        return Err(format!("Schalter {contact} · Spule {coil} erwartet {energized}, gefunden {actual}."));
    }
    Ok(())
}

#[test]
fn simulate_both_positions_and_reject_unknown_contacts() {
    use kxmodel::{Class, Family, PlacementFacts, Potentials};
    let mut pot = Potentials::default();
    let input = PlacementId::from_i64(1);
    let coil = PlacementId::from_i64(2);
    pot.facts.insert(input, PlacementFacts { class: Class::Switch, family: Family::new("Ger_S"), ..Default::default() });
    pot.facts.insert(coil, PlacementFacts { class: Class::Coil, family: Family::new("Kon_K"), ..Default::default() });
    pot.sym_pins.insert(input, vec![(1, 0, "13".into()), (1, 1, "14".into())]);
    pot.sym_pins.insert(coil, vec![(1, 1, "A1".into()), (1, 2, "A2".into())]);
    for net in 0..3 {
        pot.of_net.insert((1, net), net);
    }
    pot.names.insert(0, ["L+".into()].into());
    pot.names.insert(2, ["0V".into()].into());
    switching(&pot, 1, 2, false, false).unwrap();
    switching(&pot, 1, 2, true, true).unwrap();
    assert!(switching(&pot, 1, 2, true, false).is_err());
    assert!(switching(&pot, 9, 2, false, false).is_err());
}
