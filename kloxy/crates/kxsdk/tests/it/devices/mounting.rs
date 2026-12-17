//! Add-ons on a carrier and cards in slots: what fits, what is full, what the buses carry.

use kxcatalog::{BusAmount, Conn, ConnRole, DeviceType, Meta, Mount, Place, SlotDef};
use kxmodel::DeviceId;
use kxsdk::api::devices::mounting::{can_mount, check_seats, with_addons};
use kxsdk::api::project::sidecar::Seat;
use std::collections::HashMap;

fn ty(typ: &str) -> DeviceType {
    DeviceType { meta: Meta::new(&format!("geraet.{}", typ.to_lowercase())), typ: typ.into(), ..Default::default() }
}

fn conn(name: &str, role: ConnRole) -> Conn {
    Conn { name: name.into(), role, ..Default::default() }
}

/// A main switch with two places at the side and one at the front.
fn switch() -> DeviceType {
    let mut t = ty("QS40");
    t.connections = ["1", "2", "3", "4", "5", "6"].iter().map(|n| conn(n, ConnRole::Other)).collect();
    t.places = vec![Place { name: "seitlich".into(), count: 2 }, Place { name: "Front".into(), count: 1 }];
    t
}

/// An auxiliary contact block at the side of a QS40: one make contact 13/14.
fn block(typ: &str) -> DeviceType {
    let mut t = ty(typ);
    t.connections = vec![conn("13", ConnRole::ContactCommon), conn("14", ConnRole::ContactMake)];
    t.mounts_on = Some(Mount { carriers: vec!["QS40".into()], place: "seitlich".into() });
    t
}

#[test]
fn a_third_side_block_is_rejected() {
    let (q, a) = (switch(), block("HN11"));
    assert_eq!(can_mount(&q, &a, &[]), Ok(()));
    assert_eq!(can_mount(&q, &a, &[&a]), Ok(()));
    assert_eq!(can_mount(&q, &a, &[&a, &a]), Err("QS40: Platz „seitlich“ ist voll (2 von 2).".into()));
}

#[test]
fn an_add_on_for_another_carrier_or_place_is_rejected() {
    let a = block("HN11");
    assert_eq!(can_mount(&ty("QS63"), &a, &[]), Err("HN11 passt nicht an QS63: es passt an QS40.".into()));
    let mut no_side = switch();
    no_side.places.retain(|p| p.name != "seitlich");
    assert_eq!(can_mount(&no_side, &a, &[]), Err("QS40 hat keinen Platz „seitlich“ für HN11.".into()));
    assert_eq!(can_mount(&switch(), &switch(), &[]), Err("QS40 ist kein Anbauteil.".into()));
}

#[test]
fn the_add_on_contacts_are_connections_of_the_carrier() {
    let (t, chosen) = with_addons(&switch(), &[], &[block("HN11")]);
    let names: Vec<String> = t.connections_with(&chosen).iter().map(|(c, o)| format!("{}{}", c.name, o.map(|o| format!(" ({})", o.label)).unwrap_or_default())).collect();
    assert_eq!(names, ["1", "2", "3", "4", "5", "6", "13 (Anbau HN11)", "14 (Anbau HN11)"]);
}

/// A CPU with four slots: 0 and 1 take every card, 2 and 3 only communication; 600 mA on +5V.
fn cpu() -> DeviceType {
    let mut t = ty("CPU4");
    t.slots = vec![
        SlotDef { name: "0".into(), takes: vec![] },
        SlotDef { name: "1".into(), takes: vec![] },
        SlotDef { name: "2".into(), takes: vec!["Kommunikation".into()] },
        SlotDef { name: "3".into(), takes: vec!["Kommunikation".into()] },
    ];
    t.budgets = vec![BusAmount { bus: "+5V".into(), ma: 600 }];
    t
}

fn card(typ: &str, kind: &str, ma: u32) -> DeviceType {
    let mut t = ty(typ);
    t.card_kind = kind.into();
    t.bus_load = vec![BusAmount { bus: "+5V".into(), ma }];
    t
}

#[test]
fn a_card_in_a_slot_that_does_not_take_it_is_a_finding() {
    let ids: Vec<DeviceId> = (1..=4).map(DeviceId::from_i64).collect();
    let types: HashMap<DeviceId, DeviceType> = [(ids[0], cpu()), (ids[1], card("EA8", "E/A", 100)), (ids[2], card("RS485", "Kommunikation", 50)), (ids[3], card("EA16", "E/A", 100))].into();
    let tag = |d: DeviceId| format!("-A{}", d.as_i64());
    let seat = |card: usize, slot: &str| Seat { card: ids[card], carrier: ids[0], slot: slot.into() };
    assert!(check_seats(&[seat(1, "0"), seat(2, "2")], &types, tag).is_empty());

    let found: Vec<String> = check_seats(&[seat(1, "2"), seat(2, "3"), seat(3, "7")], &types, tag).into_iter().map(|f| f.text).collect();
    assert_eq!(found, ["-A2 (E/A) passt nicht in Steckplatz 2 von -A1: der nimmt Kommunikation.", "-A4 steckt in Steckplatz 7 von -A1, den hat CPU4 nicht."]);

    let found: Vec<String> = check_seats(&[seat(1, "0"), seat(3, "0")], &types, tag).into_iter().map(|f| f.text).collect();
    assert_eq!(found, ["Steckplatz 0 von -A1 ist doppelt belegt: -A2, -A4."]);
}

#[test]
fn cards_drawing_more_than_the_carrier_supplies_are_a_finding() {
    let ids: Vec<DeviceId> = (1..=3).map(DeviceId::from_i64).collect();
    let types: HashMap<DeviceId, DeviceType> = [(ids[0], cpu()), (ids[1], card("EA8", "E/A", 400)), (ids[2], card("EA16", "E/A", 300))].into();
    let seats = [Seat { card: ids[1], carrier: ids[0], slot: "0".into() }, Seat { card: ids[2], carrier: ids[0], slot: "1".into() }];
    let found = check_seats(&seats, &types, |d| format!("-A{}", d.as_i64()));
    assert_eq!(found.iter().map(|f| f.text.as_str()).collect::<Vec<_>>(), ["-A1 (CPU4) liefert auf +5V 600 mA, die Karten ziehen 700 mA."]);
    assert_eq!(found[0].devices, ids);
}

#[test]
fn a_saia_cpu_and_module_map_to_slots_budget_and_card_kind() {
    let (cat, _) = kxplc::Catalog::with_company(std::path::Path::new(""));
    let cpu = cat.all().iter().find(|m| m.slots > 0 && m.budget_5v.is_some()).expect("a Saia CPU with slots and budget");
    let t = kxsdk::api::devices::types::from_module(cpu);
    assert_eq!(t.slots.len(), cpu.slots as usize);
    assert_eq!(t.budgets.iter().find(|b| b.bus == "+5V").map(|b| b.ma), cpu.budget_5v);
    assert!(t.card_kind.is_empty());
    let io = cat.all().iter().find(|m| m.kind == kxplc::ModuleKind::Io && m.bus_5v.is_some()).expect("an I/O module with bus load");
    let t = kxsdk::api::devices::types::from_module(io);
    assert_eq!(t.card_kind, "E/A");
    assert_eq!(t.bus_load.iter().find(|b| b.bus == "+5V").map(|b| b.ma), io.bus_5v);
}
