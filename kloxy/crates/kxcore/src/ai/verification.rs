//! Check the reviewed endpoints on the current drawing, including reopened copies.
use crate::workspace::Workspace;
use kxagents::intent::Clause;
use kxmodel::{
    sim::{self, Operator},
    PlacementId,
};

impl Workspace {
    pub fn verify_requirements(&mut self, clauses: &[Clause]) -> Vec<String> {
        if clauses.is_empty() {
            return vec!["Keine prüfbaren Vorgaben.".into()];
        }
        self.check_clauses(clauses).into_iter().flat_map(|row| row.reasons.into_iter().map(move |reason| format!("{} · {reason}", row.reference))).collect()
    }
}

pub(super) fn coil_state(pot: &kxmodel::Potentials, contact: i64, coil: i64, actuated: bool) -> Result<bool, String> {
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
        || pot.sym_pins.get(&output).is_none_or(|p| p.len() != 2)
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
    Ok(actual)
}

#[cfg(test)]
fn switching(pot: &kxmodel::Potentials, contact: i64, coil: i64, actuated: bool, energized: bool) -> Result<(), String> {
    if coil_state(pot, contact, coil, actuated)? == energized {
        Ok(())
    } else {
        Err("unexpected state".into())
    }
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
