//! Add-ons and slots: what may mount on a device, the connections a device has with its add-ons, and whether the
//! cards in a carrier's slots fit and its buses carry them.

use crate::project::sidecar::Seat;
use kxcatalog::{DevOption, DeviceType, SeatProblem, Seating};
use kxmodel::DeviceId;
use std::collections::HashMap;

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

/// Checks the cards in slots ([`kxcatalog::check_seats`]) and words what it finds: the slot exists and takes the card's
/// kind, each slot holds one card, and the cards draw no more from a bus than the carrier supplies. `types` gives the
/// type of a device, `tag` its shown tag.
pub fn check_seats(seats: &[Seat], types: &HashMap<DeviceId, DeviceType>, tag: impl Fn(DeviceId) -> String) -> Vec<SeatFinding> {
    let seatings: Vec<Seating<DeviceId>> = seats.iter().map(|s| Seating { card: s.card, carrier: s.carrier, slot: s.slot.clone() }).collect();
    let report = kxcatalog::check_seats(&seatings, types, &[]);
    let typ = |d: DeviceId| types.get(&d).map(|t| t.typ.clone()).unwrap_or_default();
    let mut out = Vec::new();
    for p in report.problems {
        out.push(match p {
            SeatProblem::NoSlot { card, carrier, slot } => {
                SeatFinding { text: format!("{} steckt in Steckplatz {} von {}, den hat {} nicht.", tag(card), slot, tag(carrier), typ(carrier)), devices: vec![card, carrier] }
            }
            SeatProblem::NotACard { card, carrier } => SeatFinding { text: format!("{} ({}) ist keine Karte für einen Steckplatz.", tag(card), typ(card)), devices: vec![card, carrier] },
            SeatProblem::WrongKind { card, carrier, slot, kind, takes } => {
                SeatFinding { text: format!("{} ({}) passt nicht in Steckplatz {} von {}: der nimmt {}.", tag(card), kind, slot, tag(carrier), takes.join(", ")), devices: vec![card, carrier] }
            }
            SeatProblem::Doubled { carrier, slot, cards } => {
                let names: Vec<String> = cards.iter().map(|c| tag(*c)).collect();
                SeatFinding { text: format!("Steckplatz {} von {} ist doppelt belegt: {}.", slot, tag(carrier), names.join(", ")), devices: cards }
            }
        });
    }
    // the cards of each carrier in the order they were seated
    for b in report.buses.iter().filter(|b| b.exceeded()) {
        let cards: Vec<DeviceId> = seats.iter().filter(|s| s.carrier == b.carrier).map(|s| s.card).collect();
        out.push(SeatFinding {
            text: format!("{} ({}) liefert auf {} {} mA, die Karten ziehen {} mA.", tag(b.carrier), typ(b.carrier), b.bus, b.budget.unwrap_or(0), b.drawn),
            devices: std::iter::once(b.carrier).chain(cards).collect(),
        });
    }
    out
}
