//! Cards in the slots of carriers: the one check of what fits where. A seat says which card sits in which slot of which
//! carrier; the check compares it with the device types (slots with the card kinds they take, bus budgets, bus load).
//! Devices of any kind and the stations of a PLC share it; they only give the carriers and cards a key of their own.

use crate::DeviceType;
use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

/// The card `card` plugged into slot `slot` of `carrier`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seating<K> {
    pub card: K,
    pub carrier: K,
    pub slot: String,
}

/// What is wrong with a seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeatProblem<K> {
    /// the carrier has no such slot
    NoSlot { card: K, carrier: K, slot: String },
    /// the card's type is no card for a slot
    NotACard { card: K, carrier: K },
    /// the slot does not take the kind of card; `slot` is the slot as the carrier names it
    WrongKind { card: K, carrier: K, slot: String, kind: String, takes: Vec<String> },
    /// several cards in one slot
    Doubled { carrier: K, slot: String, cards: Vec<K> },
}

/// What the cards of a carrier draw from one of its buses against what it supplies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusUse<K> {
    pub carrier: K,
    pub bus: String,
    /// what the carrier supplies; `None` when its type does not say
    pub budget: Option<u32>,
    /// the sum of what the cards with a known load draw
    pub drawn: u64,
    /// cards with a known type whose load on this bus is not known
    pub unknown: usize,
}

impl<K> BusUse<K> {
    /// The cards draw more than the carrier supplies.
    pub fn exceeded(&self) -> bool {
        self.budget.is_some_and(|b| self.drawn > u64::from(b))
    }
}

/// The result of [`check_seats`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatReport<K> {
    pub problems: Vec<SeatProblem<K>>,
    pub buses: Vec<BusUse<K>>,
}

/// Checks the seats: the card is a card for a slot, the slot exists and takes its kind, each slot holds one card, and the cards' load on each bus
/// against the carrier's budget. `types` gives the type of a carrier or card; seats whose types are not known are only
/// checked for double use. `buses` are the buses to report for every carrier with cards; empty reports the buses the
/// carrier's type has a budget for.
pub fn check_seats<K: Clone + Ord + Hash>(seats: &[Seating<K>], types: &HashMap<K, DeviceType>, buses: &[&str]) -> SeatReport<K> {
    let mut problems = Vec::new();
    let mut by_slot: BTreeMap<(K, String), Vec<K>> = BTreeMap::new();
    let mut by_carrier: BTreeMap<K, Vec<K>> = BTreeMap::new();
    for s in seats {
        by_slot.entry((s.carrier.clone(), s.slot.trim().to_ascii_lowercase())).or_default().push(s.card.clone());
        by_carrier.entry(s.carrier.clone()).or_default().push(s.card.clone());
        let (Some(carrier), Some(card)) = (types.get(&s.carrier), types.get(&s.card)) else { continue };
        if card.card_kind.is_empty() {
            problems.push(SeatProblem::NotACard { card: s.card.clone(), carrier: s.carrier.clone() });
        }
        match carrier.slot(&s.slot) {
            None => problems.push(SeatProblem::NoSlot { card: s.card.clone(), carrier: s.carrier.clone(), slot: s.slot.clone() }),
            Some(slot) if !card.card_kind.is_empty() && !slot.takes.is_empty() && !slot.takes.iter().any(|k| k.trim().eq_ignore_ascii_case(card.card_kind.trim())) => {
                problems.push(SeatProblem::WrongKind { card: s.card.clone(), carrier: s.carrier.clone(), slot: slot.name.clone(), kind: card.card_kind.clone(), takes: slot.takes.clone() })
            }
            Some(_) => {}
        }
    }
    for ((carrier, slot), cards) in &by_slot {
        if cards.len() > 1 {
            problems.push(SeatProblem::Doubled { carrier: carrier.clone(), slot: slot.clone(), cards: cards.clone() });
        }
    }
    let mut out = Vec::new();
    for (carrier, cards) in &by_carrier {
        let Some(ct) = types.get(carrier) else { continue };
        let names: Vec<String> = if buses.is_empty() { ct.budgets.iter().map(|b| b.bus.clone()).collect() } else { buses.iter().map(|b| b.to_string()).collect() };
        let known: Vec<&DeviceType> = cards.iter().filter_map(|c| types.get(c)).collect();
        for bus in names {
            let same = |x: &str| x.trim().eq_ignore_ascii_case(bus.trim());
            let budget = ct.budgets.iter().find(|b| same(&b.bus)).map(|b| b.ma);
            let loads = known.iter().map(|t| t.bus_load.iter().find(|l| same(&l.bus)).map(|l| l.ma));
            let drawn = loads.clone().flatten().map(u64::from).sum();
            let unknown = loads.filter(Option::is_none).count();
            out.push(BusUse { carrier: carrier.clone(), bus, budget, drawn, unknown });
        }
    }
    SeatReport { problems, buses: out }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BusAmount, SlotDef};

    fn carrier(slots: &[(&str, &[&str])], budget: Option<u32>) -> DeviceType {
        DeviceType {
            typ: "C".into(),
            slots: slots.iter().map(|(n, t)| SlotDef { name: n.to_string(), takes: t.iter().map(|x| x.to_string()).collect() }).collect(),
            budgets: budget.map(|ma| vec![BusAmount { bus: "+5V".into(), ma }]).unwrap_or_default(),
            ..Default::default()
        }
    }

    fn card(kind: &str, load: Option<u32>) -> DeviceType {
        DeviceType { typ: "K".into(), card_kind: kind.into(), bus_load: load.map(|ma| vec![BusAmount { bus: "+5V".into(), ma }]).unwrap_or_default(), ..Default::default() }
    }

    fn seat(card: u32, carrier: u32, slot: &str) -> Seating<u32> {
        Seating { card, carrier, slot: slot.into() }
    }

    fn types() -> HashMap<u32, DeviceType> {
        HashMap::from([(1, carrier(&[("0", &["E/A"]), ("1", &[])], Some(100))), (2, card("E/A", Some(60))), (3, card("Speicher", Some(60))), (4, card("", None))])
    }

    #[test]
    fn a_card_in_a_slot_that_takes_it_is_fine() {
        let r = check_seats(&[seat(2, 1, "0")], &types(), &[]);
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        assert_eq!(r.buses, vec![BusUse { carrier: 1, bus: "+5V".into(), budget: Some(100), drawn: 60, unknown: 0 }]);
    }

    #[test]
    fn a_missing_slot_a_wrong_kind_and_no_card_are_problems() {
        let r = check_seats(&[seat(2, 1, "7"), seat(3, 1, "0"), seat(4, 1, "1")], &types(), &[]);
        assert_eq!(
            r.problems,
            vec![
                SeatProblem::NoSlot { card: 2, carrier: 1, slot: "7".into() },
                SeatProblem::WrongKind { card: 3, carrier: 1, slot: "0".into(), kind: "Speicher".into(), takes: vec!["E/A".into()] },
                SeatProblem::NotACard { card: 4, carrier: 1 },
            ]
        );
    }

    #[test]
    fn two_cards_in_one_slot_are_doubled_even_when_their_types_are_unknown() {
        let r = check_seats(&[seat(2, 1, "0"), seat(9, 1, " 0 ")], &types(), &[]);
        assert_eq!(r.problems, vec![SeatProblem::Doubled { carrier: 1, slot: "0".into(), cards: vec![2, 9] }]);
    }

    #[test]
    fn the_bus_sum_counts_the_cards_and_the_unknown_loads_apart() {
        let mut t = types();
        t.insert(5, card("E/A", None));
        let r = check_seats(&[seat(2, 1, "0"), seat(3, 1, "1"), seat(5, 1, "1")], &t, &["+5V", "V+"]);
        let bus = |name: &str| r.buses.iter().find(|b| b.bus == name).cloned().expect("a bus");
        assert_eq!((bus("+5V").drawn, bus("+5V").unknown, bus("+5V").exceeded()), (120, 1, true));
        assert_eq!((bus("V+").budget, bus("V+").unknown), (None, 3));
    }
}
