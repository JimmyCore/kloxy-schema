//! Module types as the program uses them: expanded from the data files ([`crate::data`]), every channel
//! knows its terminals, signals and configuration options.

use crate::signal::{IoClass, Signal};
use serde::{Deserialize, Serialize};

/// What a module type is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModuleKind {
    /// CPU (base unit with slots)
    #[serde(rename = "cpu")]
    Cpu,
    /// module holder (extension with slots)
    #[serde(rename = "traeger")]
    Holder,
    /// I/O module for a slot
    #[serde(rename = "ea")]
    Io,
    /// remote I/O station on a field bus (E-Line): no slot, own bus address
    #[serde(rename = "rio")]
    Rio,
    /// communication module for a slot (RS-485, BACnet MS/TP, M-Bus, LON, DALI …)
    #[serde(rename = "komm")]
    Comm,
    /// memory or firmware module for a slot (flash, SD card, BACnet firmware)
    #[serde(rename = "speicher")]
    Memory,
}

impl ModuleKind {
    /// Goes into a slot of a CPU or module holder.
    pub fn slotted(self) -> bool {
        matches!(self, ModuleKind::Io | ModuleKind::Comm | ModuleKind::Memory)
    }
}

/// Kind of a channel as built by the manufacturer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    #[serde(rename = "DI")]
    Di,
    /// transistor output
    #[serde(rename = "DO")]
    Do,
    #[serde(rename = "AI")]
    Ai,
    #[serde(rename = "AO")]
    Ao,
    /// universal input: analogue or binary
    #[serde(rename = "UI")]
    Ui,
    /// configurable binary input or output
    #[serde(rename = "UIO")]
    Uio,
    /// relay output
    #[serde(rename = "REL")]
    Relay,
    /// triac output
    #[serde(rename = "TRIAC")]
    Triac,
}

impl Kind {
    pub fn code(self) -> &'static str {
        match self {
            Kind::Di => "DI",
            Kind::Do => "DO",
            Kind::Ai => "AI",
            Kind::Ao => "AO",
            Kind::Ui => "UI",
            Kind::Uio => "UIO",
            Kind::Relay => "REL",
            Kind::Triac => "TRIAC",
        }
    }

    /// Whether a channel of this kind can carry a data point of class `c`.
    pub fn serves(self, c: IoClass) -> bool {
        match self {
            Kind::Di => c == IoClass::Di,
            Kind::Do | Kind::Relay | Kind::Triac => c == IoClass::Do,
            Kind::Ai => c == IoClass::Ai,
            Kind::Ao => c == IoClass::Ao,
            Kind::Ui => matches!(c, IoClass::Ai | IoClass::Di),
            Kind::Uio => matches!(c, IoClass::Di | IoClass::Do),
        }
    }

    /// The class a channel of this kind stands for in counts and lists (universal kinds: their first use).
    pub fn main_class(self) -> IoClass {
        match self {
            Kind::Di | Kind::Uio => IoClass::Di,
            Kind::Do | Kind::Relay | Kind::Triac => IoClass::Do,
            Kind::Ai | Kind::Ui => IoClass::Ai,
            Kind::Ao => IoClass::Ao,
        }
    }

    /// Ranking when several kinds fit: the dedicated kind first, universal ones last (they are the
    /// scarce resource).
    pub fn preference(self, c: IoClass) -> u8 {
        match (self, c) {
            (Kind::Ui, _) | (Kind::Uio, _) => 2,
            (Kind::Relay, IoClass::Do) => 1,
            _ => 0,
        }
    }
}

/// Role of a terminal within its channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    /// signal terminal of an input or output
    #[serde(rename = "signal")]
    Signal,
    /// common contact of a relay (co)
    #[serde(rename = "co")]
    Common,
    /// make contact (no)
    #[serde(rename = "no")]
    Make,
    /// break contact (nc)
    #[serde(rename = "nc")]
    Break,
    /// plus of a two-wire channel
    #[serde(rename = "+")]
    Plus,
    /// minus of a two-wire channel
    #[serde(rename = "-")]
    Minus,
}

impl Role {
    pub fn code(self) -> &'static str {
        match self {
            Role::Signal => "",
            Role::Common => "co",
            Role::Make => "no",
            Role::Break => "nc",
            Role::Plus => "+",
            Role::Minus => "-",
        }
    }
}

/// One terminal exactly as on the device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Terminal {
    /// as printed: `0`, `9`, `X5.2`
    pub id: String,
    /// as on the label: `E0`, `COM`, `L`, `-`, `A0.co`, `24V`
    pub label: String,
}

/// Terminal of a channel with its role.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChannelTerm {
    pub terminal: String,
    pub role: Role,
}

/// How a channel is set to a signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ConfigKind {
    /// fixed by the module type
    #[default]
    #[serde(rename = "fest")]
    Fixed,
    /// jumper on the circuit board
    #[serde(rename = "bruecke")]
    Jumper,
    /// DIP switch
    #[serde(rename = "dip")]
    Dip,
    /// in the configuration of the programming tool
    #[serde(rename = "software")]
    Software,
    /// slide or toggle switch on the module
    #[serde(rename = "schalter")]
    Switch,
    /// rotary switch (addresses)
    #[serde(rename = "drehschalter")]
    Rotary,
}

impl ConfigKind {
    pub fn label(self) -> &'static str {
        match self {
            ConfigKind::Fixed => "fest",
            ConfigKind::Jumper => "Brücke",
            ConfigKind::Dip => "DIP-Schalter",
            ConfigKind::Software => "Software",
            ConfigKind::Switch => "Schalter",
            ConfigKind::Rotary => "Drehschalter",
        }
    }
}

/// One setting of a configurable channel and the signals it allows (`T` → Pt1000, Ni1000).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConfigOption {
    pub key: String,
    pub signals: Vec<Signal>,
    /// how the setting is made on the module (`DIP 1 aus, 2 aus, 3 aus, 4 ein`)
    pub detail: String,
}

/// One channel of a module.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    /// as on the label: `E3`, `A0`, `DI11`, `CH4`, `I/O_7`
    pub name: String,
    pub kind: Kind,
    /// offset from the module's base address (Saia: `E3` → 3)
    pub index: u16,
    pub terminals: Vec<ChannelTerm>,
    /// reference terminals (common, ground) shared with other channels
    pub reference: Vec<String>,
    pub signals: Vec<Signal>,
    pub config: ConfigKind,
    /// settings of a configurable channel; empty for fixed channels
    pub options: Vec<ConfigOption>,
    /// channel has a manual override on the module
    pub manual: bool,
}

impl Channel {
    /// Whether this channel can carry `need` (any setting).
    pub fn offers(&self, need: Signal) -> bool {
        self.signals.iter().any(|s| s.covers(need))
    }

    /// Settings that make the channel carry `need`.
    pub fn options_for(&self, need: Signal) -> Vec<&ConfigOption> {
        self.options.iter().filter(|o| o.signals.iter().any(|s| s.covers(need))).collect()
    }

    pub fn option(&self, key: &str) -> Option<&ConfigOption> {
        self.options.iter().find(|o| o.key.eq_ignore_ascii_case(key))
    }

    /// Terminal ids of the channel's own terminals, in order.
    pub fn terminal_ids(&self) -> Vec<&str> {
        self.terminals.iter().map(|t| t.terminal.as_str()).collect()
    }
}

/// State of a model in the manufacturer's range.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Lifecycle {
    #[default]
    #[serde(rename = "aktiv")]
    Active,
    /// no longer produced, repair until the date
    #[serde(rename = "auslaufend")]
    PhaseOut { until: String },
    /// no longer produced, repair phase over
    #[serde(rename = "abgekuendigt")]
    Discontinued { since: String },
}

/// Hardware watchdog of the CPU at I/O address 255 (manual 27-600, A.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Watchdog {
    /// can be used on all base addresses
    #[default]
    #[serde(rename = "frei")]
    Free,
    /// must not be on base address 240 (analogue, counter, motion modules)
    #[serde(rename = "nicht240")]
    Not240,
    /// on base address 240 the channel with address 255 cannot be used
    #[serde(rename = "adresse255")]
    Addr255,
}

/// Where the data comes from.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Source {
    /// document number, `27-600`
    pub doc: String,
    /// release, `ENG10`
    pub rev: String,
    pub date: String,
    pub title: String,
    pub url: String,
    /// page(s) in the document, `6-66`
    pub page: String,
}

impl Source {
    /// `27-600 ENG10 (2021-07-29), S. 6-66`
    pub fn cite(&self) -> String {
        let mut s = self.doc.clone();
        if !self.rev.is_empty() {
            s.push(' ');
            s.push_str(&self.rev);
        }
        if !self.date.is_empty() {
            s.push_str(&format!(" ({})", self.date));
        }
        if !self.page.is_empty() {
            s.push_str(&format!(", S. {}", self.page));
        }
        s
    }
}

/// Who vouches for the data.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Review {
    /// read from the document, not yet checked by a person
    #[serde(rename = "entwurf")]
    Draft { by: String },
    /// checked by a person against the document
    #[serde(rename = "geprueft")]
    Checked { by: String, at: String },
}

impl Default for Review {
    fn default() -> Self {
        Review::Draft { by: String::new() }
    }
}

impl Review {
    pub fn is_checked(&self) -> bool {
        matches!(self, Review::Checked { .. })
    }
}

/// Manufacturer rule that becomes a check.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Rule {
    /// a channel set to this option must be wired (W340: `T`)
    #[serde(rename = "beschaltet")]
    MustBeWired { option: String },
    /// unused channels must be set to one of these options (W340: `C`, `V`)
    #[serde(rename = "unbenutzt")]
    UnusedSetTo { options: Vec<String> },
}

/// A setting of the whole module (termination switch, bus address, plugged option module …).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    pub key: String,
    pub label: String,
    pub kind: ConfigKind,
    /// allowed values; empty for free numbers (rotary switch: `min..=max` in `range`)
    pub values: Vec<String>,
    pub range: Option<(u32, u32)>,
    pub default: Option<String>,
    /// must be decided in the drawing (finding when missing)
    pub required: bool,
    pub note: String,
}

/// A communication port of a module and its terminals. A port with variants gets its terminal labels from
/// the value of a setting (an option module such as PCD7.F150S on port x.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Port {
    /// `x.0`, `x.1`, `Port 0`
    pub name: String,
    /// `RS-485`, `BACnet MS/TP`, `M-Bus`
    pub protocol: String,
    /// terminal ids of the port
    pub terminals: Vec<String>,
    /// setting that selects the variant
    pub select: String,
    /// variant value → (terminal id, label) and protocol
    pub variants: Vec<PortVariant>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortVariant {
    pub value: String,
    pub protocol: String,
    pub labels: Vec<(String, String)>,
}

/// A module type of a manufacturer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModuleType {
    /// order code as printed: `PCD3.W340`
    pub typ: String,
    pub maker: String,
    /// `saia.pcd3`
    pub family: String,
    pub kind: ModuleKind,
    /// short description: `8 AI 12 bit: 0–10 V, 0–20 mA, Pt/Ni1000`
    pub title: String,
    pub lifecycle: Lifecycle,
    pub successor: String,
    pub source: Source,
    pub review: Review,
    /// plugs: `10-polig Typ A`, `X0..X11 6-polig`
    pub connector: String,
    pub terminals: Vec<Terminal>,
    pub channels: Vec<Channel>,
    /// internal current from the +5 V bus in mA (maximum)
    pub bus_5v: Option<u32>,
    /// internal current from the V+ bus in mA (maximum)
    pub bus_vplus: Option<u32>,
    pub watchdog: Watchdog,
    /// slots of a CPU or module holder
    pub slots: u16,
    /// supply budget of a CPU or holder for the modules in its slots (mA)
    pub budget_5v: Option<u32>,
    pub budget_vplus: Option<u32>,
    /// holder amplifies the I/O bus (PCD3.C200)
    pub amplifier: bool,
    pub rules: Vec<Rule>,
    /// terminal data not complete: what is missing (shown as a finding)
    pub incomplete: String,
    pub notes: Vec<String>,
    /// slots this module may use (CPU slots 0–3 for communication and memory modules)
    pub allowed_slots: Option<(u16, u16)>,
    /// at most one per station
    pub one_per_station: bool,
    pub settings: Vec<Setting>,
    pub ports: Vec<Port>,
}

impl ModuleType {
    pub fn channel(&self, name: &str) -> Option<&Channel> {
        self.channels.iter().find(|c| c.name.eq_ignore_ascii_case(name))
    }

    pub fn terminal(&self, id: &str) -> Option<&Terminal> {
        self.terminals.iter().find(|t| t.id == id)
    }

    /// Short count like `8 AI`, `4 DI + 10 REL` for lists and search.
    pub fn summary(&self) -> String {
        let mut counts: Vec<(Kind, usize)> = Vec::new();
        for c in &self.channels {
            match counts.iter_mut().find(|(k, _)| *k == c.kind) {
                Some((_, n)) => *n += 1,
                None => counts.push((c.kind, 1)),
            }
        }
        counts.iter().map(|(k, n)| format!("{n} {}", k.code())).collect::<Vec<_>>().join(" + ")
    }

    /// Number of channels able to carry class `c`.
    pub fn capacity(&self, c: IoClass) -> usize {
        self.channels.iter().filter(|ch| ch.kind.serves(c)).count()
    }

    pub fn setting(&self, key: &str) -> Option<&Setting> {
        self.settings.iter().find(|x| x.key.eq_ignore_ascii_case(key))
    }

    /// Label of a terminal, as the chosen settings make it (option module on a port).
    pub fn terminal_label(&self, id: &str, settings: &std::collections::BTreeMap<String, String>) -> Option<String> {
        for p in &self.ports {
            if p.select.is_empty() {
                continue;
            }
            if let Some(v) = settings.get(&p.select).and_then(|val| p.variants.iter().find(|x| &x.value == val)) {
                if let Some((_, l)) = v.labels.iter().find(|(t, _)| t == id) {
                    return Some(l.clone());
                }
            }
        }
        self.terminal(id).map(|t| t.label.clone())
    }

    pub fn is_analogue(&self) -> bool {
        self.channels.iter().any(|c| matches!(c.kind, Kind::Ai | Kind::Ao | Kind::Ui))
    }
}
