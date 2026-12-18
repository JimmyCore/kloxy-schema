//! Rules and checks for the buses of a project: how many devices a segment takes, which addresses a bus kind allows,
//! where it must be terminated, how long it may be and what its supply carries. The limits are data (the company sets
//! them); this module reads the model and says what breaks them.

use crate::{BusDevice, BusKind, BusSegment, Delta, Edit, Id, Object, ObjectId, PortMedium, Project};
use kxcatalog::repository::EngineeringCatalog;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a bus kind allows on one segment. A limit of 0 is not checked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BusRule {
    pub max_devices: u32,
    /// numeric addresses lie between these; KNX and IP addresses are checked by their form
    pub address_first: u32,
    pub address_last: u32,
    pub max_length_m: f64,
    /// both ends of the line carry a termination
    pub terminated: bool,
    /// what the master's supply gives the devices in mA
    pub supply_ma: u32,
}

impl Default for BusRule {
    fn default() -> Self {
        BusRule { max_devices: 0, address_first: 0, address_last: 0, max_length_m: 0.0, terminated: false, supply_ma: 0 }
    }
}

/// The rule of every bus kind, by the kind's code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BusRules(pub BTreeMap<String, BusRule>);

impl Default for BusRules {
    fn default() -> Self {
        let rule = |max_devices, address_first, address_last, max_length_m, terminated| BusRule { max_devices, address_first, address_last, max_length_m, terminated, supply_ma: 0 };
        BusRules(
            [
                (BusKind::ModbusRtu, rule(32, 1, 247, 1000.0, true)),
                (BusKind::BacnetMstp, rule(32, 0, 127, 1200.0, true)),
                (BusKind::MpBus, rule(8, 1, 8, 800.0, false)),
                (BusKind::MBus, rule(250, 1, 250, 1000.0, false)),
                (BusKind::Knx, rule(64, 0, 0, 1000.0, false)),
                (BusKind::Dali, rule(64, 0, 63, 300.0, false)),
                (BusKind::ModbusTcp, rule(0, 0, 0, 0.0, false)),
                (BusKind::BacnetIp, rule(0, 0, 0, 0.0, false)),
                (BusKind::Ethernet, rule(0, 0, 0, 0.0, false)),
            ]
            .into_iter()
            .map(|(k, r)| (k.code().to_string(), r))
            .collect(),
        )
    }
}

impl BusRules {
    pub fn of(&self, kind: BusKind) -> BusRule {
        self.0.get(kind.code()).cloned().unwrap_or_default()
    }
}

/// What is wrong with a bus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BusProblem {
    TooManyDevices,
    NoAddress,
    BadAddress,
    DuplicateAddress,
    NotTerminated,
    TooLong,
    SupplyOverloaded,
    WrongProfile,
    NoMaster,
    NoPort,
    DuplicatePosition,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BusFinding {
    pub object: ObjectId,
    pub problem: BusProblem,
    /// a sentence for the list, German
    pub text: String,
}

fn ipv4(text: &str) -> Option<[u8; 4]> {
    let parts: Vec<u8> = text.trim().split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    <[u8; 4]>::try_from(parts).ok()
}

/// Is `address` one a device of `kind` may have under `rule`? The error says why not.
pub fn address_ok(kind: BusKind, address: &str, rule: &BusRule) -> Result<(), String> {
    let a = address.trim();
    match kind {
        BusKind::Knx => {
            let parts: Vec<u32> = a.split('.').map(|p| p.parse().ok()).collect::<Option<_>>().ok_or("eine KNX-Adresse hat die Form Bereich.Linie.Teilnehmer (1.1.5)")?;
            match parts[..] {
                [area, line, device] if area <= 15 && line <= 15 && device <= 255 => Ok(()),
                _ => Err("eine KNX-Adresse hat die Form Bereich.Linie.Teilnehmer mit Werten bis 15.15.255".into()),
            }
        }
        BusKind::ModbusTcp | BusKind::BacnetIp | BusKind::Ethernet => ipv4(a).map(|_| ()).ok_or_else(|| "eine IP-Adresse hat vier Zahlen von 0 bis 255".to_string()),
        _ => {
            let n: u32 = a.parse().map_err(|_| "die Adresse muss eine Zahl sein".to_string())?;
            if n < rule.address_first || n > rule.address_last {
                return Err(format!("die Adresse liegt zwischen {} und {}", rule.address_first, rule.address_last));
            }
            Ok(())
        }
    }
}

/// Is `address` inside `subnet` (`192.168.10.0/24`)?
fn in_subnet(address: &str, subnet: &str) -> Option<bool> {
    let (net, bits) = subnet.trim().split_once('/')?;
    let (net, bits, a) = (u32::from_be_bytes(ipv4(net)?), bits.trim().parse::<u32>().ok().filter(|b| *b <= 32)?, u32::from_be_bytes(ipv4(address)?));
    let mask = if bits == 0 { 0 } else { u32::MAX << (32 - bits) };
    Some(net & mask == a & mask)
}

impl Project {
    fn devices_of(&self, segment: Id<BusSegment>) -> Vec<(Id<BusDevice>, &BusDevice)> {
        let mut v: Vec<_> = self.objects().bus_devices.iter().filter(|(_, d)| d.segment == Some(segment)).collect();
        v.sort_by_key(|(id, d)| (if d.position == 0 { u32::MAX } else { d.position }, id.as_u32()));
        v
    }

    /// What breaks the limits of the buses: per segment the number of devices, termination, length, supply and the
    /// master, per device the address and the profile.
    pub fn bus_check(&self, cat: &dyn EngineeringCatalog, rules: &BusRules) -> Vec<BusFinding> {
        let mut out = Vec::new();
        let t = self.objects();
        for (sid, seg) in t.bus_segments.iter() {
            let object = ObjectId::BusSegment(sid);
            let rule = rules.of(seg.kind);
            let label = self.label(object);
            let devices = self.devices_of(sid);
            let mut say = |problem: BusProblem, object: ObjectId, text: String| out.push(BusFinding { object, problem, text });
            if rule.max_devices > 0 && devices.len() as u32 > rule.max_devices {
                say(BusProblem::TooManyDevices, object, format!("{label}: {} Geräte, aber {} erlaubt höchstens {}.", devices.len(), seg.kind.label(), rule.max_devices));
            }
            if rule.terminated && !(seg.terminated_first && seg.terminated_last) {
                let which = match (seg.terminated_first, seg.terminated_last) {
                    (false, false) => "am ersten und am letzten Gerät",
                    (false, true) => "am ersten Gerät",
                    _ => "am letzten Gerät",
                };
                say(BusProblem::NotTerminated, object, format!("{label}: der Abschluss fehlt {which}."));
            }
            if let (true, Some(len)) = (rule.max_length_m > 0.0, seg.length_m) {
                if len > rule.max_length_m {
                    say(BusProblem::TooLong, object, format!("{label}: {len} m, aber {} erlaubt höchstens {} m.", seg.kind.label(), rule.max_length_m));
                }
            }
            if rule.supply_ma > 0 {
                let load: u32 = devices.iter().filter_map(|(_, d)| cat.device_profile(&d.profile)).map(|p| p.supply_ma).sum();
                if load > rule.supply_ma {
                    say(BusProblem::SupplyOverloaded, object, format!("{label}: die Geräte brauchen {load} mA, die Speisung gibt {} mA.", rule.supply_ma));
                }
            }
            match (seg.master_station, seg.master_gateway) {
                (None, None) => say(BusProblem::NoMaster, object, format!("{label}: kein Master (Station oder Gateway).")),
                (Some(st), _) => {
                    let ports = t.stations.get(st).map(|s| s.ports.as_slice()).unwrap_or_default();
                    let need: PortMedium = seg.kind.medium();
                    if !ports.iter().any(|p| p.medium == need && (seg.port.is_empty() || p.name == seg.port)) {
                        say(
                            BusProblem::NoPort,
                            object,
                            format!("{label}: die Station hat keine Schnittstelle {}{}.", need.label(), if seg.port.is_empty() { String::new() } else { format!(" «{}»", seg.port) }),
                        );
                    }
                }
                _ => {}
            }
            let mut seen_address: BTreeMap<String, ObjectId> = BTreeMap::new();
            let mut seen_position: BTreeMap<u32, ObjectId> = BTreeMap::new();
            for (did, d) in &devices {
                let dobj = ObjectId::BusDevice(*did);
                let dlabel = self.label(dobj);
                if d.address.trim().is_empty() {
                    say(BusProblem::NoAddress, dobj, format!("{dlabel}: keine Adresse auf {label}."));
                } else if let Err(why) = address_ok(seg.kind, &d.address, &rule) {
                    say(BusProblem::BadAddress, dobj, format!("{dlabel}: «{}» ist keine gültige Adresse, {why}.", d.address.trim()));
                } else {
                    let key = d.address.trim().to_string();
                    if let Some(first) = seen_address.insert(key.clone(), dobj) {
                        say(BusProblem::DuplicateAddress, dobj, format!("{dlabel}: die Adresse {key} hat auf {label} schon {}.", self.label(first)));
                    }
                }
                if d.position > 0 {
                    if let Some(first) = seen_position.insert(d.position, dobj) {
                        say(BusProblem::DuplicatePosition, dobj, format!("{dlabel}: die Stelle {} in der Linie hat schon {}.", d.position, self.label(first)));
                    }
                }
                if let Some(p) = cat.device_profile(&d.profile) {
                    if p.bus != seg.kind.code() {
                        say(BusProblem::WrongProfile, dobj, format!("{dlabel}: das Profil «{}» spricht {}, das Segment {}.", p.name, p.bus, seg.kind.code()));
                    }
                }
                if let (Some(net), BusKind::ModbusTcp | BusKind::BacnetIp | BusKind::Ethernet) = (d.network.and_then(|n| t.networks.get(n)), seg.kind) {
                    if in_subnet(&d.address, &net.subnet) == Some(false) {
                        say(BusProblem::BadAddress, dobj, format!("{dlabel}: die Adresse {} liegt nicht im Netz {}.", d.address.trim(), net.subnet));
                    }
                }
            }
        }
        out
    }

    /// Gives the devices of `segment` that have none the lowest free address of the bus kind, and the ones not yet in
    /// the line the next places. KNX and IP addresses are the planner's. Gives what changed, for undo.
    pub fn bus_assign(&mut self, segment: Id<BusSegment>, rules: &BusRules) -> Result<Vec<Delta>, String> {
        self.bus_order(segment, rules, false)
    }

    /// Explicit renumbering follows the physical line. Ordinary assignment preserves addresses.
    pub fn bus_order(&mut self, segment: Id<BusSegment>, rules: &BusRules, renumber: bool) -> Result<Vec<Delta>, String> {
        let mut next = self.clone();
        let changes = next.order_devices(segment, rules, renumber)?;
        *self = next;
        Ok(changes)
    }

    fn order_devices(&mut self, segment: Id<BusSegment>, rules: &BusRules, renumber: bool) -> Result<Vec<Delta>, String> {
        let seg = self.objects().bus_segments.get(segment).cloned().ok_or("Das Segment gibt es nicht.")?;
        if matches!(seg.kind, BusKind::Knx | BusKind::ModbusTcp | BusKind::BacnetIp | BusKind::Ethernet) {
            return Err(format!("Die Adressen von {} vergibt der Planer.", seg.kind.label()));
        }
        let rule = rules.of(seg.kind);
        let devices: Vec<(Id<BusDevice>, BusDevice)> = self.devices_of(segment).into_iter().map(|(i, d)| (i, d.clone())).collect();
        let mut used: Vec<u32> = devices.iter().filter_map(|(_, d)| d.address.trim().parse().ok()).collect();
        let mut next_position = devices.iter().map(|(_, d)| d.position).max().unwrap_or(0);
        let mut deltas = Vec::new();
        for (index, (id, mut d)) in devices.into_iter().enumerate() {
            let before = d.clone();
            if renumber {
                let pos = u32::try_from(index).map_err(|_| "Zu viele Geräte.")?;
                d.position = pos.checked_add(1).ok_or("Zu viele Geräte.")?;
                d.address = rule.address_first.checked_add(pos).filter(|n| *n <= rule.address_last).ok_or_else(|| format!("Auf {} ist keine Adresse mehr frei.", seg.kind.label()))?.to_string();
            } else if d.address.trim().is_empty() {
                let free = (rule.address_first..=rule.address_last).find(|n| !used.contains(n)).ok_or_else(|| format!("Auf {} ist keine Adresse mehr frei.", seg.kind.label()))?;
                used.push(free);
                d.address = free.to_string();
            }
            if d.position == 0 {
                next_position = next_position.checked_add(1).ok_or("Keine freie Busposition.")?;
                d.position = next_position;
            }
            if d != before {
                deltas.push(self.apply(&Edit::Set(ObjectId::BusDevice(id), Object::BusDevice(d))).map_err(|e| e.to_string())?.delta);
            }
        }
        Ok(deltas)
    }
}

/// One value of a bus device as the register or address list shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ValueRow {
    pub segment: String,
    pub device: String,
    /// address of the device on the bus
    pub address: String,
    pub key: String,
    pub text: String,
    /// register, object or group object on the device
    pub register: String,
    pub data_type: String,
    pub scale: String,
}

/// One address of the address list: bus segment, device and address, in the order of the line.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AddressRow {
    pub segment: String,
    pub kind: String,
    pub position: u32,
    pub device: String,
    pub address: String,
    pub aggregate: String,
    pub network: String,
}

impl Project {
    /// The address list: every bus device in its segment, by segment name and place in the line; devices not on a bus
    /// come last.
    pub fn address_list(&self) -> Vec<AddressRow> {
        let t = self.objects();
        let mut rows: Vec<AddressRow> = Vec::new();
        for (sid, seg) in t.bus_segments.iter() {
            for (_, d) in self.devices_of(sid) {
                rows.push(AddressRow {
                    segment: seg.name.clone(),
                    kind: seg.kind.label().to_string(),
                    position: d.position,
                    device: d.name.clone(),
                    address: d.address.trim().to_string(),
                    aggregate: d.aggregate.and_then(|a| t.aggregates.get(a)).map(|a| a.tag()).unwrap_or_default(),
                    network: d.network.and_then(|n| t.networks.get(n)).map(|n| n.name.clone()).unwrap_or_default(),
                });
            }
        }
        rows.sort_by(|a, b| a.segment.cmp(&b.segment).then(a.position.cmp(&b.position)).then(a.device.cmp(&b.device)));
        for (_, d) in t.bus_devices.iter().filter(|(_, d)| d.segment.is_none()) {
            rows.push(AddressRow {
                segment: String::new(),
                kind: String::new(),
                position: 0,
                device: d.name.clone(),
                address: d.address.trim().to_string(),
                aggregate: String::new(),
                network: String::new(),
            });
        }
        rows
    }

    /// The values of the bus devices as their profiles give them (Modbus registers, MP-Bus values, M-Bus records,
    /// group objects), per device in the order of the address list. A device without a profile gives none.
    pub fn value_list(&self, cat: &dyn EngineeringCatalog, kind: Option<BusKind>) -> Vec<ValueRow> {
        let t = self.objects();
        let mut rows = Vec::new();
        for (_, d) in t.bus_devices.iter() {
            let Some(profile) = cat.device_profile(&d.profile) else { continue };
            let segment = d.segment.and_then(|id| t.bus_segments.get(id));
            let protocol = segment.map(|s| s.kind).or_else(|| BusKind::from_code(&profile.bus));
            if kind.is_some() && protocol != kind {
                continue;
            }
            for v in &profile.values {
                rows.push(ValueRow {
                    segment: segment.map(|s| s.name.clone()).unwrap_or_default(),
                    device: d.name.clone(),
                    address: d.address.trim().to_string(),
                    key: v.key.clone(),
                    text: v.text.clone(),
                    register: v.address.clone(),
                    data_type: v.data_type.clone(),
                    scale: v.scale.clone(),
                });
            }
        }
        rows.sort_by(|a, b| a.segment.cmp(&b.segment).then_with(|| a.address.parse::<u32>().ok().cmp(&b.address.parse::<u32>().ok())).then(a.register.cmp(&b.register)));
        rows
    }
}

#[cfg(test)]
#[path = "bus_tests.rs"]
mod tests;
