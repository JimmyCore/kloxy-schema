//! Wiring rules: what is wired to the connections of a device against what its type says. A connection gets a
//! potential above its voltage or of the wrong current, a potential of the wrong role (L on PE), a signal it cannot
//! read; a device is drawn with connections its type does not have; a supply or a fuse feeds more than it is rated
//! for.
//!
//! Works on model types only: the sheets, the device register, the potentials of the attribute checks and what is known
//! of each device beyond the sheets ([`DeviceFacts`]), so drawings by mouse, AI and generator are checked alike. A value
//! that is an estimate on either side gives a warning, firm values give an error.

use crate::checks::attributes::{AttrReport, ObjRef, PotentialGroup, SheetView, Source};
use kxcatalog::{Conn, ConnRole, Current, DeviceType, Origin as CatOrigin, Status};
use kxmodel::connections::Severity;
use kxmodel::{Class, DeviceId, Devices, Origin, PlacementId, PotentialKind, Signal};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What the rules know of a device beyond the sheets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceFacts {
    /// its type, from its article
    pub ty: Option<DeviceType>,
    /// the options chosen for it
    pub chosen: Vec<String>,
    /// power it draws in VA (from its article)
    pub va: Option<f64>,
}

/// The facts of each device.
pub type FactsOf = HashMap<DeviceId, DeviceFacts>;

/// Which wiring rule found it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WiringRule {
    /// a potential above the connection's voltage, or AC on a DC connection and the other way
    Voltage,
    /// a potential that does not fit the connection's role (L on PE, PE on N)
    Role,
    /// a signal the connection cannot read
    Signal,
    /// a connection drawn that the device's type does not have
    Contacts,
    /// a supply or a fuse that feeds more than it is rated for
    Overload,
}

impl WiringRule {
    pub fn label(self) -> &'static str {
        self.rule().label()
    }

    /// The rule of the catalogue.
    pub fn rule(self) -> kxmodel::norm::RuleId {
        use kxmodel::norm::RuleId;
        match self {
            WiringRule::Voltage => RuleId::WireVoltage,
            WiringRule::Role => RuleId::WireRole,
            WiringRule::Signal => RuleId::WireSignal,
            WiringRule::Contacts => RuleId::WireContacts,
            WiringRule::Overload => RuleId::WireOverload,
        }
    }
}

/// One result of the wiring rules.
#[derive(Clone, Debug, PartialEq)]
pub struct WiringFinding {
    pub rule: WiringRule,
    pub severity: Severity,
    /// the elements concerned, with their sheets (to select)
    pub objs: Vec<ObjRef>,
    /// German message for the user and the AI
    pub text: String,
}

/// A pin of a device on a sheet: its connection name, the joined net it is in, and the pin.
struct DevPin {
    placement: PlacementId,
    conn: String,
    root: Option<usize>,
    at: ObjRef,
}

/// Runs the wiring rules. `report`: the attribute checks over the same sheets (the joined nets and their potentials).
pub fn check(sheets: &[SheetView], devices: &Devices, report: &AttrReport, facts: &FactsOf) -> Vec<WiringFinding> {
    let groups: HashMap<usize, &PotentialGroup> = report.groups.iter().filter_map(|g| g.nets.first().and_then(|n| report.roots.get(&(n.sheet, n.net))).map(|r| (*r, g))).collect();
    let mut pins: BTreeMap<DeviceId, Vec<DevPin>> = BTreeMap::new();
    for v in sheets {
        for d in v.sheet.devices.iter().chain(v.sheet.locked_devices.iter()) {
            let Some(pid) = d.placement else { continue };
            let Some(dev) = devices.device_of(pid).map(|x| x.id) else { continue };
            for p in &d.pins {
                let root = v.sheet.net_of(p.id).and_then(|n| report.roots.get(&(v.id, n)).copied());
                pins.entry(dev).or_default().push(DevPin { placement: pid, conn: p.name.trim().to_string(), root, at: ObjRef { sheet: v.id, page: v.page, id: p.id } });
            }
        }
    }
    let tag = |dev: DeviceId| devices.device(dev).map(|d| format!("-{}", d.tag.trim().trim_start_matches('-'))).unwrap_or_else(|| "Gerät".into());
    let mut out = Vec::new();
    for (dev, list) in &pins {
        let Some(f) = facts.get(dev) else { continue };
        let Some(ty) = &f.ty else { continue };
        let conns: Vec<&Conn> = ty.connections_with(&f.chosen).into_iter().map(|(c, _)| c).collect();
        contacts(*dev, list, ty, &conns, &tag, &mut out);
        let mut seen: BTreeSet<(String, WiringRule)> = BTreeSet::new();
        for p in list {
            let Some(c) = find(&conns, &p.conn) else { continue };
            let Some(g) = p.root.and_then(|r| groups.get(&r)) else { continue };
            let Some(carried) = g.carried() else { continue };
            for (rule, text, firm) in [voltage(c, carried), role(c, carried)].into_iter().flatten() {
                if seen.insert((c.name.clone(), rule)) {
                    let at: Vec<ObjRef> = std::iter::once(p.at).chain(carried.at).collect();
                    out.push(WiringFinding { rule, severity: severity(firm), objs: at, text: format!("Anschluss {} von {}: {text}", c.name, tag(*dev)) });
                }
            }
        }
        signals(*dev, list, &conns, &pins, devices, &tag, &mut out);
        overload(*dev, list, ty, &conns, &pins, &groups, devices, facts, &tag, &mut out);
    }
    out
}

/// The connection of this name.
fn find<'a>(conns: &[&'a Conn], name: &str) -> Option<&'a Conn> {
    conns.iter().find(|c| c.name == name).copied()
}

fn severity(firm: bool) -> Severity {
    if firm {
        Severity::Error
    } else {
        Severity::Warning
    }
}

fn firm_conn(c: &Conn) -> bool {
    c.origin != CatOrigin::Estimated
}

fn firm(k: Option<kxmodel::Known<impl Copy>>) -> bool {
    k.is_some_and(|k| k.origin != Origin::Estimated)
}

fn ac(kind: PotentialKind) -> bool {
    matches!(kind, PotentialKind::L1 | PotentialKind::L2 | PotentialKind::L3 | PotentialKind::N)
}

fn dc(kind: PotentialKind) -> bool {
    matches!(kind, PotentialKind::DcPlus | PotentialKind::DcZero)
}

/// A potential above the connection's voltage, or of the other current.
fn voltage(c: &Conn, p: &Source) -> Option<(WiringRule, String, bool)> {
    let kind = p.kind?;
    if let (Some(max), Some(v)) = (c.limits.volts, p.volts) {
        if v.value > max + 0.5 {
            return Some((WiringRule::Voltage, format!("für {} V, das Netz führt {} V ({}).", num(max), num(v.value), p.name.trim()), firm_conn(c) && firm(p.volts)));
        }
    }
    let wrong = match c.limits.current? {
        Current::Dc if ac(kind.value) => "für Gleichspannung, das Netz führt Wechselspannung",
        Current::Ac if dc(kind.value) => "für Wechselspannung, das Netz führt Gleichspannung",
        _ => return None,
    };
    Some((WiringRule::Voltage, format!("{wrong} ({}).", p.name.trim()), firm_conn(c) && firm(p.kind)))
}

/// The potential kinds a role may carry; `None` when the role says nothing about it.
fn fits(role: ConnRole, kind: PotentialKind) -> Option<bool> {
    use PotentialKind as K;
    if kind == K::Other {
        return None;
    }
    let ok = match role {
        ConnRole::L => matches!(kind, K::L1 | K::L2 | K::L3),
        ConnRole::N => matches!(kind, K::N | K::PEN),
        ConnRole::Pe => matches!(kind, K::PE | K::PEN),
        ConnRole::Plus => kind == K::DcPlus,
        ConnRole::Zero => kind == K::DcZero,
        _ => return None,
    };
    Some(ok)
}

/// A potential that does not fit the connection's role.
fn role(c: &Conn, p: &Source) -> Option<(WiringRule, String, bool)> {
    let kind = p.kind?;
    if fits(c.role, kind.value)? {
        return None;
    }
    Some((WiringRule::Role, format!("{} liegt auf {}.", c.role.label(), p.name.trim()), firm_conn(c) && firm(p.kind)))
}

/// Connections drawn that the type (with the chosen options) does not have: more contacts than the device has.
fn contacts(dev: DeviceId, list: &[DevPin], ty: &DeviceType, conns: &[&Conn], tag: &dyn Fn(DeviceId) -> String, out: &mut Vec<WiringFinding>) {
    let mut names: Vec<&str> = Vec::new();
    let mut at = Vec::new();
    for p in list.iter().filter(|p| !p.conn.is_empty() && find(conns, &p.conn).is_none()) {
        if !names.contains(&p.conn.as_str()) {
            names.push(&p.conn);
        }
        at.push(p.at);
    }
    if names.is_empty() {
        return;
    }
    let what = if names.len() == 1 { format!("Anschluss {} ist gezeichnet, den", names[0]) } else { format!("Anschlüsse {} sind gezeichnet, die", names.join(", ")) };
    out.push(WiringFinding {
        rule: WiringRule::Contacts,
        severity: severity(ty.meta.status == Status::Released),
        objs: at,
        text: format!("{}: {what} hat der Typ {} nicht (mehr gezeichnet, als das Gerät hat).", tag(dev), ty.typ),
    });
}

/// Field devices on a connection that reads only some signals, whose signal is not among them.
fn signals(dev: DeviceId, list: &[DevPin], conns: &[&Conn], pins: &BTreeMap<DeviceId, Vec<DevPin>>, devices: &Devices, tag: &dyn Fn(DeviceId) -> String, out: &mut Vec<WiringFinding>) {
    let mut seen: BTreeSet<(String, DeviceId)> = BTreeSet::new();
    for p in list {
        let Some(c) = find(conns, &p.conn).filter(|c| !c.limits.signals.is_empty()) else { continue };
        let Some(root) = p.root else { continue };
        let offered: Vec<Signal> = c.limits.signals.iter().filter_map(|s| Signal::parse_loose(s)).collect();
        if offered.is_empty() {
            continue;
        }
        for (other, others) in pins.iter().filter(|(o, _)| **o != dev) {
            for q in others.iter().filter(|q| q.root == Some(root)) {
                let Some(info) = devices.placement(q.placement) else { continue };
                let attrs = info.channel.as_ref().or_else(|| info.master.and_then(|m| devices.placement(m)).and_then(|m| m.channel.as_ref()));
                let is_field = info.class.is_field() || info.master.and_then(|m| devices.placement(m)).is_some_and(|m| m.class.is_field());
                let Some(need) = attrs.and_then(|a| a.signal).filter(|_| is_field) else { continue };
                if offered.iter().any(|o| o.covers(need.value)) || !seen.insert((c.name.clone(), *other)) {
                    continue;
                }
                let reads = offered.iter().map(|s| s.label()).collect::<Vec<_>>().join(", ");
                out.push(WiringFinding {
                    rule: WiringRule::Signal,
                    severity: severity(firm_conn(c) && need.origin != Origin::Estimated),
                    objs: vec![p.at, q.at],
                    text: format!("Signal {} von {} passt nicht an Anschluss {} von {} (liest {reads}).", need.value.label(), tag(*other), c.name, tag(dev)),
                });
            }
        }
    }
}

/// A supply (connection of role `+` with a rated current) or a fuse (a protective device with a rated current at its
/// outgoing connections, the even numbers) that feeds devices drawing more current than rated. The current of a load
/// is its power over the voltage of the net.
#[allow(clippy::too_many_arguments)]
fn overload(
    dev: DeviceId,
    list: &[DevPin],
    ty: &DeviceType,
    conns: &[&Conn],
    pins: &BTreeMap<DeviceId, Vec<DevPin>>,
    groups: &HashMap<usize, &PotentialGroup>,
    devices: &Devices,
    facts: &FactsOf,
    tag: &dyn Fn(DeviceId) -> String,
    out: &mut Vec<WiringFinding>,
) {
    let protective = devices.device(dev).is_some_and(|d| d.class == Class::Protection);
    let outgoing = |c: &Conn| if protective { c.name.trim().parse::<u32>().is_ok_and(|n| n % 2 == 0) } else { c.role == ConnRole::Plus };
    let mut worst: Option<Load> = None;
    let mut done: BTreeSet<usize> = BTreeSet::new();
    for p in list {
        let Some(c) = find(conns, &p.conn).filter(|c| outgoing(c)) else { continue };
        let Some(rated) = c.limits.amps else { continue };
        let Some(root) = p.root.filter(|r| done.insert(*r)) else { continue };
        let carried = groups.get(&root).and_then(|g| g.carried());
        let (volts, firm_volts) = match carried.and_then(|s| s.volts).filter(|v| v.value > 0.5) {
            Some(v) => (v.value, v.origin != Origin::Estimated),
            None => match c.limits.volts {
                Some(v) if v > 0.5 => (v, firm_conn(c)),
                _ => continue,
            },
        };
        let mut loads: Vec<(DeviceId, f64)> = Vec::new();
        let mut at = vec![p.at];
        for (other, others) in pins.iter().filter(|(o, _)| **o != dev) {
            let Some(va) = facts.get(other).and_then(|f| f.va).filter(|v| *v > 0.0) else { continue };
            if let Some(q) = others.iter().find(|q| q.root == Some(root)) {
                loads.push((*other, va / volts));
                at.push(q.at);
            }
        }
        let sum: f64 = loads.iter().map(|l| l.1).sum();
        if sum > rated + 1e-6 && worst.as_ref().is_none_or(|w| sum - rated > w.sum - w.rated) {
            worst = Some(Load { sum, rated, loads, at, firm: firm_conn(c) && firm_volts });
        }
    }
    let Some(Load { sum, rated, loads, at, firm }) = worst else { return };
    let what = if protective { "Sicherung" } else { "Netzgerät" };
    let list = loads.iter().map(|(d, a)| format!("{} {} A", tag(*d), num(*a))).collect::<Vec<_>>().join(", ");
    out.push(WiringFinding {
        rule: WiringRule::Overload,
        severity: severity(firm),
        objs: at,
        text: format!("{what} {} ({}) ist für {} A, angeschlossen sind {} A: {list}.", tag(dev), ty.typ, num(rated), num(sum)),
    });
}

/// What an outgoing connection feeds: the loads' currents against its rating.
struct Load {
    sum: f64,
    rated: f64,
    loads: Vec<(DeviceId, f64)>,
    at: Vec<ObjRef>,
    firm: bool,
}

/// A number as written in German texts: at most two decimals, comma.
fn num(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    format!("{r}").replace('.', ",")
}
