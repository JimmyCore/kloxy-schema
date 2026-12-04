//! File format of the module records and its expansion into [`crate::model`].
//!
//! The format is written by hand from the manufacturer documents, so it stays close to the paper:
//!
//! ```json
//! { "typ": "PCD3.W340", "familie": "saia.pcd3", "art": "ea", "titel": "8 AI …", "quelle": "27-600", "seite": "6-66",
//!   "stecker": "10-polig Typ A", "klemmen": "0:E0 1:E1 … 7:E7 8:COM 9:-",
//!   "kanaele": [ { "art": "AI", "namen": "E0-E7", "bezug": "COM", "konfig": "bruecke",
//!                  "optionen": { "T": ["Pt1000","Ni1000"], "V": ["0-10V"], "C": ["0-20mA","4-20mA"] } } ] }
//! ```
//!
//! - `klemmen`: terminal id and label exactly as printed; a label `A0.co` gives terminal role `co` of channel `A0`.
//! - `namen`: `E0-E7`, `DI0-DI11`, `A0,A1` — the channels; their terminals are the ones labelled with the name.
//! - `bezug`: label of the shared reference terminals (`COM`, `L`, `-`, `GND`).
//! - `signale` may be left out when `optionen` lists them or for plain digital channels (24 VDC).

use crate::model::{Channel, ChannelTerm, ConfigKind, ConfigOption, Kind, Lifecycle, ModuleKind, ModuleType, Port, PortVariant, Review, Role, Rule, Setting, Source, Terminal, Watchdog};
use crate::signal::Signal;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Deserialize)]
pub struct RawFile {
    pub hersteller: String,
    /// sources by key (`27-600` → document)
    #[serde(default)]
    pub quellen: BTreeMap<String, RawSource>,
    pub module: Vec<RawModule>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawSource {
    pub doc: String,
    #[serde(default)]
    pub rev: String,
    #[serde(default)]
    pub datum: String,
    #[serde(default)]
    pub titel: String,
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Deserialize)]
pub struct RawModule {
    pub typ: String,
    pub familie: String,
    pub art: ModuleKind,
    pub titel: String,
    pub quelle: String,
    #[serde(default)]
    pub seite: String,
    /// `aktiv`, `auslaufend 2026-12-30`, `abgekuendigt 2021-12-31`
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub nachfolger: String,
    #[serde(default)]
    pub pruefung: Option<Review>,
    #[serde(default)]
    pub stecker: String,
    #[serde(default)]
    pub klemmen: String,
    #[serde(default)]
    pub kanaele: Vec<RawChannels>,
    #[serde(default)]
    pub bus5: Option<u32>,
    #[serde(default)]
    pub busv: Option<u32>,
    #[serde(default)]
    pub watchdog: Watchdog,
    #[serde(default)]
    pub steckplaetze: u16,
    #[serde(default)]
    pub budget5: Option<u32>,
    #[serde(default)]
    pub budgetv: Option<u32>,
    #[serde(default)]
    pub verstaerker: bool,
    #[serde(default)]
    pub regeln: Vec<Rule>,
    #[serde(default)]
    pub unvollstaendig: String,
    #[serde(default)]
    pub hinweise: Vec<String>,
    /// allowed slots: `0` or `0-3`
    #[serde(default)]
    pub steckplatz: String,
    /// at most one per station
    #[serde(default)]
    pub einmal: bool,
    #[serde(default)]
    pub einstellungen: Vec<RawSetting>,
    #[serde(default)]
    pub ports: Vec<RawPort>,
}

#[derive(Debug, Deserialize)]
pub struct RawSetting {
    pub name: String,
    #[serde(default)]
    pub text: String,
    pub art: ConfigKind,
    #[serde(default)]
    pub werte: Vec<String>,
    /// rotary switch range `0-99`
    #[serde(default)]
    pub bereich: String,
    #[serde(default)]
    pub vorgabe: Option<String>,
    #[serde(default)]
    pub pflicht: bool,
    #[serde(default)]
    pub hinweis: String,
}

#[derive(Debug, Deserialize)]
pub struct RawPort {
    pub name: String,
    #[serde(default)]
    pub protokoll: String,
    /// terminal ids, space separated
    #[serde(default)]
    pub klemmen: String,
    /// setting that selects the variant
    #[serde(default)]
    pub wahl: String,
    /// variant value → `{ "protokoll": …, "klemmen": "X1.4:PGND X1.5:Rx-Tx" }`
    #[serde(default)]
    pub varianten: Vec<RawVariant>,
}

#[derive(Debug, Deserialize)]
pub struct RawVariant {
    pub wert: String,
    #[serde(default)]
    pub protokoll: String,
    pub klemmen: String,
}

#[derive(Debug, Deserialize)]
pub struct RawChannels {
    pub art: Kind,
    pub namen: String,
    #[serde(default)]
    pub signale: Vec<Signal>,
    #[serde(default)]
    pub bezug: String,
    #[serde(default)]
    pub konfig: ConfigKind,
    #[serde(default)]
    pub optionen: BTreeMap<String, Vec<Signal>>,
    #[serde(default)]
    pub hand: bool,
    /// how each setting is made on the module: key → `DIP 1 aus, 2 aus, 3 aus, 4 ein`
    #[serde(default)]
    pub stellungen: BTreeMap<String, String>,
}

/// Default reviewer text of records read from a document by software.
pub const READ_BY_PROGRAM: &str = "aus dem Herstellerdokument gelesen, nicht von Hand geprüft";

/// Expands a whole file. Errors name the module and what is wrong.
pub fn expand_file(raw: RawFile) -> Result<Vec<ModuleType>, String> {
    let mut out = Vec::with_capacity(raw.module.len());
    for m in raw.module {
        let src = raw.quellen.get(&m.quelle).cloned().ok_or_else(|| format!("{}: Quelle „{}“ fehlt in „quellen“", m.typ, m.quelle))?;
        out.push(expand_module(&raw.hersteller, src, m)?);
    }
    Ok(out)
}

pub fn expand_module(maker: &str, src: RawSource, m: RawModule) -> Result<ModuleType, String> {
    let typ = m.typ.trim().to_string();
    let terminals = parse_terminals(&m.klemmen).map_err(|e| format!("{typ}: {e}"))?;
    let mut channels = Vec::new();
    for group in &m.kanaele {
        for name in expand_names(&group.namen).map_err(|e| format!("{typ}: {e}"))? {
            channels.push(build_channel(&typ, &name, group, &terminals)?);
        }
    }
    Ok(ModuleType {
        typ: typ.clone(),
        maker: maker.to_string(),
        family: m.familie,
        kind: m.art,
        title: m.titel,
        lifecycle: parse_lifecycle(&m.status)?,
        successor: m.nachfolger,
        source: Source { doc: src.doc, rev: src.rev, date: src.datum, title: src.titel, url: src.url, page: m.seite },
        review: m.pruefung.unwrap_or(Review::Draft { by: READ_BY_PROGRAM.into() }),
        connector: m.stecker,
        terminals,
        channels,
        bus_5v: m.bus5,
        bus_vplus: m.busv,
        watchdog: m.watchdog,
        slots: m.steckplaetze,
        budget_5v: m.budget5,
        budget_vplus: m.budgetv,
        amplifier: m.verstaerker,
        rules: m.regeln,
        incomplete: m.unvollstaendig,
        notes: m.hinweise,
        allowed_slots: parse_range(&m.steckplatz).map_err(|e| format!("{typ}: Steckplatz {e}"))?.map(|(a, b)| (a as u16, b as u16)),
        one_per_station: m.einmal,
        settings: m
            .einstellungen
            .into_iter()
            .map(|r| {
                let range = parse_range(&r.bereich).map_err(|e| format!("{typ} {}: Bereich {e}", r.name))?;
                Ok(Setting { label: if r.text.is_empty() { r.name.clone() } else { r.text }, key: r.name, kind: r.art, values: r.werte, range, default: r.vorgabe, required: r.pflicht, note: r.hinweis })
            })
            .collect::<Result<Vec<_>, String>>()?,
        ports: m
            .ports
            .into_iter()
            .map(|r| {
                let variants = r
                    .varianten
                    .into_iter()
                    .map(|v| Ok(PortVariant { value: v.wert, protocol: v.protokoll, labels: parse_terminals(&v.klemmen)?.into_iter().map(|t| (t.id, t.label)).collect() }))
                    .collect::<Result<Vec<_>, String>>()
                    .map_err(|e| format!("{typ} Port {}: {e}", r.name))?;
                Ok(Port { name: r.name, protocol: r.protokoll, terminals: r.klemmen.split_whitespace().map(str::to_string).collect(), select: r.wahl, variants })
            })
            .collect::<Result<Vec<_>, String>>()?,
    })
}

/// `0-3` → (0, 3), `5` → (5, 5), empty → none.
fn parse_range(s: &str) -> Result<Option<(u32, u32)>, String> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let (a, b) = s.split_once('-').unwrap_or((s, s));
    let a: u32 = a.trim().parse().map_err(|_| format!("„{s}“ ungültig"))?;
    let b: u32 = b.trim().parse().map_err(|_| format!("„{s}“ ungültig"))?;
    if b < a {
        return Err(format!("„{s}“ ungültig"));
    }
    Ok(Some((a, b)))
}

fn build_channel(typ: &str, name: &str, g: &RawChannels, terminals: &[Terminal]) -> Result<Channel, String> {
    let mut own = Vec::new();
    for t in terminals {
        let (base, role) = split_label(&t.label);
        if base.eq_ignore_ascii_case(name) {
            own.push(ChannelTerm { terminal: t.id.clone(), role });
        }
    }
    let reference: Vec<String> = if g.bezug.is_empty() { Vec::new() } else { terminals.iter().filter(|t| t.label == g.bezug).map(|t| t.id.clone()).collect() };
    if !g.bezug.is_empty() && reference.is_empty() {
        return Err(format!("{typ} {name}: Bezugsklemme „{}“ steht nicht in den Klemmen", g.bezug));
    }
    let options: Vec<ConfigOption> = g.optionen.iter().map(|(k, s)| ConfigOption { key: k.clone(), signals: s.clone(), detail: g.stellungen.get(k).cloned().unwrap_or_default() }).collect();
    let mut signals = g.signale.clone();
    for o in &options {
        for s in &o.signals {
            if !signals.contains(s) {
                signals.push(*s);
            }
        }
    }
    if signals.is_empty() {
        signals = match g.art {
            Kind::Di => vec![Signal::Di24],
            Kind::Do => vec![Signal::Do24],
            Kind::Relay => vec![Signal::Relay],
            Kind::Triac => vec![Signal::Triac],
            Kind::Uio => vec![Signal::Di24, Signal::Do24],
            other => return Err(format!("{typ} {name}: Kanal {} ohne Signalarten", other.code())),
        };
    }
    Ok(Channel {
        name: name.to_string(),
        kind: g.art,
        index: trailing_number(name).unwrap_or(0),
        terminals: own,
        reference,
        signals,
        config: g.konfig,
        options,
        manual: g.hand,
    })
}

/// `A0.co` → (`A0`, co); `E3` → (`E3`, signal); `E0.+` → (`E0`, plus).
pub fn split_label(label: &str) -> (&str, Role) {
    if let Some((base, role)) = label.rsplit_once('.') {
        let r = match role {
            "co" => Some(Role::Common),
            "no" => Some(Role::Make),
            "nc" => Some(Role::Break),
            "+" => Some(Role::Plus),
            "-" => Some(Role::Minus),
            _ => None,
        };
        if let Some(r) = r {
            return (base, r);
        }
    }
    (label, Role::Signal)
}

/// `0:E0 1:E1 8:L 9:-` → terminals in that order. Ids must be unique.
pub fn parse_terminals(s: &str) -> Result<Vec<Terminal>, String> {
    let mut out: Vec<Terminal> = Vec::new();
    for tok in s.split_whitespace() {
        let (id, label) = tok.split_once(':').ok_or_else(|| format!("Klemme „{tok}“ ohne „:“"))?;
        if id.is_empty() || label.is_empty() {
            return Err(format!("Klemme „{tok}“ unvollständig"));
        }
        if out.iter().any(|t| t.id == id) {
            return Err(format!("Klemme {id} doppelt"));
        }
        out.push(Terminal { id: id.to_string(), label: label.to_string() });
    }
    Ok(out)
}

/// `E0-E7` → E0..E7, `DI0-DI11`, `I/O_0-I/O_15`, `A0,A1,A3`.
pub fn expand_names(s: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for part in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match part.split_once('-') {
            Some((a, b)) if trailing_number(a).is_some() => {
                let (pa, na) = split_number(a);
                let b = b.trim();
                let (pb, nb) = if b.chars().all(|c| c.is_ascii_digit()) { (pa, b.parse::<u16>().map_err(|e| e.to_string())?) } else { split_number(b) };
                if pa != pb || nb < na {
                    return Err(format!("Kanalbereich „{part}“ ungültig"));
                }
                for n in na..=nb {
                    out.push(format!("{pa}{n}"));
                }
            }
            _ => out.push(part.to_string()),
        }
    }
    if out.is_empty() {
        return Err(format!("keine Kanäle in „{s}“"));
    }
    Ok(out)
}

fn split_number(s: &str) -> (&str, u16) {
    let digits = s.len() - s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (p, n) = s.split_at(s.len() - digits);
    (p, n.parse().unwrap_or(0))
}

/// Number at the end of a channel name: `E3` → 3, `DI11` → 11, `I/O_7` → 7.
pub fn trailing_number(s: &str) -> Option<u16> {
    let digits = s.len() - s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 {
        return None;
    }
    s[s.len() - digits..].parse().ok()
}

fn parse_lifecycle(s: &str) -> Result<Lifecycle, String> {
    let s = s.trim();
    if s.is_empty() || s == "aktiv" {
        return Ok(Lifecycle::Active);
    }
    if let Some(d) = s.strip_prefix("auslaufend") {
        return Ok(Lifecycle::PhaseOut { until: d.trim().to_string() });
    }
    if let Some(d) = s.strip_prefix("abgekuendigt") {
        return Ok(Lifecycle::Discontinued { since: d.trim().to_string() });
    }
    Err(format!("Status „{s}“ unbekannt (aktiv, auslaufend <Datum>, abgekuendigt <Datum>)"))
}
