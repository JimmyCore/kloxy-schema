//! Findings over all stations of a project. Pure function of catalog, project and context, so it can
//! run after every change and in tests.
//!
//! Codes (stable, for filters and tests):
//! PLC001 unknown type, PLC002 slot does not exist, PLC003 slot used twice, PLC004 module does not fit the
//! family, PLC005 bus amplifier missing / too many holders, PLC006 analogue module on base address 240,
//! PLC007 watchdog address 255, PLC008 bus current exceeded, PLC009 bus current not checkable,
//! PLC010 channel unknown, PLC011 channel used twice, PLC012 data point on two channels, PLC013 class does
//! not fit, PLC014 signal does not fit, PLC015 jumper/DIP setting, PLC016 manufacturer rule,
//! PLC017 discontinued, PLC018 data not checked, PLC019 terminal data incomplete, PLC020 too few free channels on a card,
//! PLC021 data point without channel, PLC022 bus address twice, PLC023 designation twice,
//! PLC024 wiring differs from the assignment, PLC025 slot rule of communication/memory modules,
//! PLC026 module setting missing or invalid.

use crate::assign::{check_use_in, module_type, Demand};
use crate::catalog::{family, Catalog};
use crate::device_type::{from_module, BUS_5V, BUS_VPLUS};
use crate::layout::{layout, Layout, WATCHDOG_BASE};
use crate::model::{Lifecycle, ModuleType, Rule, Watchdog};
use crate::project::{PlcProject, Station};
use kxcatalog::{check_seats, BusUse, DeviceType, SeatProblem, Seating};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum Severity {
    #[serde(rename = "fehler")]
    Error,
    #[serde(rename = "warnung")]
    Warning,
    #[serde(rename = "hinweis")]
    Info,
}

/// One-click correction offered with a finding.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fix {
    pub label: String,
    pub command: String,
    pub arg: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Finding {
    pub code: &'static str,
    pub severity: Severity,
    pub message: String,
    pub station: Option<u32>,
    pub slot: Option<u16>,
    pub channel: Option<String>,
    pub dp: Option<String>,
    /// manufacturer document the rule comes from
    pub source: String,
    pub fix: Option<Fix>,
}

impl Finding {
    pub fn new(code: &'static str, severity: Severity, message: String) -> Finding {
        Finding { code, severity, message, station: None, slot: None, channel: None, dp: None, source: String::new(), fix: None }
    }

    pub fn at(mut self, station: u32, slot: Option<u16>, channel: Option<&str>) -> Finding {
        self.station = Some(station);
        self.slot = slot;
        self.channel = channel.map(str::to_string);
        self
    }

    pub fn dp(mut self, dp: &str) -> Finding {
        self.dp = Some(dp.to_string());
        self
    }

    pub fn src(mut self, m: &ModuleType) -> Finding {
        self.source = m.source.cite();
        self
    }

    pub fn cite(mut self, s: &str) -> Finding {
        self.source = s.to_string();
        self
    }
}

/// What the check knows besides the stations.
#[derive(Clone, Debug, Default)]
pub struct CheckContext<'a> {
    /// data points of the plant model that need a channel
    pub demands: &'a [Demand],
    /// `demands` are all the data points there are: a channel bound to another one is flagged
    pub points_known: bool,
    /// what the wiring of the schema shows
    pub wired: &'a [Wired],
    /// channels that should stay free on every card
    pub spare_channels: Option<u8>,
}

/// A device found wired to a channel in the schema.
#[derive(Clone, Debug, PartialEq)]
pub struct Wired {
    pub station: u32,
    pub slot: u16,
    pub channel: String,
    pub device: String,
}

/// All findings, errors first.
pub fn check(cat: &Catalog, proj: &PlcProject, ctx: &CheckContext) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut draft_types: BTreeSet<String> = BTreeSet::new();

    // designations and bus addresses must be unique
    // one finding per station involved, so each station shows it
    let mut tags: HashMap<String, Vec<(u32, &str)>> = HashMap::new();
    let mut buses: HashMap<u16, Vec<(u32, &str)>> = HashMap::new();
    for st in &proj.stations {
        tags.entry(st.tag.trim().to_ascii_uppercase()).or_default().push((st.id, &st.tag));
        if let Some(a) = st.bus_addr {
            buses.entry(a).or_default().push((st.id, &st.tag));
        }
    }
    for (t, v) in &tags {
        if v.len() > 1 {
            for (id, _) in v {
                out.push(Finding::new("PLC023", Severity::Error, format!("Kennzeichen {t} ist {} Stationen gegeben.", v.len())).at(*id, None, None));
            }
        }
    }
    for (a, v) in &buses {
        if v.len() > 1 {
            let names: Vec<&str> = v.iter().map(|(_, t)| *t).collect();
            for (id, _) in v {
                out.push(Finding::new("PLC022", Severity::Error, format!("Busadresse {a} doppelt: {}.", names.join(", "))).at(*id, None, None));
            }
        }
    }

    for st in &proj.stations {
        let l = layout(cat, st);
        for p in &l.problems {
            out.push(Finding::new("PLC001", Severity::Error, format!("{}: {p}", st.tag)).at(st.id, None, None));
        }
        let Some(head) = cat.get(&st.head) else { continue };
        note_type(head, st.id, None, &mut out, &mut draft_types);
        if head.family != st.family {
            out.push(Finding::new("PLC004", Severity::Error, format!("{}: {} gehört nicht zur Familie {}.", st.tag, head.typ, st.family)).at(st.id, None, None));
        }
        let Some(fam) = family(&st.family) else {
            out.push(Finding::new("PLC004", Severity::Error, format!("{}: Familie {} unbekannt.", st.tag, st.family)).at(st.id, None, None));
            continue;
        };

        // module holders: bus amplifier after five PCD3.C100, at most 15 holders
        if st.family == "saia.pcd3" {
            if st.holders.len() > 15 {
                out.push(Finding::new("PLC005", Severity::Error, format!("{}: {} Modulträger, erlaubt sind 15.", st.tag, st.holders.len())).at(st.id, None, None).cite("Produktseite PCD3.Cxxx"));
            }
            let mut plain = 0;
            for (i, h) in st.holders.iter().enumerate() {
                let amp = cat.get(h).is_some_and(|m| m.amplifier);
                if amp {
                    plain = 0;
                    continue;
                }
                if plain >= 5 {
                    out.push(
                        Finding::new("PLC005", Severity::Error, format!("{}: Modulträger {} ({h}) folgt auf 5 × PCD3.C100 ohne Busverstärker PCD3.C200.", st.tag, i + 1))
                            .at(st.id, None, None)
                            .cite("Produktseite PCD3.Cxxx"),
                    );
                }
                if h.eq_ignore_ascii_case("PCD3.C100") {
                    plain += 1;
                }
            }
        }

        if l.rio && !st.modules.is_empty() {
            out.push(Finding::new("PLC002", Severity::Error, format!("{}: E-Line-Module haben keine Steckplätze.", st.tag)).at(st.id, None, None));
        }

        // modules in slots: slot fit and bus sums come from the one check of the general slot model
        let seats = seating(cat, st, &l);
        for p in &st.modules {
            let Some(m) = cat.get(&p.typ) else {
                out.push(Finding::new("PLC001", Severity::Error, format!("{} Steckplatz {}: {} ist im Katalog nicht bekannt.", st.tag, p.slot, p.typ)).at(st.id, Some(p.slot), None));
                continue;
            };
            note_type(m, st.id, Some(p.slot), &mut out, &mut draft_types);
            if seats.not_a_card.contains(&p.slot) {
                out.push(Finding::new("PLC004", Severity::Error, format!("{} Steckplatz {}: {} gehört in keinen Steckplatz.", st.tag, p.slot, m.typ)).at(st.id, Some(p.slot), None));
            } else if !fam.io_from.contains(&m.family.as_str()) {
                out.push(Finding::new("PLC004", Severity::Error, format!("{} Steckplatz {}: {} passt nicht in eine {} ({}).", st.tag, p.slot, m.typ, fam.name, fam.io_from.join(", "))).at(
                    st.id,
                    Some(p.slot),
                    None,
                ));
            }
            if seats.wrong_kind.contains(&p.slot) {
                out.push(Finding::new("PLC004", Severity::Error, format!("{} Steckplatz {}: {} passt nicht in diesen Steckplatz.", st.tag, p.slot, m.typ)).at(st.id, Some(p.slot), None));
            }
            match l.slot(p.slot) {
                None => out.push(Finding::new("PLC002", Severity::Error, format!("{}: Steckplatz {} gibt es nicht ({} Steckplätze).", st.tag, p.slot, l.slot_count())).at(st.id, Some(p.slot), None)),
                Some(s) => {
                    if s.base == Some(WATCHDOG_BASE) && (m.watchdog == Watchdog::Not240 || m.is_analogue()) {
                        out.push(
                            Finding::new(
                                "PLC006",
                                Severity::Error,
                                format!("{} Steckplatz {} (Basisadresse 240): {} stört dort den Hardware-Watchdog. Anderen Steckplatz wählen.", st.tag, p.slot, m.typ),
                            )
                            .at(st.id, Some(p.slot), None)
                            .cite("27-600 ENG10, A.4"),
                        );
                    }
                }
            }
        }
        // slot rules of communication and memory modules, settings
        let mut once: HashMap<&str, Vec<u16>> = HashMap::new();
        for p in &st.modules {
            let Some(m) = cat.get(&p.typ) else { continue };
            if let Some((a, b)) = m.allowed_slots {
                if p.slot < a || p.slot > b {
                    out.push(
                        Finding::new(
                            "PLC025",
                            Severity::Error,
                            format!("{} Steckplatz {}: {} gehört auf Steckplatz {}.", st.tag, p.slot, m.typ, if a == b { a.to_string() } else { format!("{a} bis {b}") }),
                        )
                        .at(st.id, Some(p.slot), None)
                        .src(m),
                    );
                }
            }
            if m.one_per_station {
                once.entry(m.typ.as_str()).or_default().push(p.slot);
            }
            check_settings(m, &p.settings, st.id, Some(p.slot), &st.module_tag(p.slot), &mut out);
        }
        for (typ, slots) in once {
            if slots.len() > 1 {
                out.push(Finding::new("PLC025", Severity::Error, format!("{}: {typ} ist nur einmal pro Steuerung erlaubt.", st.tag)).at(st.id, None, None));
            }
        }
        if l.rio {
            check_settings(head, &st.head_settings, st.id, Some(0), &st.tag, &mut out);
        }
        for (slot, n) in &seats.doubled {
            out.push(Finding::new("PLC003", Severity::Error, format!("{}: Steckplatz {slot} ist {n}-mal belegt.", st.tag)).at(st.id, Some(*slot), None));
        }

        // bus current per unit (CPU or holder)
        if !l.rio {
            let mut unknown_budget = false;
            for b in &seats.buses {
                let u = &l.units[b.carrier.1];
                let name = if b.bus == BUS_5V { "+5 V" } else { "V+" };
                match b.budget {
                    Some(max) if b.exceeded() => out.push(
                        Finding::new("PLC008", Severity::Error, format!("{} {}: Busstrom {name} {} mA, verfügbar {max} mA.", st.tag, u.typ, b.drawn))
                            .at(st.id, None, None)
                            .cite("27-600 ENG10, 5.1.2/5.1.3/6.1.2"),
                    ),
                    Some(_) if b.unknown > 0 => out.push(
                        Finding::new("PLC009", Severity::Info, format!("{} {}: Busstrom {name} von {} Modul(en) unbekannt, Summe unvollständig.", st.tag, u.typ, b.unknown)).at(st.id, None, None),
                    ),
                    Some(_) => {}
                    None => unknown_budget = true,
                }
            }
            if unknown_budget {
                out.push(Finding::new("PLC009", Severity::Info, format!("{}: Busstrom-Budget der CPU oder eines Modulträgers nicht erfasst, Summe nicht geprüft.", st.tag)).at(st.id, None, None));
            }
        }

        // channel uses
        let per_channel = channel_uses(st);
        for u in &st.uses {
            for f in check_use_in(cat, st, &l, u.slot, &u.channel, u.class, u.signal) {
                out.push(f.dp(&u.dp));
            }
        }
        for ((slot, ch), dps) in &per_channel {
            out.extend(shared_channel(st, *slot, ch, dps));
        }

        // manufacturer rules on unused channels: a hard rule per channel, the "set unused to …" rule once per module
        for s in &l.slots {
            let Some(m) = module_type(cat, st, &l, s.slot) else { continue };
            let mut unset: Vec<&str> = Vec::new();
            let mut wanted: Option<&Vec<String>> = None;
            for ch in &m.channels {
                let used =
                    per_channel.contains_key(&(s.slot, ch.name.to_ascii_uppercase())) || ctx.wired.iter().any(|w| w.station == st.id && w.slot == s.slot && w.channel.eq_ignore_ascii_case(&ch.name));
                if used {
                    continue;
                }
                let cfg = st.config_of(s.slot, &ch.name, l.rio);
                let hard = m.rules.iter().find_map(|r| match r {
                    Rule::MustBeWired { option } if cfg.is_some_and(|c| c.eq_ignore_ascii_case(option)) => Some(option),
                    _ => None,
                });
                if let Some(option) = hard {
                    out.push(
                        Finding::new("PLC016", Severity::Error, format!("{} {}: Stellung {option} verlangt einen angeschlossenen Fühler; Kanal ist frei.", st.module_tag(s.slot), ch.name))
                            .at(st.id, Some(s.slot), Some(&ch.name))
                            .src(m),
                    );
                    continue;
                }
                for r in &m.rules {
                    if let Rule::UnusedSetTo { options } = r {
                        if !cfg.is_some_and(|c| options.iter().any(|o| o.eq_ignore_ascii_case(c))) {
                            unset.push(&ch.name);
                            wanted = Some(options);
                        }
                    }
                }
            }
            if let (Some(options), false) = (wanted, unset.is_empty()) {
                let what = m.channels.iter().find(|c| c.name == unset[0]).map(|c| c.config.label()).unwrap_or("Stellung");
                let mut f = Finding::new("PLC016", Severity::Warning, format!("{} {}: unbenutzte Kanäle müssen auf {} stehen.", st.module_tag(s.slot), unset.join(", "), options.join(" oder ")))
                    .at(st.id, Some(s.slot), None)
                    .src(m);
                if let Some(o) = options.first() {
                    f.fix = Some(Fix {
                        label: format!("{what} {} auf {o}", if unset.len() == 1 { unset[0].to_string() } else { format!("{} Kanäle", unset.len()) }),
                        command: "plc.config".into(),
                        arg: format!("station={};steckplatz={};kanal={};stellung={o}", st.id, s.slot, unset.join(",")),
                    });
                }
                out.push(f);
            }
        }

        // free channels per card
        if let Some(spare) = ctx.spare_channels.filter(|n| *n > 0) {
            for s in &l.slots {
                let Some(m) = module_type(cat, st, &l, s.slot) else { continue };
                let cap = m.channels.len();
                let used = st.uses.iter().filter(|u| u.slot == s.slot).count();
                if used > 0 && cap.saturating_sub(used) < spare as usize {
                    out.push(Finding::new("PLC020", Severity::Info, format!("{} Steckplatz {}: {used} von {cap} Kanälen belegt, {spare} sollen frei bleiben.", st.tag, s.slot)).at(
                        st.id,
                        Some(s.slot),
                        None,
                    ));
                }
            }
        }

        // wiring in the schema against the assignment
        let mut wired_per: BTreeMap<(u16, String), Vec<&str>> = BTreeMap::new();
        for w in ctx.wired.iter().filter(|w| w.station == st.id) {
            wired_per.entry((w.slot, w.channel.to_ascii_uppercase())).or_default().push(&w.device);
        }
        for ((slot, ch), devs) in &wired_per {
            if devs.len() > 1 {
                out.push(Finding::new("PLC011", Severity::Error, format!("{} {ch}: im Schema mit {} verdrahtet.", st.module_tag(*slot), devs.join(", "))).at(st.id, Some(*slot), Some(ch)));
            }
            let uses = st.uses_of(*slot, ch);
            match uses.first() {
                None => out.push(Finding::new("PLC024", Severity::Info, format!("{} {ch}: im Schema verdrahtet ({}), aber keinem Datenpunkt zugeordnet.", st.module_tag(*slot), devs.join(", "))).at(
                    st.id,
                    Some(*slot),
                    Some(ch),
                )),
                Some(u) if !u.device.is_empty() && !devs.iter().any(|d| d.eq_ignore_ascii_case(&u.device)) => {
                    out.push(
                        Finding::new("PLC024", Severity::Warning, format!("{} {ch}: zugeordnet ist {}, verdrahtet ist {}.", st.module_tag(*slot), u.device, devs.join(", ")))
                            .at(st.id, Some(*slot), Some(ch))
                            .dp(&u.dp),
                    );
                }
                _ => {}
            }
        }
    }

    // a data point on several channels
    let mut where_dp: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for st in &proj.stations {
        for u in &st.uses {
            where_dp.entry(u.dp.as_str()).or_default().push(format!("{} {}", st.module_tag(u.slot), u.channel));
        }
    }
    for (dp, at) in &where_dp {
        if at.len() > 1 {
            out.push(Finding::new("PLC012", Severity::Error, format!("Datenpunkt {dp} liegt auf {} Kanälen: {}.", at.len(), at.join(", "))).dp(dp));
        }
    }
    // data points of the plant model without channel
    for d in ctx.demands {
        if !where_dp.contains_key(d.dp.as_str()) {
            out.push(Finding::new("PLC021", Severity::Warning, format!("Datenpunkt {} ({} {}) hat keinen Kanal.", d.dp, d.class.code(), d.text)).dp(&d.dp));
        }
    }
    // channels bound to a data point that is no longer there
    if ctx.points_known {
        for st in &proj.stations {
            for u in st.uses.iter().filter(|u| !u.dp.is_empty() && !ctx.demands.iter().any(|d| d.dp == u.dp)) {
                let at = format!("{} {}", st.module_tag(u.slot), u.channel);
                out.push(Finding::new("PLC027", Severity::Warning, format!("Kanal {at} trägt den Datenpunkt {}, den es nicht mehr gibt.", u.dp)).at(st.id, Some(u.slot), Some(&u.channel)).dp(&u.dp));
            }
        }
    }
    for t in draft_types {
        out.push(Finding::new("PLC018", Severity::Info, format!("Daten von {t} sind noch nicht von Hand gegen das Herstellerdokument geprüft.")));
    }
    out.sort_by(|a, b| a.severity.cmp(&b.severity).then_with(|| a.station.cmp(&b.station)).then_with(|| a.slot.cmp(&b.slot)));
    out
}

/// What the one slot check of the general model finds on a station, by global slot.
struct Seats {
    not_a_card: BTreeSet<u16>,
    wrong_kind: BTreeSet<u16>,
    /// slots with several cards, and how many
    doubled: Vec<(u16, usize)>,
    /// the bus sums per unit (carrier key `(false, unit)`), in unit order
    buses: Vec<BusUse<(bool, usize)>>,
}

/// The modules of the station as seats in its units (CPU and holders, slots numbered within each unit), checked by
/// [`kxcatalog::check_seats`]. A slot the units do not have is a slot of the first unit that no slot of it carries.
fn seating(cat: &Catalog, st: &Station, l: &Layout) -> Seats {
    let mut types: HashMap<(bool, usize), DeviceType> = HashMap::new();
    for (ui, u) in l.units.iter().enumerate() {
        if let Some(m) = cat.get(&u.typ) {
            types.insert((false, ui), from_module(m));
        }
    }
    let mut seats = Vec::new();
    for p in &st.modules {
        if let Some(m) = cat.get(&p.typ) {
            types.insert((true, p.slot as usize), from_module(m));
        }
        let (carrier, slot) = match l.slot(p.slot) {
            Some(info) => (info.unit, p.slot.saturating_sub(l.units[info.unit].first_slot)),
            None => (0, p.slot),
        };
        seats.push(Seating { card: (true, p.slot as usize), carrier: (false, carrier), slot: slot.to_string() });
    }
    let report = check_seats(&seats, &types, &[BUS_5V, BUS_VPLUS]);
    let mut out = Seats { not_a_card: BTreeSet::new(), wrong_kind: BTreeSet::new(), doubled: Vec::new(), buses: report.buses };
    for p in report.problems {
        match p {
            SeatProblem::NotACard { card, .. } => {
                out.not_a_card.insert(card.1 as u16);
            }
            SeatProblem::WrongKind { card, .. } => {
                out.wrong_kind.insert(card.1 as u16);
            }
            SeatProblem::Doubled { cards, .. } => out.doubled.push((cards[0].1 as u16, cards.len())),
            SeatProblem::NoSlot { .. } => {}
        }
    }
    out
}

pub(crate) fn channel_uses(st: &Station) -> BTreeMap<(u16, String), Vec<&str>> {
    let mut uses = BTreeMap::new();
    for u in &st.uses {
        uses.entry((u.slot, u.channel.to_ascii_uppercase())).or_insert_with(Vec::new).push(u.dp.as_str());
    }
    uses
}

pub(crate) fn shared_channel(st: &Station, slot: u16, ch: &str, dps: &[&str]) -> Option<Finding> {
    (dps.len() > 1).then(|| Finding::new("PLC011", Severity::Error, format!("{} {ch}: doppelt belegt mit {}.", st.module_tag(slot), dps.join(", "))).at(st.id, Some(slot), Some(ch)))
}

fn note_type(m: &ModuleType, station: u32, slot: Option<u16>, out: &mut Vec<Finding>, drafts: &mut BTreeSet<String>) {
    match &m.lifecycle {
        Lifecycle::Active => {}
        Lifecycle::PhaseOut { until } => {
            let next = if m.successor.is_empty() { String::new() } else { format!(", Nachfolger {}", m.successor) };
            out.push(Finding::new("PLC017", Severity::Info, format!("{} wird nicht mehr hergestellt, Reparatur bis {until}{next}.", m.typ)).at(station, slot, None).src(m));
        }
        Lifecycle::Discontinued { since } => {
            out.push(Finding::new("PLC017", Severity::Warning, format!("{} ist abgekündigt (seit {since}).", m.typ)).at(station, slot, None).src(m));
        }
    }
    if !m.incomplete.is_empty() {
        out.push(Finding::new("PLC019", Severity::Warning, format!("{}: {}", m.typ, m.incomplete)).at(station, slot, None).src(m));
    }
    if !m.review.is_checked() {
        drafts.insert(m.typ.clone());
    }
}

/// Values of module settings: allowed values, numbers in range, required ones present.
fn check_settings(m: &ModuleType, values: &BTreeMap<String, String>, station: u32, slot: Option<u16>, tag: &str, out: &mut Vec<Finding>) {
    for s in &m.settings {
        match values.iter().find(|(k, _)| k.eq_ignore_ascii_case(&s.key)).map(|(_, v)| v.as_str()) {
            None if s.required && s.default.is_none() => {
                out.push(Finding::new("PLC026", Severity::Warning, format!("{tag}: {} ({}) nicht festgelegt.", s.label, s.kind.label())).at(station, slot, None).src(m));
            }
            Some(v) if !s.values.is_empty() && !s.values.iter().any(|x| x == v) => {
                out.push(Finding::new("PLC026", Severity::Error, format!("{tag}: {} = {v} gibt es nicht ({}).", s.label, s.values.join(", "))).at(station, slot, None).src(m));
            }
            Some(v) if s.range.is_some() => {
                let (a, b) = s.range.expect("eben geprüft");
                if !v.parse::<u32>().is_ok_and(|n| n >= a && n <= b) {
                    out.push(Finding::new("PLC026", Severity::Error, format!("{tag}: {} = {v} liegt nicht in {a}–{b}.", s.label)).at(station, slot, None).src(m));
                }
            }
            _ => {}
        }
    }
}
