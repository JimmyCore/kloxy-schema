//! The device type of a PLC module: every module of the manufacturer data is a device type whose channels and ports are
//! groups of connections, whose slots, bus budget and bus load are those of the general slot model.

use crate::model::{Kind, Lifecycle, ModuleKind, ModuleType, Role};
use kxcatalog::{BusAmount, Conn, ConnGroup, ConnKind, ConnRole, DevOption, DeviceType, Limits, Meta, Origin, SlotDef, Status};

/// Id of the device type of a PLC module (`plc.pcd2.e110`).
pub fn module_type_id(typ: &str) -> String {
    format!("plc.{}", typ.trim().to_ascii_lowercase())
}

/// The role of a channel terminal in a device type.
pub fn role_of(role: Role, kind: Kind) -> ConnRole {
    match role {
        Role::Signal if kind.main_class().is_input() => ConnRole::SignalIn,
        Role::Signal => ConnRole::SignalOut,
        Role::Common => ConnRole::ContactCommon,
        Role::Make => ConnRole::ContactMake,
        Role::Break => ConnRole::ContactBreak,
        Role::Plus => ConnRole::Plus,
        Role::Minus => ConnRole::Zero,
    }
}

/// The role of a terminal that belongs to no channel, by its label: supply, reference or bus.
fn role_by_label(label: &str, reference: bool) -> ConnRole {
    match label.trim() {
        "+" | "24V" | "+24V" | "+24 V" | "V+" => ConnRole::Plus,
        "-" | "−" | "0V" | "0 V" | "GND" | "M" => ConnRole::Zero,
        "PE" => ConnRole::Pe,
        _ if reference => ConnRole::Reference,
        _ => ConnRole::Other,
    }
}

/// The device type of a PLC module: one connection per terminal (name as printed, label beside it), channels and
/// ports as groups, port variants as options of which one is chosen. Values come from the manufacturer's documents.
pub fn from_module(m: &ModuleType) -> DeviceType {
    let label = |id: &str| m.terminals.iter().find(|t| t.id == id).map(|t| t.label.clone()).unwrap_or_default();
    let references: Vec<&str> = m.channels.iter().flat_map(|c| c.reference.iter().map(String::as_str)).collect();
    let mut connections: Vec<Conn> = Vec::new();
    let mut push = |c: Conn| match connections.iter_mut().find(|x| x.name == c.name) {
        Some(x) if x.group.is_empty() => *x = c,
        Some(_) => {}
        None => connections.push(c),
    };
    for t in &m.terminals {
        let reference = references.contains(&t.id.as_str());
        push(Conn { name: t.id.clone(), label: t.label.clone(), role: role_by_label(&t.label, reference), origin: Origin::DataSheet, ..Default::default() });
    }
    for ch in &m.channels {
        let limits = Limits { signals: ch.signals.iter().map(|s| s.code().to_string()).collect(), ..Default::default() };
        for t in &ch.terminals {
            push(Conn {
                name: t.terminal.clone(),
                label: label(&t.terminal),
                role: role_of(t.role, ch.kind),
                group: ch.name.clone(),
                limits: limits.clone(),
                origin: Origin::DataSheet,
                ..Default::default()
            });
        }
    }
    for p in &m.ports {
        for id in &p.terminals {
            push(Conn { name: id.clone(), label: label(id), kind: ConnKind::BusPort, role: ConnRole::Bus, group: p.name.clone(), origin: Origin::DataSheet, ..Default::default() });
        }
    }
    // in terminal order: the channels' terminals keep the order of the module's terminal list
    let order = |n: &str| m.terminals.iter().position(|t| t.id == n).unwrap_or(usize::MAX);
    connections.sort_by_key(|c| order(&c.name));
    let mut groups: Vec<ConnGroup> =
        m.channels.iter().map(|c| ConnGroup { name: c.name.clone(), kind: c.kind.code().into(), index: Some(c.index), protocol: String::new(), reference: c.reference.clone() }).collect();
    groups.extend(m.ports.iter().map(|p| ConnGroup { name: p.name.clone(), kind: "Port".into(), index: None, protocol: p.protocol.clone(), reference: vec![] }));
    let options = m
        .ports
        .iter()
        .flat_map(|p| {
            p.variants.iter().map(move |v| DevOption {
                key: format!("{}={}", p.select, v.value),
                label: format!("{} {}", p.name, v.value),
                connections: v
                    .labels
                    .iter()
                    .map(|(id, l)| Conn { name: id.clone(), label: l.clone(), kind: ConnKind::BusPort, role: ConnRole::Bus, group: p.name.clone(), origin: Origin::DataSheet, ..Default::default() })
                    .collect(),
                groups: vec![ConnGroup { name: p.name.clone(), kind: "Port".into(), index: None, protocol: v.protocol.clone(), reference: vec![] }],
                choice: p.select.clone(),
            })
        })
        .collect();
    let status = match (&m.lifecycle, m.review.is_checked()) {
        (Lifecycle::Discontinued { .. }, _) => Status::Deprecated,
        (_, true) => Status::Released,
        (_, false) => Status::Draft,
    };
    let successor = Some(m.successor.trim()).filter(|s| !s.is_empty()).map(module_type_id);
    DeviceType {
        meta: Meta { status, successor, ..Meta::new(&module_type_id(&m.typ)) },
        maker: m.maker.clone(),
        typ: m.typ.clone(),
        name: m.title.clone(),
        connections,
        groups,
        options,
        slots: (0..m.slots).map(|n| SlotDef { name: n.to_string(), takes: vec![] }).collect(),
        budgets: bus_amounts(m.budget_5v, m.budget_vplus),
        bus_load: bus_amounts(m.bus_5v, m.bus_vplus),
        card_kind: if m.kind.slotted() { card_kind(m.kind).into() } else { String::new() },
        ..Default::default()
    }
}

/// The internal buses of a PLC station: +5 V and V+.
pub const BUS_5V: &str = "+5V";
pub const BUS_VPLUS: &str = "V+";

fn bus_amounts(five: Option<u32>, vplus: Option<u32>) -> Vec<BusAmount> {
    [(BUS_5V, five), (BUS_VPLUS, vplus)].into_iter().filter_map(|(bus, ma)| ma.map(|ma| BusAmount { bus: bus.into(), ma })).collect()
}

/// The card kind of a module that goes into a slot.
fn card_kind(k: ModuleKind) -> &'static str {
    match k {
        ModuleKind::Comm => "Kommunikation",
        ModuleKind::Memory => "Speicher",
        _ => "E/A",
    }
}
