//! Checks on the attributes of the objects: potentials carried through the nets, different potentials or voltages in
//! one net, and a signal that does not fit the channel it is wired to.
//!
//! Works on model types only (sheets and the device register). A potential is set where it starts (a net that
//! carries one, a terminal of kind PE or N) and carried through the net and onward: through terminals, cable cores
//! and break points to their counterparts, also on other sheets. A finding rests only on values whose origin is not
//! [`Origin::Estimated`]; an estimate is shown in the report but never makes a finding by itself.

use kxewf::session::nets::Severity;
use kxmodel::{ChannelAttrs, Class, Devices, ElementId, Known, Net, Origin, Placement, PlacementId, PotentialKind, Sheet, SheetId, TerminalKind};
use std::collections::{BTreeSet, HashMap};

/// A sheet with its id and number, as the checks read it.
#[derive(Clone, Copy, Debug)]
pub struct SheetView<'a> {
    pub id: SheetId,
    pub page: i64,
    pub sheet: &'a Sheet,
}

/// An element on a sheet of the project (ids are only unique on their sheet).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjRef {
    pub sheet: SheetId,
    pub page: i64,
    pub id: ElementId,
}

/// A net of a sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NetRef {
    pub sheet: SheetId,
    pub page: i64,
    /// place in `Sheet::nets`
    pub net: usize,
}

/// Where a potential enters a net.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    /// an element of the net that names the source: a wire, a pin or a junction of the net, or the terminal's pin
    pub at: Option<ObjRef>,
    /// name as written (`L1`, `+24V`, `PE`)
    pub name: String,
    pub kind: Option<Known<PotentialKind>>,
    pub volts: Option<Known<f64>>,
}

impl Source {
    /// The kind, if it is not an estimate.
    fn firm_kind(&self) -> Option<PotentialKind> {
        self.kind.filter(|k| !k.is_estimated()).map(|k| k.value)
    }

    /// The voltage, if it is not an estimate.
    fn firm_volts(&self) -> Option<f64> {
        self.volts.filter(|v| !v.is_estimated()).map(|v| v.value)
    }
}

/// Nets that are conductively one: joined through terminals, cable cores and break points, across sheets.
#[derive(Clone, Debug, PartialEq)]
pub struct PotentialGroup {
    pub nets: Vec<NetRef>,
    /// what sets a potential in the group, estimates included
    pub sources: Vec<Source>,
}

impl PotentialGroup {
    /// The potential the group carries: the first source with the strongest origin of its kind.
    pub fn carried(&self) -> Option<&Source> {
        self.sources.iter().filter(|s| s.kind.is_some()).min_by_key(|s| s.kind.map(|k| k.origin).unwrap_or(Origin::Estimated))
    }
}

/// Which check found it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AttrRule {
    /// two different potentials in one net (PE on N, L1 on N)
    PotentialClash,
    /// potentials of different voltage in one net
    VoltageMix,
    /// a signal that does not fit the channel it is wired to
    SignalMismatch,
}

impl AttrRule {
    pub fn name(self) -> &'static str {
        self.rule().label()
    }

    /// The rule of the catalogue.
    pub fn rule(self) -> kxmodel::norm::RuleId {
        use kxmodel::norm::RuleId;
        match self {
            AttrRule::PotentialClash => RuleId::AttrPotentialClash,
            AttrRule::VoltageMix => RuleId::AttrVoltageMix,
            AttrRule::SignalMismatch => RuleId::AttrSignalMismatch,
        }
    }
}

/// One result of the checks.
#[derive(Clone, Debug, PartialEq)]
pub struct AttrFinding {
    pub rule: AttrRule,
    pub severity: Severity,
    /// the elements concerned, with their sheets (to select)
    pub objs: Vec<ObjRef>,
    /// German message for the user and the AI
    pub text: String,
}

/// Result of the checks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttrReport {
    /// the groups of nets in which at least one source sets a potential
    pub groups: Vec<PotentialGroup>,
    pub findings: Vec<AttrFinding>,
    /// every net of every sheet with the joined net it belongs to: nets with the same number are conductively one
    pub roots: HashMap<(SheetId, usize), usize>,
}

impl AttrReport {
    /// The group a net belongs to, if it carries a potential.
    pub fn potential_of(&self, sheet: SheetId, net: usize) -> Option<&PotentialGroup> {
        self.groups.iter().find(|g| g.nets.iter().any(|n| n.sheet == sheet && n.net == net))
    }
}

/// Runs the checks over the sheets of a project.
pub fn check(sheets: &[SheetView], devices: &Devices) -> AttrReport {
    let mut offsets = Vec::with_capacity(sheets.len());
    let mut total = 0;
    for v in sheets {
        offsets.push(total);
        total += v.sheet.nets.len();
    }
    let nodes: Vec<(usize, usize)> = sheets.iter().enumerate().flat_map(|(si, v)| (0..v.sheet.nets.len()).map(move |n| (si, n))).collect();
    let node = |si: usize, pin: ElementId| sheets[si].sheet.net_of(pin).map(|n| offsets[si] + n);

    let mut dsu = Dsu::new(total);
    join(sheets, devices, &node, &mut dsu);

    // sources per node
    let mut sources: Vec<Vec<Source>> = vec![Vec::new(); total];
    for (si, v) in sheets.iter().enumerate() {
        for (ni, net) in v.sheet.nets.iter().enumerate() {
            let Some(p) = &net.potential else { continue };
            let at = first_of(net).map(|id| ObjRef { sheet: v.id, page: v.page, id });
            sources[offsets[si] + ni].push(Source { at, name: p.name.value.clone(), kind: Some(p.kind), volts: p.volts });
        }
        for d in v.sheet.devices.iter().filter(|d| d.class == Class::Terminal) {
            let Some(kind) = d.placement.and_then(|p| devices.placement(p)).and_then(|i| i.terminal) else { continue };
            let (potential, name) = match kind.value {
                TerminalKind::PE => (PotentialKind::PE, "PE"),
                TerminalKind::N => (PotentialKind::N, "N"),
                _ => continue,
            };
            let mut seen = BTreeSet::new();
            for pin in &d.pins {
                let Some(n) = node(si, pin.id).filter(|n| seen.insert(*n)) else { continue };
                sources[n].push(Source { at: Some(ObjRef { sheet: v.id, page: v.page, id: pin.id }), name: name.into(), kind: Some(Known::new(potential, kind.origin)), volts: None });
            }
        }
    }

    // channels and field devices per node
    let mut ends: HashMap<usize, Ends> = HashMap::new();
    for (si, v) in sheets.iter().enumerate() {
        for d in v.sheet.devices.iter().chain(v.sheet.locked_devices.iter()) {
            let Some(pid) = d.placement else { continue };
            let Some(info) = devices.placement(pid) else { continue };
            let Some(attrs) = attrs_of(devices, pid) else { continue };
            let is_channel = matches!(info.class, Class::PlcChannel | Class::PlcModule);
            if !is_channel && !info.class.is_field() {
                continue;
            }
            for pin in &d.pins {
                let Some(n) = node(si, pin.id) else { continue };
                let group = ends.entry(dsu.find(n)).or_default();
                let list = if is_channel { &mut group.channels } else { &mut group.devices };
                if !list.iter().any(|e| e.placement == pid) {
                    list.push(End { placement: pid, pin: ObjRef { sheet: v.id, page: v.page, id: pin.id }, attrs: attrs.clone() });
                }
            }
        }
    }

    let mut by_root: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for n in 0..total {
        by_root.entry(dsu.find(n)).or_default().push(n);
    }
    let mut report = AttrReport::default();
    for (n, (si, net)) in nodes.iter().enumerate() {
        report.roots.insert((sheets[*si].id, *net), dsu.find(n));
    }
    for (root, members) in by_root {
        let group_sources: Vec<Source> = members.iter().flat_map(|n| sources[*n].iter().cloned()).collect();
        if !group_sources.is_empty() {
            let nets = members.iter().map(|n| NetRef { sheet: sheets[nodes[*n].0].id, page: sheets[nodes[*n].0].page, net: nodes[*n].1 }).collect();
            let group = PotentialGroup { nets, sources: group_sources };
            clashes(&group, &mut report.findings);
            report.groups.push(group);
        }
        if let Some(e) = ends.get(&root) {
            signals(e, devices, &mut report.findings);
        }
    }
    report
}

/// A channel or a field device with a pin in a group.
struct End {
    placement: PlacementId,
    pin: ObjRef,
    attrs: ChannelAttrs,
}

#[derive(Default)]
struct Ends {
    channels: Vec<End>,
    devices: Vec<End>,
}

/// Attributes of a placement, or of its main symbol when it has none (a part of a field device).
fn attrs_of(devices: &Devices, pid: PlacementId) -> Option<&ChannelAttrs> {
    let info = devices.placement(pid)?;
    info.channel.as_ref().or_else(|| info.master.and_then(|m| devices.placement(m)).and_then(|m| m.channel.as_ref()))
}

/// An element that stands for the net.
fn first_of(net: &Net) -> Option<ElementId> {
    net.wires.first().or(net.pins.first()).or(net.junctions.first()).copied()
}

/// Joins the nets that continue into each other: the sides of a terminal and of a cable core, a break point and its
/// counterpart or main symbol (also on another sheet).
fn join(sheets: &[SheetView], devices: &Devices, node: &dyn Fn(usize, ElementId) -> Option<usize>, dsu: &mut Dsu) {
    let mut at: HashMap<PlacementId, (usize, usize)> = HashMap::new();
    for (si, v) in sheets.iter().enumerate() {
        for (di, d) in v.sheet.devices.iter().enumerate() {
            if let Some(p) = d.placement {
                at.entry(p).or_insert((si, di));
            }
        }
    }
    let first_net = |si: usize, d: &Placement| d.pins.iter().find_map(|p| node(si, p.id));
    for (si, v) in sheets.iter().enumerate() {
        for d in &v.sheet.devices {
            let nets: Vec<usize> = d.pins.iter().filter_map(|p| node(si, p.id)).collect();
            match d.class {
                Class::Terminal => nets.windows(2).for_each(|w| dsu.union(w[0], w[1])),
                Class::Cable if d.pins.len() == 2 => nets.windows(2).for_each(|w| dsu.union(w[0], w[1])),
                Class::Break => {
                    // a break point continues at its counterpart and at its main symbol
                    let Some(info) = d.placement.and_then(|p| devices.placement(p)) else { continue };
                    for other in [info.partner, info.master].into_iter().flatten() {
                        let Some(&(sj, dj)) = at.get(&other) else { continue };
                        if let (Some(a), Some(b)) = (nets.first(), first_net(sj, &sheets[sj].sheet.devices[dj])) {
                            dsu.union(*a, b);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// Two potentials that may not meet: different kinds (PEN covers PE and N), or two named ones of the kind `Other`
/// with different names.
fn clash(a: &Source, b: &Source) -> bool {
    let (Some(ka), Some(kb)) = (a.firm_kind(), b.firm_kind()) else { return false };
    let pen = |x: PotentialKind, y: PotentialKind| x == PotentialKind::PEN && matches!(y, PotentialKind::PE | PotentialKind::N | PotentialKind::PEN);
    if pen(ka, kb) || pen(kb, ka) {
        return false;
    }
    if ka == PotentialKind::Other && kb == PotentialKind::Other {
        return squash(&a.name) != squash(&b.name);
    }
    ka != kb
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase()
}

/// Potentials and voltages that meet in one group.
fn clashes(group: &PotentialGroup, out: &mut Vec<AttrFinding>) {
    let s = &group.sources;
    let mut involved: Vec<&Source> = Vec::new();
    for (i, a) in s.iter().enumerate() {
        for b in &s[i + 1..] {
            if clash(a, b) {
                for x in [a, b] {
                    if !involved.contains(&x) {
                        involved.push(x);
                    }
                }
            }
        }
    }
    if !involved.is_empty() {
        let names = list_of(involved.iter().map(|x| x.name.trim().to_string()));
        out.push(AttrFinding {
            rule: AttrRule::PotentialClash,
            severity: Severity::Error,
            objs: involved.iter().filter_map(|x| x.at).collect(),
            text: format!("Verschiedene Potentiale im selben Netz: {names}{}", sheets_of(&involved)),
        });
    }
    // voltages: reference potentials (0 V) do not count
    let mut firm: Vec<(&Source, f64)> = s.iter().filter_map(|x| x.firm_volts().filter(|v| *v > 0.5).map(|v| (x, v))).collect();
    firm.sort_by(|a, b| a.1.total_cmp(&b.1));
    if firm.len() >= 2 && firm.last().map(|l| l.1).unwrap_or(0.0) - firm[0].1 > 0.5 {
        let mut volts: Vec<f64> = firm.iter().map(|f| f.1).collect();
        volts.dedup_by(|a, b| (*a - *b).abs() <= 0.5);
        let involved: Vec<&Source> = firm.iter().map(|f| f.0).collect();
        out.push(AttrFinding {
            rule: AttrRule::VoltageMix,
            severity: Severity::Error,
            objs: involved.iter().filter_map(|x| x.at).collect(),
            text: format!("Verschiedene Spannungen im selben Netz: {}{}", list_of(volts.iter().map(|v| format!("{} V", format_volts(*v)))), sheets_of(&involved)),
        });
    }
}

fn format_volts(v: f64) -> String {
    format!("{}", (v * 10.0).round() / 10.0).replace('.', ",")
}

/// `a`, `a und b`, `a, b und c`; each entry once.
fn list_of(items: impl Iterator<Item = String>) -> String {
    let mut v: Vec<String> = Vec::new();
    for i in items {
        if !v.contains(&i) {
            v.push(i);
        }
    }
    match v.len() {
        0 | 1 => v.join(""),
        n => format!("{} und {}", v[..n - 1].join(", "), v[n - 1]),
    }
}

/// ` (Blatt 102, 104)` for the sheets of the sources.
fn sheets_of(sources: &[&Source]) -> String {
    let pages: BTreeSet<i64> = sources.iter().filter_map(|s| s.at.map(|a| a.page)).collect();
    match pages.len() {
        0 => String::new(),
        1 => format!(" (Blatt {})", pages.iter().next().unwrap_or(&0)),
        _ => format!(" (Blätter {})", pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ")),
    }
}

/// Field devices whose signal does not fit the channel they are wired to.
fn signals(ends: &Ends, devices: &Devices, out: &mut Vec<AttrFinding>) {
    let tag = |pid: PlacementId| devices.device_of(pid).map(|d| format!("-{}", d.tag)).unwrap_or_else(|| "Gerät".to_string());
    for d in &ends.devices {
        let Some(signal) = d.attrs.signal.filter(|s| !s.is_estimated()).map(|s| s.value) else { continue };
        for c in &ends.channels {
            let class = c.attrs.class.filter(|k| !k.is_estimated()).map(|k| k.value);
            let offered = c.attrs.signal.filter(|k| !k.is_estimated()).map(|k| k.value);
            let wrong_class = class.is_some_and(|k| !signal.classes().contains(&k));
            let wrong_signal = offered.is_some_and(|o| !o.covers(signal));
            if !(wrong_class || wrong_signal) {
                continue;
            }
            let what = match (class, offered) {
                (Some(k), _) => k.label().to_string(),
                (None, Some(o)) => format!("Kanal für {}", o.label()),
                (None, None) => "Kanal".to_string(),
            };
            let name = c.attrs.address.as_ref().map(|a| a.value.clone()).filter(|a| !a.is_empty()).unwrap_or_else(|| tag(c.placement));
            out.push(AttrFinding {
                rule: AttrRule::SignalMismatch,
                severity: Severity::Error,
                objs: vec![d.pin, c.pin],
                text: format!("Signal {} von {} passt nicht an {what} {name} ({})", signal.label(), tag(d.placement), tag(c.placement)),
            });
        }
    }
}

/// Union-find over the nets; the smaller index stays the root.
struct Dsu(Vec<usize>);

impl Dsu {
    fn new(n: usize) -> Dsu {
        Dsu((0..n).collect())
    }

    fn find(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a.max(b)] = a.min(b);
    }
}
