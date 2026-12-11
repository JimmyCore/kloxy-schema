//! Add-ons and slots: what may mount on a device, the connections a device has with its add-ons, and whether the
//! cards in a carrier's slots fit and its buses carry them.

use crate::project::sidecar::Seat;
use kxcatalog::{DevOption, DeviceType};
use kxmodel::DeviceId;
use std::collections::{BTreeMap, HashMap};

/// Whether `addon` may mount on `carrier`, which already carries `mounted`. `Err` says why not, in German.
pub fn can_mount(carrier: &DeviceType, addon: &DeviceType, mounted: &[&DeviceType]) -> Result<(), String> {
    let Some(m) = addon.mounts_on.as_ref() else { return Err(format!("{} ist kein Anbauteil.", addon.typ)) };
    if !addon.mounts(carrier) {
        return Err(format!("{} passt nicht an {}: es passt an {}.", addon.typ, carrier.typ, m.carriers.join(", ")));
    }
    let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
    let Some(place) = carrier.places.iter().find(|p| same(&p.name, &m.place)) else {
        return Err(format!("{} hat keinen Platz „{}“ für {}.", carrier.typ, m.place, addon.typ));
    };
    let taken = mounted.iter().filter(|t| t.mounts_on.as_ref().is_some_and(|x| same(&x.place, &place.name))).count();
    if taken >= place.count as usize {
        return Err(format!("{}: Platz „{}“ ist voll ({} von {}).", carrier.typ, place.name, taken, place.count));
    }
    Ok(())
}

/// Option key under which the add-on at position `i` brings its connections.
pub fn addon_key(i: usize) -> String {
    format!("anbau.{}", i + 1)
}

/// Whether an option key stands for an add-on rather than an option of the type.
pub fn is_addon_key(key: &str) -> bool {
    key.starts_with("anbau.")
}

/// The type of a device with its add-ons: each add-on becomes a chosen option that brings its connections, so the
/// contacts of an auxiliary block are contacts of the device. Returns the type and the chosen keys.
pub fn with_addons(ty: &DeviceType, chosen: &[String], addons: &[DeviceType]) -> (DeviceType, Vec<String>) {
    let mut out = ty.clone();
    let mut keys = chosen.to_vec();
    for (i, a) in addons.iter().enumerate() {
        let key = addon_key(i);
        out.options.push(DevOption { key: key.clone(), label: format!("Anbau {}", a.typ), connections: a.connections.clone(), groups: a.groups.clone(), choice: String::new() });
        keys.push(key);
    }
    (out, keys)
}

/// A slot finding: what is wrong, and the devices it concerns (card or carrier first).
#[derive(Clone, Debug, PartialEq)]
pub struct SeatFinding {
    pub text: String,
    pub devices: Vec<DeviceId>,
}

/// Checks the cards in slots: the slot exists and takes the card's kind, each slot holds one card, and the cards draw
/// no more from a bus than the carrier supplies. `types` gives the type of a device, `tag` its shown tag.
pub fn check_seats(seats: &[Seat], types: &HashMap<DeviceId, DeviceType>, tag: impl Fn(DeviceId) -> String) -> Vec<SeatFinding> {
    let mut out = Vec::new();
    let mut by_slot: BTreeMap<(DeviceId, String), Vec<DeviceId>> = BTreeMap::new();
    let mut by_carrier: BTreeMap<DeviceId, Vec<DeviceId>> = BTreeMap::new();
    for s in seats {
        by_slot.entry((s.carrier, s.slot.trim().to_ascii_lowercase())).or_default().push(s.card);
        by_carrier.entry(s.carrier).or_default().push(s.card);
        let (Some(carrier), Some(card)) = (types.get(&s.carrier), types.get(&s.card)) else { continue };
        let Some(slot) = carrier.slot(&s.slot) else {
            out.push(SeatFinding { text: format!("{} steckt in Steckplatz {} von {}, den hat {} nicht.", tag(s.card), s.slot, tag(s.carrier), carrier.typ), devices: vec![s.card, s.carrier] });
            continue;
        };
        if card.card_kind.is_empty() {
            out.push(SeatFinding { text: format!("{} ({}) ist keine Karte für einen Steckplatz.", tag(s.card), card.typ), devices: vec![s.card, s.carrier] });
        } else if !slot.takes.is_empty() && !slot.takes.iter().any(|k| k.trim().eq_ignore_ascii_case(card.card_kind.trim())) {
            out.push(SeatFinding {
                text: format!("{} ({}) passt nicht in Steckplatz {} von {}: der nimmt {}.", tag(s.card), card.card_kind, slot.name, tag(s.carrier), slot.takes.join(", ")),
                devices: vec![s.card, s.carrier],
            });
        }
    }
    for ((carrier, slot), cards) in &by_slot {
        if cards.len() > 1 {
            let names: Vec<String> = cards.iter().map(|c| tag(*c)).collect();
            out.push(SeatFinding { text: format!("Steckplatz {} von {} ist doppelt belegt: {}.", slot, tag(*carrier), names.join(", ")), devices: cards.clone() });
        }
    }
    for (carrier, cards) in &by_carrier {
        let Some(ct) = types.get(carrier) else { continue };
        for budget in &ct.budgets {
            let drawn: u32 = cards.iter().filter_map(|c| types.get(c)).flat_map(|t| t.bus_load.iter()).filter(|l| l.bus.trim().eq_ignore_ascii_case(budget.bus.trim())).map(|l| l.ma).sum();
            if drawn > budget.ma {
                out.push(SeatFinding {
                    text: format!("{} ({}) liefert auf {} {} mA, die Karten ziehen {} mA.", tag(*carrier), ct.typ, budget.bus, budget.ma, drawn),
                    devices: std::iter::once(*carrier).chain(cards.iter().copied()).collect(),
                });
            }
        }
    }
    out
}
