//! The device type of a device and the connections it has by its type and options, beside what is drawn. PLC module
//! data is the first source: every Saia card is a device type whose channels and ports are groups of connections.

use super::connections::connections;
use kxcatalog::{BusAmount, Conn, ConnGroup, ConnKind, ConnRole, DevOption, DeviceType, Limits, Meta, Origin, SlotDef, Status};
use kxmodel::{DeviceId, Devices, PlacementId};
use kxplc::{Kind, Lifecycle, ModuleKind, ModuleType, Role};

/// The article of a device: of its main symbol, else of any other view.
pub fn article_of(devs: &Devices, dev: DeviceId) -> Option<&str> {
    let mut views: Vec<_> = devs.placements_of(dev).collect();
    views.sort_by_key(|p| (p.role != kxmodel::Role::Main, p.id));
    views.into_iter().map(|p| p.article.trim()).find(|a| !a.is_empty())
}

/// The device type of a device by its article: from `types` (the company catalog), else from the PLC module data
/// (`module` gives the module type of an article).
pub fn type_of(devs: &Devices, dev: DeviceId, types: &[DeviceType], module: impl FnOnce(&str) -> Option<ModuleType>) -> Option<DeviceType> {
    let article = article_of(devs, dev)?;
    kxcatalog::device_type::find(types, "", article).cloned().or_else(|| module(article).as_ref().map(from_module))
}

/// A connection of a device: from its type (with the chosen options) or only drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct TypedConn {
    pub name: String,
    pub label: String,
    pub role: ConnRole,
    pub kind: ConnKind,
    /// group it belongs to (channel, port), empty when none
    pub group: String,
    /// the option that brings it, by key and label; `None` when the type always has it
    pub option: Option<(String, String)>,
    /// the type does not know it: drawn only (or the device has no type)
    pub drawn_only: bool,
    pub origin: Origin,
    /// the views that show it
    pub views: Vec<PlacementId>,
}

/// The connections of a device: those of its type `ty` with the options `chosen`, in the type's order, then those
/// drawn that the type does not know. Without a type, what is drawn.
pub fn typed_connections(devs: &Devices, dev: DeviceId, ty: Option<&DeviceType>, chosen: &[String]) -> Vec<TypedConn> {
    let drawn = connections(devs, dev);
    let views_of = |name: &str| drawn.iter().find(|s| s.name == name).map(|s| s.views.clone()).unwrap_or_default();
    let mut out: Vec<TypedConn> = ty
        .map(|t| t.connections_with(chosen))
        .unwrap_or_default()
        .into_iter()
        .map(|(c, o)| TypedConn {
            name: c.name.clone(),
            label: c.label.clone(),
            role: c.role,
            kind: c.kind,
            group: c.group.clone(),
            option: o.map(|o| (o.key.clone(), o.label.clone())),
            drawn_only: false,
            origin: c.origin,
            views: views_of(&c.name),
        })
        .collect();
    for s in drawn {
        if !out.iter().any(|c| c.name == s.name) {
            out.push(TypedConn {
                name: s.name,
                label: String::new(),
                role: ConnRole::Other,
                kind: ConnKind::Terminal,
                group: String::new(),
                option: None,
                drawn_only: true,
                origin: Origin::Stored,
                views: s.views,
            });
        }
    }
    out
}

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
