//! The PLC as the UI shows it: module catalog search, what the plant model needs, the overview of stations, cards and
//! channels with findings and where they are drawn, and the selected PLC symbol.

use super::drawn::{self, card_of, plain_tag, LooseBox};
use super::native::derive;
use kxewf::session::Session;
use kxmodel::{Field, PlacementId};
use kxplc::catalog::{family, Filter, FAMILIES};
use kxplc::check::{check, CheckContext, Finding, Severity};
use kxplc::layout::layout;
use kxplc::{Catalog, Demand, IoClass, ModuleKind, ModuleType, PlcProject, Signal};
use kxsdk::library::plc::{self as ps, PlcRole};
use kxsdk::plant::aggregates::PlantModel;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// Summary of a model for lists and search.
#[derive(Serialize, Clone, Debug)]
pub struct ModuleSummary {
    pub typ: String,
    pub title: String,
    pub family: String,
    pub kind: ModuleKind,
    /// `8 AI`, `4 DI + 10 REL`
    pub summary: String,
    /// `aktiv`, `auslaufend 2026-12-30`, `abgekündigt 2021-12-31`
    pub lifecycle: String,
    pub checked: bool,
    pub incomplete: String,
    pub source: String,
    pub url: String,
    pub slots: u16,
}

fn summary(m: &ModuleType) -> ModuleSummary {
    ModuleSummary {
        typ: m.typ.clone(),
        title: m.title.clone(),
        family: m.family.clone(),
        kind: m.kind,
        summary: m.summary(),
        lifecycle: lifecycle(m),
        checked: m.review.is_checked(),
        incomplete: m.incomplete.clone(),
        source: m.source.cite(),
        url: m.source.url.clone(),
        slots: m.slots,
    }
}

fn lifecycle(m: &ModuleType) -> String {
    match &m.lifecycle {
        kxplc::Lifecycle::Active => "aktiv".into(),
        kxplc::Lifecycle::PhaseOut { until } => format!("auslaufend {until}"),
        kxplc::Lifecycle::Discontinued { since } => format!("abgekündigt {since}"),
    }
}

/// Search in the module catalog. `family` limits to what fits into a station of that family.
pub fn search(cat: &Catalog, query: &str, family_id: Option<&str>, kind: Option<&str>, class: Option<&str>, signal: Option<&str>, with_old: bool) -> Vec<ModuleSummary> {
    let f = Filter {
        family: family_id.map(str::to_string).filter(|s| !s.is_empty()),
        kind: kind.and_then(|k| match k {
            "cpu" => Some(ModuleKind::Cpu),
            "traeger" => Some(ModuleKind::Holder),
            "ea" => Some(ModuleKind::Io),
            "rio" => Some(ModuleKind::Rio),
            "komm" => Some(ModuleKind::Comm),
            "speicher" => Some(ModuleKind::Memory),
            _ => None,
        }),
        class: class.and_then(IoClass::parse),
        signal: signal.and_then(|s| Signal::from_code(s).or_else(|| Signal::parse_loose(s))),
        with_old,
    };
    cat.search(query, &f).into_iter().map(summary).collect()
}

// ------------------------------------------------------------------ Demand from the plant model

/// Data points of the plant model that need a channel (DI/DO/AI/AO; not bus data points). The signal comes
/// from the product of the unit, but only for data points whose class it fits (a 0–10 V valve gives its
/// control command the signal, not the fault message).
pub fn demands(plant: &PlantModel, cat: &kxcatalog::Catalog) -> Vec<Demand> {
    let mut out = Vec::new();
    for a in &plant.aggregates {
        let product_signal = a.product_id.as_deref().and_then(|id| cat.product(id)).and_then(|p| p.connection.as_ref()).and_then(|c| Signal::parse_loose(&c.signal));
        for p in a.expected_points(cat) {
            let class = match p.template.channel {
                kxcatalog::Channel::Di => IoClass::Di,
                kxcatalog::Channel::Do => IoClass::Do,
                kxcatalog::Channel::Ai => IoClass::Ai,
                kxcatalog::Channel::Ao => IoClass::Ao,
                kxcatalog::Channel::Bus => continue,
            };
            let signal = product_signal.filter(|s| !s.is_binary() && s.classes().contains(&class));
            out.push(Demand { dp: format!("{}.{}.{}", a.anl, a.tag(), p.code), device: format!("{}.{}", a.anl, a.tag()), class, signal, text: p.template.text.clone() });
        }
    }
    out
}

// ------------------------------------------------------------------ Overview for the UI

#[derive(Serialize, Clone, Debug)]
pub struct TermView {
    pub id: String,
    pub label: String,
    pub role: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct UseView {
    pub dp: String,
    pub device: String,
    pub class: Option<IoClass>,
    pub signal: Option<String>,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct ChannelView {
    pub name: String,
    pub kind: String,
    pub address: Option<u32>,
    pub terminals: Vec<TermView>,
    pub reference: Vec<String>,
    /// Signal kinds as (code, text)
    pub signals: Vec<(String, String)>,
    /// `fest`, `bruecke`, `dip`, `software`
    pub config: String,
    pub options: Vec<OptionView>,
    pub setting: Option<String>,
    pub manual: bool,
    pub uses: Vec<UseView>,
    /// worst finding on the channel: `fehler`, `warnung`, `hinweis`
    pub state: Option<Severity>,
    /// where the channel box is drawn ("12.3"), empty: not drawn
    pub drawn: String,
}

/// A setting of a channel (jumper, DIP) with its signals and how it is made on the module.
#[derive(Serialize, Clone, Debug)]
pub struct OptionView {
    pub key: String,
    pub signals: Vec<String>,
    pub detail: String,
}

/// A setting of the whole module (termination, add-on module on port x.1, protocol …).
#[derive(Serialize, Clone, Debug)]
pub struct SettingView {
    pub key: String,
    pub label: String,
    /// `schalter`, `bruecke`, `dip`, `drehschalter`, `software`
    pub kind: String,
    pub values: Vec<String>,
    pub range: Option<(u32, u32)>,
    pub value: Option<String>,
    pub default: Option<String>,
    pub required: bool,
    pub note: String,
}

/// A communication port with its terminals, labelled after the settings.
#[derive(Serialize, Clone, Debug)]
pub struct PortView {
    pub name: String,
    pub protocol: String,
    /// logical port number of the CPU (Saia: slot n → 1n0 / 1n1)
    pub logical: Option<String>,
    pub terminals: Vec<TermView>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ModuleView {
    pub info: ModuleSummary,
    pub tag: String,
    pub channels: Vec<ChannelView>,
    pub bus_5v: Option<u32>,
    pub bus_vplus: Option<u32>,
    pub notes: Vec<String>,
    pub connector: String,
    pub settings: Vec<SettingView>,
    pub ports: Vec<PortView>,
    /// where the card overview is drawn, empty: not drawn
    pub drawn: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct SlotView {
    pub slot: u16,
    pub base: Option<u32>,
    pub unit: String,
    pub module: Option<ModuleView>,
    pub state: Option<Severity>,
}

#[derive(Serialize, Clone, Debug)]
pub struct StationView {
    pub id: u32,
    pub tag: String,
    pub name: String,
    pub family: String,
    pub family_name: String,
    pub head: ModuleSummary,
    pub holders: Vec<String>,
    pub bus_addr: Option<u16>,
    pub rio: bool,
    pub provisional: bool,
    pub slots: Vec<SlotView>,
    /// per class (DI, DO, AI, AO): used, available
    pub usage: Vec<(IoClass, usize, usize)>,
    pub state: Option<Severity>,
    /// where the station symbol is drawn, empty: not drawn
    pub drawn: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct DemandView {
    pub dp: String,
    pub device: String,
    pub class: IoClass,
    pub signal: Option<String>,
    pub text: String,
    /// where the data point is: module tag and channel
    pub placed: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct PlcOverview {
    pub stations: Vec<StationView>,
    pub findings: Vec<Finding>,
    pub demands: Vec<DemandView>,
    pub families: Vec<(String, String)>,
    pub errors: usize,
    pub warnings: usize,
    /// the selected PLC symbol on the page (linking)
    pub selected: Option<PlcSelection>,
    /// drawn stations and cards without PLC data (can be adopted)
    pub orphans: usize,
    /// principle pages with PLC symbols (there they are not devices)
    pub on_principle: Vec<i64>,
    /// channel boxes in the schematic without a channel
    pub loose: Vec<LooseBox>,
    /// PLC read from card pages in EWF representation: data point and function text are in the drawing,
    /// device, signal and jumper are not
    pub native: bool,
}

fn worst<'a>(fs: impl Iterator<Item = &'a Finding>) -> Option<Severity> {
    fs.map(|f| f.severity).min()
}

/// Everything for the "Steuerung" tab: stations with slots, modules and channels, findings, open data points. `plc` is
/// the PLC data of the sidecar, `dem` what the plant model needs, `types` the module type per symbol of the company
/// library, `selected` the selected PLC symbol.
pub fn overview(s: Option<&Session>, plc: &PlcProject, dem: &[Demand], cat: &Catalog, types: &HashMap<String, String>, selected: Option<PlcSelection>) -> PlcOverview {
    // schematic with cards in EWF's own representation: the PLC data comes from the drawing
    let native = s.and_then(|s| derive(s, cat));
    let proj = native.as_ref().map(|d| d.proj.clone()).unwrap_or_else(|| plc.clone());
    let mut findings = check(cat, &proj, &CheckContext { demands: dem, wired: &[], reserve_pct: None });
    if let Some(d) = &native {
        for m in &d.mismatches {
            // channel rows of a card are in the same column: there card and channel say more than the location
            let wo = if m.side == "Box" { format!("Box /{}", m.lage) } else { format!("Kanalzeile {} {}", proj.station(m.station).map(|s| s.module_tag(m.slot)).unwrap_or_default(), m.channel) };
            let mut f = Finding::new("PLC030", Severity::Warning, format!("{wo} zeigt einen alten Text: {}.", m.fields.join(", "))).at(m.station, Some(m.slot), Some(&m.channel));
            f.fix = Some(kxplc::check::Fix { label: "Nachführen".into(), command: "plc.refresh".into(), arg: String::new() });
            findings.push(f);
        }
    }
    let idx = s.map(|s| drawn::drawn_index(s, plc)).unwrap_or_default();
    let mut stations = Vec::new();
    for st in &proj.stations {
        let mut l = layout(cat, st);
        // from the drawing: cards whose slot the CPU and holders do not show (yet) are listed anyway
        if native.is_some() {
            for pm in &st.modules {
                if !l.slots.iter().any(|s| s.slot == pm.slot) {
                    l.slots.push(kxplc::layout::SlotInfo { slot: pm.slot, unit: usize::MAX, base: None });
                }
            }
            l.slots.sort_by_key(|s| s.slot);
        }
        let head = cat.get(&st.head).map(summary).unwrap_or_else(|| ModuleSummary {
            typ: st.head.clone(),
            title: "unbekannt".into(),
            family: st.family.clone(),
            kind: ModuleKind::Cpu,
            summary: String::new(),
            lifecycle: String::new(),
            checked: false,
            incomplete: String::new(),
            source: String::new(),
            url: String::new(),
            slots: 0,
        });
        let of_station = |f: &&Finding| f.station == Some(st.id);
        let mut slots = Vec::new();
        for s in &l.slots {
            let m = kxplc::assign::module_type(cat, st, &l, s.slot);
            let module = m.map(|m| {
                let channels = m
                    .channels
                    .iter()
                    .map(|c| {
                        let uses = st
                            .uses_of(s.slot, &c.name)
                            .into_iter()
                            .map(|u| UseView { dp: u.dp.clone(), device: u.device.clone(), class: u.class, signal: u.signal.map(|x| x.code().to_string()), text: u.text.clone() })
                            .collect();
                        ChannelView {
                            name: c.name.clone(),
                            kind: c.kind.code().into(),
                            address: kxplc::layout::address(&l, s.slot, c.index),
                            terminals: c
                                .terminals
                                .iter()
                                .map(|t| TermView { id: t.terminal.clone(), label: m.terminal(&t.terminal).map(|x| x.label.clone()).unwrap_or_default(), role: t.role.code().into() })
                                .collect(),
                            reference: c.reference.clone(),
                            signals: c.signals.iter().map(|x| (x.code().to_string(), x.label().to_string())).collect(),
                            config: serde_json::to_value(c.config).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
                            options: c.options.iter().map(|o| OptionView { key: o.key.clone(), signals: o.signals.iter().map(|x| x.code().to_string()).collect(), detail: o.detail.clone() }).collect(),
                            setting: st.config_of(s.slot, &c.name, l.rio).map(str::to_string),
                            manual: c.manual,
                            uses,
                            state: worst(findings.iter().filter(of_station).filter(|f| f.slot == Some(s.slot) && f.channel.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(&c.name)))),
                            drawn: match &native {
                                Some(d) => d.channel(st.id, s.slot, &c.name),
                                None => idx.channel(&st.module_tag(s.slot), &c.name),
                            },
                        }
                    })
                    .collect();
                let empty = BTreeMap::new();
                let values = st.settings_of(s.slot, l.rio).unwrap_or(&empty);
                let settings = m
                    .settings
                    .iter()
                    .map(|x| SettingView {
                        key: x.key.clone(),
                        label: x.label.clone(),
                        kind: serde_json::to_value(x.kind).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
                        values: x.values.clone(),
                        range: x.range,
                        value: values.get(&x.key).cloned(),
                        default: x.default.clone(),
                        required: x.required,
                        note: x.note.clone(),
                    })
                    .collect();
                let ports = m
                    .ports
                    .iter()
                    .enumerate()
                    .map(|(i, port)| {
                        let protocol = port.variants.iter().find(|v| values.get(&port.select) == Some(&v.value)).map(|v| v.protocol.clone()).unwrap_or_else(|| port.protocol.clone());
                        // Saia PCD3.F2xx: slot n has the logical ports 1n0 (x.0) and 1n1 (x.1)
                        let logical = (m.kind == ModuleKind::Comm && st.family == "saia.pcd3" && port.name.starts_with("x.")).then(|| format!("Port 1{}{}", s.slot, i));
                        let terminals = port.terminals.iter().map(|t| TermView { id: t.clone(), label: m.terminal_label(t, values).unwrap_or_default(), role: String::new() }).collect();
                        PortView { name: port.name.clone(), protocol, logical, terminals }
                    })
                    .collect();
                ModuleView {
                    info: summary(m),
                    tag: st.module_tag(s.slot),
                    channels,
                    bus_5v: m.bus_5v,
                    bus_vplus: m.bus_vplus,
                    notes: m.notes.clone(),
                    connector: m.connector.clone(),
                    settings,
                    ports,
                    drawn: match &native {
                        Some(d) => d.cards.get(&(st.id, s.slot)).cloned().unwrap_or_default(),
                        None => idx.bound(if l.rio { st.sym } else { st.module_at(s.slot).and_then(|p| p.sym) }, &st.module_tag(s.slot), true),
                    },
                }
            });
            let unit = l.units.get(s.unit).map(|u| u.typ.clone()).unwrap_or_default();
            slots.push(SlotView { slot: s.slot, base: s.base, unit, module, state: worst(findings.iter().filter(of_station).filter(|f| f.slot == Some(s.slot))) });
        }
        let usage = IoClass::ALL
            .iter()
            .map(|c| {
                let cap: usize = l.slots.iter().filter_map(|s| kxplc::assign::module_type(cat, st, &l, s.slot)).map(|m| m.capacity(*c)).sum();
                (*c, st.uses.iter().filter(|u| u.class == Some(*c)).count(), cap)
            })
            .collect();
        stations.push(StationView {
            id: st.id,
            tag: st.tag.clone(),
            name: st.name.clone(),
            family: st.family.clone(),
            family_name: family(&st.family).map(|f| f.name.to_string()).unwrap_or_else(|| st.family.clone()),
            head,
            holders: st.holders.clone(),
            bus_addr: st.bus_addr,
            rio: l.rio,
            provisional: l.provisional,
            slots,
            usage,
            state: worst(findings.iter().filter(of_station)),
            drawn: match &native {
                Some(d) => d.cpus.get(&st.id).cloned().unwrap_or_default(),
                None if l.rio => String::new(),
                None => idx.bound(st.sym, &st.tag, false),
            },
        });
    }
    let demands = dem
        .iter()
        .map(|d| {
            let placed = proj.find_dp(&d.dp).first().and_then(|(sid, slot, ch)| proj.station(*sid).map(|st| format!("{} {ch}", st.module_tag(*slot))));
            DemandView { dp: d.dp.clone(), device: d.device.clone(), class: d.class, signal: d.signal.map(|s| s.code().to_string()), text: d.text.clone(), placed }
        })
        .collect();
    let errors = findings.iter().filter(|f| f.severity == Severity::Error).count();
    let warnings = findings.iter().filter(|f| f.severity == Severity::Warning).count();
    PlcOverview {
        stations,
        findings,
        demands,
        families: FAMILIES.iter().map(|f| (f.id.to_string(), f.name.to_string())).collect(),
        errors,
        warnings,
        selected,
        orphans: s.map(|s| drawn::orphans(s, cat, plc, types)).unwrap_or(0),
        on_principle: s.map(drawn::on_principle).unwrap_or_default(),
        loose: s.map(|s| drawn::loose(s, cat, plc, types)).unwrap_or_default(),
        native: native.is_some(),
    }
}

// ------------------------------------------------------------------ Selection

/// The selected PLC symbol (for the link row in the "Steuerung" tab).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PlcSelection {
    /// "station", "karte", "kanal"
    pub role: String,
    pub page: i64,
    pub tag: String,
    pub channel: String,
    /// station and slot if the tag matches a card (or station) of the data
    pub station: Option<u32>,
    pub slot: Option<u16>,
    /// channel box: lies in the slot of its channel on the card overview
    pub linked: bool,
    /// pin count of the box (1, 2 or relay)
    pub shape: String,
    /// channel box: all channels of all cards to choose from (double click on the box)
    pub choices: Vec<ChannelChoice>,
}

/// A channel to choose for a channel box.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ChannelChoice {
    pub station: u32,
    pub slot: u16,
    /// tag of the card ("-A1.2") and type
    pub card: String,
    pub typ: String,
    pub channel: String,
    /// DI, DO, AI, AO, UI …
    pub kind: String,
    pub terminals: String,
    pub address: Option<u32>,
    pub dp: String,
    /// where the channel is already drawn ("12.3"), empty: free
    pub drawn: String,
    /// the box has the fitting shape (else it is swapped on linking)
    pub fits: bool,
    /// linked with this box
    pub current: bool,
}

/// All channels of all cards for the selected box: shape, assignment, where drawn.
fn choices(s: &Session, cat: &Catalog, proj: &PlcProject, sign: &str, sym: kxmodel::PlacementId, tag: &str, channel: &str) -> Vec<ChannelChoice> {
    let idx = drawn::drawn_index(s, proj);
    let here = s.devices().placement(sym).map(|p| p.location.clone()).unwrap_or_default();
    let mut v = Vec::new();
    for st in &proj.stations {
        let l = layout(cat, st);
        let slots: Vec<u16> = if l.rio { vec![0] } else { l.slots.iter().map(|s| s.slot).collect() };
        for slot in slots {
            let Some(m) = kxplc::assign::module_type(cat, st, &l, slot) else { continue };
            let card = st.module_tag(slot);
            for ch in &m.channels {
                let (_, terms) = ps::tile_for(m, ch);
                let current = plain_tag(&card) == plain_tag(tag) && !tag.is_empty() && ch.name.eq_ignore_ascii_case(channel);
                let drawn = idx.channel(&card, &ch.name);
                v.push(ChannelChoice {
                    station: st.id,
                    slot,
                    card: card.clone(),
                    typ: m.typ.clone(),
                    channel: ch.name.clone(),
                    kind: ch.kind.code().into(),
                    terminals: terms.join(", "),
                    address: kxplc::layout::address(&l, slot, ch.index),
                    dp: st.uses_of(slot, &ch.name).first().map(|u| u.dp.clone()).unwrap_or_default(),
                    drawn: if current && drawn == here { String::new() } else { drawn },
                    fits: ps::box_fits(sign, ch.kind),
                    current,
                });
            }
        }
    }
    v
}

/// The drawn PLC symbol `sym` on page `page` as selection: role, tag, channel, where it belongs in the data and, for a
/// channel box, the channels to choose from.
pub fn symbol_selection(s: &Session, cat: &Catalog, proj: &PlcProject, page: i64, sym: PlacementId) -> Option<PlcSelection> {
    let d = drawn::drawn(s).into_iter().find(|d| d.sym == sym)?;
    let (f, _) = drawn::parts(s, page, sym);
    let channel = f.get(&Field::Desc).map(|i| drawn::text_of(s, page, *i)).unwrap_or_default().trim().to_string();
    let sign = s.devices().placement(sym)?.symbol.clone();
    let (station, slot) = match d.role {
        PlcRole::Station => (proj.stations.iter().find(|s| plain_tag(&s.tag) == d.txt).map(|s| s.id), None),
        // a card through its binding to the symbol, else (and boxes) through the tag
        _ => proj
            .stations
            .iter()
            .find_map(|st| {
                st.modules.iter().find(|p| p.sym == Some(sym)).map(|p| (Some(st.id), Some(p.slot))).or_else(|| (st.sym == Some(sym) && d.role == PlcRole::Card).then_some((Some(st.id), Some(0))))
            })
            .or_else(|| card_of(cat, proj, &d.txt).map(|(a, b)| (Some(a), Some(b))))
            .unwrap_or((None, None)),
    };
    let linked = d.role == PlcRole::Channel && s.devices().placement(sym).and_then(|p| p.master).is_some();
    let role = match d.role {
        PlcRole::Station => "station",
        PlcRole::Card => "karte",
        PlcRole::Channel => "kanal",
    };
    let shape = match sign.as_str() {
        ps::TILE_TWO => "2",
        ps::TILE_RELAY | ps::TILE_CHANGEOVER => "relais",
        ps::TILE_ONE => "1",
        _ => "",
    };
    let tag = if d.txt.is_empty() { String::new() } else { format!("-{}", d.txt) };
    let choices = if d.role == PlcRole::Channel { choices(s, cat, proj, sign.as_str(), sym, &tag, &channel) } else { vec![] };
    Some(PlcSelection { role: role.into(), page, tag, channel, station, slot, linked, shape: shape.into(), choices })
}

/// Grey hints in empty fields of the PLC symbols of a page (screen only).
pub fn hints(s: &Session, page: i64) -> Vec<kxewf::draw::Item> {
    let (Some(d), Some(m)) = (s.doc(page), s.model(page)) else { return vec![] };
    let roles: HashMap<PlacementId, PlcRole> = s.devices().on_page(page).filter_map(|p| Some((p.id, ps::role_of(&p.symbol)?))).collect();
    if roles.is_empty() {
        return vec![];
    }
    let mut out = Vec::new();
    for t in m.dev_texts().filter(|t| t.text.trim().is_empty()) {
        let Some(role) = t.placement.and_then(|x| roles.get(&x)) else { continue };
        let Some(label) = ps::hint(*role, &t.field) else { continue };
        if let Some(prim) = d.obj(t.id).and_then(|o| kxewf::draw::hint_prim(o, label)) {
            out.push(kxewf::draw::Item { prim, obj: Some(t.id) });
        }
    }
    out.sort_by_key(|it| it.obj);
    out
}
