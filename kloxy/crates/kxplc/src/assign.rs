//! Putting data points on channels: the check of a single assignment (used before every assignment, so
//! wrong ones are refused instead of reported later) and the automatic assignment.

use crate::catalog::Catalog;
use crate::check::{Finding, Fix, Severity};
use crate::layout::{address, layout, Layout, WATCHDOG_ADDRESS};
use crate::model::{Channel, ConfigKind, Kind, ModuleType};
use crate::project::{PlcProject, Station};
use crate::signal::{IoClass, Signal};
use std::collections::HashSet;

/// A data point that needs a hardware channel.
#[derive(Clone, Debug, PartialEq)]
pub struct Demand {
    /// `L01.TF21.X01`
    pub dp: String,
    /// field device as shown (AKS or equipment designation)
    pub device: String,
    pub class: IoClass,
    /// signal of the field device, when its article says it
    pub signal: Option<Signal>,
    pub text: String,
}

/// The module type that owns the channels of `slot` (the head for RIO stations).
pub fn module_type<'a>(cat: &'a Catalog, st: &Station, l: &Layout, slot: u16) -> Option<&'a ModuleType> {
    if l.rio {
        return if slot == 0 { cat.get(&st.head) } else { None };
    }
    st.module_at(slot).and_then(|p| cat.get(&p.typ))
}

/// Signal as the channel sees it: a 24 VDC device on an output is a load, on an input a contact.
fn normalise(class: Option<IoClass>, signal: Option<Signal>) -> Option<Signal> {
    match (class, signal) {
        (Some(IoClass::Do), Some(Signal::Di24)) => Some(Signal::Do24),
        (Some(IoClass::Di), Some(Signal::Do24)) => Some(Signal::Di24),
        _ => signal,
    }
}

/// Whether the channel can carry the signal of the device (any setting).
fn offers(ch: &Channel, class: Option<IoClass>, need: Signal) -> bool {
    // a relay contact switches any binary load
    if ch.kind == Kind::Relay && class != Some(IoClass::Di) && need.is_binary() && !matches!(need, Signal::Contact) {
        return true;
    }
    ch.offers(need)
}

/// Reuse the layout and occupancy of one immutable station when reconciling existing assignments.
pub struct StationChecks<'a> {
    cat: &'a Catalog,
    station: &'a Station,
    layout: Layout,
    conflicts: std::collections::BTreeMap<(u16, String), Finding>,
}

impl<'a> StationChecks<'a> {
    pub fn new(cat: &'a Catalog, station: &'a Station) -> Self {
        let conflicts =
            crate::check::channel_uses(station).into_iter().filter_map(|((slot, ch), dps)| crate::check::shared_channel(station, slot, &ch, &dps).map(|finding| ((slot, ch), finding))).collect();
        Self { cat, station, layout: layout(cat, station), conflicts }
    }

    /// Check the physical endpoint against the current demand, even if the saved class is stale.
    pub fn errors(&self, slot: u16, channel: &str, class: IoClass, signal: Option<Signal>) -> impl Iterator<Item = Finding> {
        let mut findings = check_use_in(self.cat, self.station, &self.layout, slot, channel, Some(class), signal);
        if !self.conflicts.is_empty() {
            findings.extend(self.conflicts.get(&(slot, channel.to_ascii_uppercase())).cloned());
        }
        findings.into_iter().filter(|f| f.severity == Severity::Error)
    }
}

/// Checks one prospective (or existing) use of a channel. Errors mean: refuse the assignment.
pub fn check_use(cat: &Catalog, st: &Station, slot: u16, channel: &str, class: Option<IoClass>, signal: Option<Signal>) -> Vec<Finding> {
    let l = layout(cat, st);
    check_use_in(cat, st, &l, slot, channel, class, signal)
}

pub(crate) fn check_use_in(cat: &Catalog, st: &Station, l: &Layout, slot: u16, channel: &str, class: Option<IoClass>, signal: Option<Signal>) -> Vec<Finding> {
    let at = |code: &'static str, sev: Severity, msg: String| Finding::new(code, sev, msg).at(st.id, Some(slot), Some(channel));
    let Some(m) = module_type(cat, st, l, slot) else {
        return vec![at("PLC010", Severity::Error, format!("{}: in Steckplatz {slot} steckt kein Modul.", st.tag))];
    };
    let Some(ch) = m.channel(channel) else {
        let names: Vec<&str> = m.channels.iter().map(|c| c.name.as_str()).collect();
        return vec![at("PLC010", Severity::Error, format!("{} hat keinen Kanal {channel} (vorhanden: {}).", m.typ, names.join(", ")))];
    };
    let mut out = Vec::new();
    let tag = st.module_tag(slot);
    if let Some(c) = class {
        if !ch.kind.serves(c) {
            // the wrong kind of channel says it all; signal and setting would only repeat it
            out.push(at("PLC013", Severity::Error, format!("{tag} {}: Kanal ist {}, der Datenpunkt braucht {} ({}).", ch.name, ch.kind.code(), c.code(), c.label())).src(m));
            return out;
        }
    }
    let need = normalise(class, signal);
    if let Some(s) = need {
        if let Some(c) = class {
            // binary voltages (24 VDC, 230 VAC) exist on both sides: contact on an input, load on an output
            let binary = matches!(c, IoClass::Di | IoClass::Do) && s.is_binary();
            if !binary && !s.classes().contains(&c) {
                out.push(at("PLC014", Severity::Warning, format!("{tag} {}: Gerät liefert {}, das passt nicht zu einem {} ({}).", ch.name, s.label(), c.code(), c.label())));
            }
        }
        if !offers(ch, class, s) {
            let can: Vec<&str> = ch.signals.iter().map(|x| x.label()).collect();
            out.push(at("PLC014", Severity::Error, format!("{tag} {}: Kanal kann kein {} (kann: {}).", ch.name, s.label(), can.join(", "))).src(m));
        } else if matches!(ch.config, ConfigKind::Jumper | ConfigKind::Dip) {
            let fitting = ch.options_for(s);
            match st.config_of(slot, &ch.name, l.rio) {
                None => {
                    let keys: Vec<&str> = fitting.iter().map(|o| o.key.as_str()).collect();
                    let mut f =
                        at("PLC015", Severity::Error, format!("{tag} {}: {} nicht eingestellt, {} braucht {} {}.", ch.name, ch.config.label(), s.label(), ch.config.label(), keys.join(" oder ")))
                            .src(m);
                    if let Some(o) = fitting.first() {
                        f.fix = Some(Fix {
                            label: format!("{} {} auf {}", ch.config.label(), ch.name, o.key),
                            command: "plc.config".into(),
                            arg: format!("station={};steckplatz={slot};kanal={};stellung={}", st.id, ch.name, o.key),
                        });
                    }
                    out.push(f);
                }
                Some(k) => {
                    let ok = ch.option(k).is_some_and(|o| o.signals.iter().any(|x| x.covers(s)));
                    if !ok {
                        let keys: Vec<&str> = fitting.iter().map(|o| o.key.as_str()).collect();
                        let mut f = at("PLC015", Severity::Error, format!("{tag} {}: {} steht auf {k}, {} braucht {}.", ch.name, ch.config.label(), s.label(), keys.join(" oder "))).src(m);
                        if let Some(o) = fitting.first() {
                            f.fix = Some(Fix {
                                label: format!("{} {} auf {}", ch.config.label(), ch.name, o.key),
                                command: "plc.config".into(),
                                arg: format!("station={};steckplatz={slot};kanal={};stellung={}", st.id, ch.name, o.key),
                            });
                        }
                        out.push(f);
                    }
                }
            }
        }
    } else if matches!(ch.config, ConfigKind::Jumper | ConfigKind::Dip) && st.config_of(slot, &ch.name, l.rio).is_none() {
        out.push(at("PLC015", Severity::Warning, format!("{tag} {}: Signal des Geräts unbekannt, {} nicht eingestellt.", ch.name, ch.config.label())));
    }
    if address(l, slot, ch.index) == Some(WATCHDOG_ADDRESS) {
        out.push(at("PLC007", Severity::Error, format!("{tag} {}: Adresse 255 gehört dem Hardware-Watchdog der CPU und ist nicht nutzbar.", ch.name)).cite("27-600 ENG10, A.4"));
    }
    out
}

/// Options of the automatic assignment.
#[derive(Clone, Debug)]
pub struct AutoOptions {
    /// channels kept free on every card
    pub spare_channels: u8,
    /// set jumpers/DIP switches of free channels to what the device needs
    pub set_config: bool,
}

impl Default for AutoOptions {
    fn default() -> Self {
        AutoOptions { spare_channels: 0, set_config: true }
    }
}

/// One proposed assignment.
#[derive(Clone, Debug, PartialEq)]
pub struct Proposal {
    pub station: u32,
    pub slot: u16,
    pub channel: String,
    pub dp: String,
    /// setting to make (jumper/DIP), when needed
    pub config: Option<String>,
}

/// Assigns data points without a channel to free, fitting channels of one station. Dedicated channels
/// before universal ones, slot order, keeps `spare_channels` free on every card. Returns the proposals and the data points that
/// found no channel, with the reason.
pub fn auto_assign(cat: &Catalog, proj: &PlcProject, station: u32, demands: &[Demand], opt: &AutoOptions) -> (Vec<Proposal>, Vec<(String, String)>) {
    let Some(st) = proj.station(station) else {
        return (Vec::new(), demands.iter().map(|d| (d.dp.clone(), "Station nicht gefunden".into())).collect());
    };
    let l = layout(cat, st);
    let placed: HashSet<&str> = proj.stations.iter().flat_map(|s| s.uses.iter().map(|u| u.dp.as_str())).collect();
    let mut taken: HashSet<(u16, String)> = st.uses.iter().map(|u| (u.slot, u.channel.to_ascii_uppercase())).collect();
    // all channels of the station in slot order
    let mut channels: Vec<(u16, &Channel)> = Vec::new();
    for s in &l.slots {
        if let Some(m) = module_type(cat, st, &l, s.slot) {
            for c in &m.channels {
                channels.push((s.slot, c));
            }
        }
    }
    // channels a card may still give: its channels less the spare ones, never below zero
    let spare = opt.spare_channels as usize;
    let room = |slot: u16, taken: &HashSet<(u16, String)>| {
        let cap = channels.iter().filter(|(s, _)| *s == slot).count();
        cap.saturating_sub(spare).saturating_sub(taken.iter().filter(|(s, _)| *s == slot).count())
    };
    let mut todo: Vec<&Demand> = demands.iter().filter(|d| !placed.contains(d.dp.as_str())).collect();
    todo.sort_by(|a, b| a.dp.cmp(&b.dp));
    let mut out = Vec::new();
    let mut missing = Vec::new();
    for d in todo {
        let need = normalise(Some(d.class), d.signal);
        let mut best: Option<(u8, u16, u16, &Channel, Option<String>)> = None;
        for (slot, ch) in &channels {
            if taken.contains(&(*slot, ch.name.to_ascii_uppercase())) || !ch.kind.serves(d.class) || room(*slot, &taken) == 0 {
                continue;
            }
            if address(&l, *slot, ch.index) == Some(WATCHDOG_ADDRESS) {
                continue;
            }
            let mut config = None;
            if let Some(s) = need {
                if !offers(ch, Some(d.class), s) {
                    continue;
                }
                if matches!(ch.config, ConfigKind::Jumper | ConfigKind::Dip) {
                    match st.config_of(*slot, &ch.name, l.rio) {
                        Some(k) => {
                            if !ch.option(k).is_some_and(|o| o.signals.iter().any(|x| x.covers(s))) {
                                continue;
                            }
                        }
                        None if opt.set_config => config = ch.options_for(s).first().map(|o| o.key.clone()),
                        None => continue,
                    }
                }
            }
            let key = (ch.kind.preference(d.class), *slot, ch.index);
            if best.as_ref().is_none_or(|b| (b.0, b.1, b.2) > key) {
                best = Some((key.0, key.1, key.2, ch, config));
            }
        }
        match best {
            Some((_, slot, _, ch, config)) => {
                taken.insert((slot, ch.name.to_ascii_uppercase()));
                out.push(Proposal { station, slot, channel: ch.name.clone(), dp: d.dp.clone(), config });
            }
            None => {
                let kept = if spare > 0 { format!(" ({spare} je Karte bleiben frei)") } else { String::new() };
                missing.push((
                    d.dp.clone(),
                    match need {
                        Some(s) => format!("kein freier {}-Kanal für {}{kept}", d.class.code(), s.label()),
                        None => format!("kein freier {}-Kanal{kept}", d.class.code()),
                    },
                ))
            }
        }
    }
    (out, missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChannelUse;

    #[test]
    fn takeover_reports_missing_modules_and_shared_channels_per_slot() {
        let usage = |slot, name: &str| ChannelUse { slot, channel: name.into(), ..Default::default() };
        let station = Station { uses: vec![usage(0, "E1"), usage(0, "e1"), usage(1, "E1")], ..Default::default() };
        let cat = Catalog::default();
        let checks = StationChecks::new(&cat, &station);
        let codes = |slot| checks.errors(slot, "E1", IoClass::Di, None).map(|f| f.code).collect::<Vec<_>>();
        assert_eq!(codes(0), ["PLC010", "PLC011"]);
        assert_eq!(codes(1), ["PLC010"]);
    }
}
