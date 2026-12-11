//! Device types: the real hardware behind a device, as in its data sheet. Its connections with kind, role and limits,
//! grouped (a PLC channel, a port), and options that bring extra terminals (fault signal, 0–10 V input). A product
//! names its device type; symbols are views of a device of that type.

use crate::model::{Entry, Meta, Status};
use serde::{Deserialize, Serialize};

/// Where a value comes from. An estimated value gives a warning in the checks, a stored or data sheet one an error.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// entered or checked by a person
    #[default]
    Stored,
    /// guessed (from a symbol's pin names, an article text), to be confirmed
    Estimated,
    /// read from a data sheet or manufacturer data
    DataSheet,
}

impl Origin {
    pub fn label(self) -> &'static str {
        match self {
            Origin::Stored => "erfasst",
            Origin::Estimated => "geschätzt",
            Origin::DataSheet => "Datenblatt",
        }
    }
}

/// How a conductor is connected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnKind {
    /// a terminal of unknown form
    #[default]
    Terminal,
    Screw,
    Spring,
    /// pin of a plug
    PlugPin,
    /// port of a field bus or network
    BusPort,
}

impl ConnKind {
    pub fn label(self) -> &'static str {
        match self {
            ConnKind::Terminal => "Klemme",
            ConnKind::Screw => "Schraubklemme",
            ConnKind::Spring => "Federklemme",
            ConnKind::PlugPin => "Steckerstift",
            ConnKind::BusPort => "Busanschluss",
        }
    }
}

/// What a connection carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnRole {
    #[default]
    Other,
    /// phase conductor
    L,
    N,
    Pe,
    /// plus of a DC supply or of a two-wire signal (`+24 V`)
    Plus,
    /// zero or minus of a DC supply or of a two-wire signal (`0 V`, `GND`)
    Zero,
    SignalIn,
    SignalOut,
    /// reference shared by several signals (`COM`, `L` of an input group)
    Reference,
    CoilA1,
    CoilA2,
    /// common contact (`11`, `co`)
    ContactCommon,
    /// make contact (`14`, `no`)
    ContactMake,
    /// break contact (`12`, `nc`)
    ContactBreak,
    /// line of a field bus (`D+`, `A`, `MBus`)
    Bus,
    Shield,
}

impl ConnRole {
    pub const ALL: [ConnRole; 16] = [
        ConnRole::Other,
        ConnRole::L,
        ConnRole::N,
        ConnRole::Pe,
        ConnRole::Plus,
        ConnRole::Zero,
        ConnRole::SignalIn,
        ConnRole::SignalOut,
        ConnRole::Reference,
        ConnRole::CoilA1,
        ConnRole::CoilA2,
        ConnRole::ContactCommon,
        ConnRole::ContactMake,
        ConnRole::ContactBreak,
        ConnRole::Bus,
        ConnRole::Shield,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ConnRole::Other => "",
            ConnRole::L => "L",
            ConnRole::N => "N",
            ConnRole::Pe => "PE",
            ConnRole::Plus => "+",
            ConnRole::Zero => "0 V",
            ConnRole::SignalIn => "Signal ein",
            ConnRole::SignalOut => "Signal aus",
            ConnRole::Reference => "Bezug",
            ConnRole::CoilA1 => "Spule A1",
            ConnRole::CoilA2 => "Spule A2",
            ConnRole::ContactCommon => "Kontakt Wurzel",
            ConnRole::ContactMake => "Schliesser",
            ConnRole::ContactBreak => "Öffner",
            ConnRole::Bus => "Bus",
            ConnRole::Shield => "Schirm",
        }
    }
}

/// AC, DC or both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Current {
    Ac,
    Dc,
    AcDc,
}

/// What a connection takes. Empty fields are not known.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    /// highest voltage in V
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volts: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<Current>,
    /// highest current in A
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amps: Option<f64>,
    /// signal kinds it reads or gives, as codes of `kxmodel::Signal` (`0-10V`, `PT1000`)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signals: Vec<String>,
    /// conductor cross-section in mm², smallest and largest
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<[f64; 2]>,
    /// conductors per terminal
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conductors: Option<u8>,
}

impl Limits {
    pub fn is_empty(&self) -> bool {
        *self == Limits::default()
    }
}

/// One connection of a device type.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Conn {
    /// name as printed on the device (`11`, `L`, `X0.3`); unique within the type
    pub name: String,
    /// label beside it when the device prints one (`E3`, `COM`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(default)]
    pub kind: ConnKind,
    #[serde(default)]
    pub role: ConnRole,
    /// group it belongs to (a PLC channel, a port), empty when none
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    #[serde(default, skip_serializing_if = "Limits::is_empty")]
    pub limits: Limits,
    #[serde(default)]
    pub origin: Origin,
}

/// A group of connections that work together: a PLC channel, a communication port.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ConnGroup {
    /// as on the label (`E3`, `x.1`)
    pub name: String,
    /// what it is (`DI`, `AO`, `REL`, `Port`)
    pub kind: String,
    /// offset from the device's base address, for channels
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<u16>,
    /// protocol of a port (`RS-485`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub protocol: String,
    /// connections shared with other groups (common, ground), by name
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference: Vec<String>,
}

/// An option of a device type: connections that exist only when it is chosen. A connection or group with the name of
/// one of the type replaces it (another label, role or protocol), any other is added.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DevOption {
    /// stable key (`stoermeldung`)
    pub key: String,
    /// as offered (`Störmeldung`)
    pub label: String,
    #[serde(default)]
    pub connections: Vec<Conn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<ConnGroup>,
    /// group of options of which at most one is chosen (port variants), empty when it combines freely
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub choice: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DeviceType {
    #[serde(flatten)]
    pub meta: Meta,
    #[serde(default)]
    pub maker: String,
    /// type designation of the maker (`PCD2.E110`)
    pub typ: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default)]
    pub connections: Vec<Conn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<ConnGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<DevOption>,
    /// the symbols that show a device of this type (main symbol and part symbols) and which pin shows which connection
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PartSymbol>,
    /// places where add-ons mount on a device of this type (side, front) and how many each takes
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<Place>,
    /// an add-on: the carriers it mounts on and where; its connections join the carrier's
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mounts_on: Option<Mount>,
    /// plugs of the device with their type, coding and counterpart
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugs: Vec<Plug>,
    /// slots of a carrier (CPU, module holder) for cards
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<SlotDef>,
    /// what a carrier supplies to the cards in its slots, per bus (`+5V` in mA)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub budgets: Vec<BusAmount>,
    /// what a card draws from the bus of its carrier, per bus
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bus_load: Vec<BusAmount>,
    /// what kind of card it is for the slots (`E/A`, `Kommunikation`), empty when it is no card
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub card_kind: String,
}

/// A place on a carrier where add-ons mount, and how many it takes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// as offered (`seitlich`, `Front`)
    pub name: String,
    pub count: u8,
}

/// Where an add-on mounts: on carriers of these types (type designation or id), at this place.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mount {
    pub carriers: Vec<String>,
    pub place: String,
}

/// A plug of a device.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plug {
    /// as on the device (`X1`)
    pub name: String,
    /// plug type (`GST18i3`, `RJ45`)
    pub typ: String,
    #[serde(default)]
    pub poles: u16,
    /// coding (`A`, colour), empty when uncoded
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub coding: String,
    /// type of the plug that fits it (`GST18i3 Buchse`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mate: String,
}

impl Plug {
    /// Whether plug `other` fits this one: its type is the counterpart (either way), the poles and the coding agree.
    /// `Err` says why not, in German.
    pub fn fits(&self, other: &Plug) -> Result<(), String> {
        let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
        let mates = (!self.mate.is_empty() && same(&self.mate, &other.typ)) || (!other.mate.is_empty() && same(&other.mate, &self.typ));
        if !mates {
            return Err(format!("{} ist nicht das Gegenstück zu {}", other.typ, self.typ));
        }
        if self.poles != 0 && other.poles != 0 && self.poles != other.poles {
            return Err(format!("{} gegen {} Pole", self.poles, other.poles));
        }
        if !same(&self.coding, &other.coding) {
            return Err(format!("Kodierung {} gegen {}", show(&self.coding), show(&other.coding)));
        }
        Ok(())
    }
}

fn show(coding: &str) -> &str {
    if coding.trim().is_empty() {
        "keine"
    } else {
        coding.trim()
    }
}

/// A slot of a carrier.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SlotDef {
    /// as numbered on the carrier (`0`, `3`)
    pub name: String,
    /// the card kinds it takes; empty takes every card
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<String>,
}

/// An amount on a bus of a carrier (`+5V`, 500 mA).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BusAmount {
    pub bus: String,
    pub ma: u32,
}

/// A symbol of a device type's part set: a library symbol and which of its pins shows which connection of the type.
/// The same symbol may stand in many sets and in one set several times (two make contacts: 13/14 and 43/44).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PartSymbol {
    /// id of the library symbol (`FEK001`)
    pub symbol: String,
    /// the main symbol of the set (coil, device); the others are part symbols linked to it
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub main: bool,
    #[serde(default)]
    pub pins: Vec<PinMap>,
}

/// Pin `pin` of a symbol (index in the symbol's order, from 0) shows connection `conn`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PinMap {
    pub pin: u16,
    pub conn: String,
    #[serde(default)]
    pub origin: Origin,
}

/// What the check of a part set finds.
#[derive(Clone, Debug, PartialEq)]
pub enum PartFinding {
    /// a connection no symbol of the set shows; `option`: the option that brings it
    NotShown { conn: String, option: Option<String> },
    /// a connection shown by more than one pin of the set: (part index, pin)
    ShownTwice { conn: String, at: Vec<(usize, u16)> },
    /// a pin assigned to a connection the type does not have
    UnknownConn { part: usize, pin: u16, conn: String },
    /// a pin the symbol does not have
    NoSuchPin { part: usize, pin: u16 },
    /// a symbol not found in the libraries
    NoSuchSymbol { part: usize, symbol: String },
    /// the set has no main symbol, or more than one
    Mains(usize),
}

impl PartFinding {
    /// The finding as the editor shows it; `symbol` names a part by its index.
    pub fn text(&self, symbol: impl Fn(usize) -> String) -> String {
        match self {
            PartFinding::NotShown { conn, option: None } => format!("Anschluss {conn} zeigt kein Symbol."),
            PartFinding::NotShown { conn, option: Some(o) } => format!("Anschluss {conn} (Option {o}) zeigt kein Symbol."),
            PartFinding::ShownTwice { conn, at } => {
                format!("Anschluss {conn} ist mehrfach gezeigt: {}.", at.iter().map(|(p, pin)| format!("{} Pin {}", symbol(*p), pin + 1)).collect::<Vec<_>>().join(", "))
            }
            PartFinding::UnknownConn { part, pin, conn } => format!("{} Pin {}: den Anschluss {conn} hat der Typ nicht.", symbol(*part), pin + 1),
            PartFinding::NoSuchPin { part, pin } => format!("{} hat keinen Pin {}.", symbol(*part), pin + 1),
            PartFinding::NoSuchSymbol { symbol: s, .. } => format!("Symbol {s} fehlt in den Bibliotheken."),
            PartFinding::Mains(0) => "Kein Hauptsymbol im Satz.".to_string(),
            PartFinding::Mains(n) => format!("{n} Hauptsymbole im Satz, erlaubt ist eines."),
        }
    }
}

impl DeviceType {
    pub fn option(&self, key: &str) -> Option<&DevOption> {
        self.options.iter().find(|o| o.key.eq_ignore_ascii_case(key.trim()))
    }

    /// The connections of a device of this type with the options `chosen`: the type's own, replaced or extended by
    /// those of each chosen option, with the option that brings each (`None`: always there).
    pub fn connections_with<'a>(&'a self, chosen: &[String]) -> Vec<(&'a Conn, Option<&'a DevOption>)> {
        let mut out: Vec<(&Conn, Option<&DevOption>)> = self.connections.iter().map(|c| (c, None)).collect();
        for o in self.options.iter().filter(|o| chosen.iter().any(|k| k.eq_ignore_ascii_case(&o.key))) {
            for c in &o.connections {
                match out.iter_mut().find(|(x, _)| x.name == c.name) {
                    Some(slot) => *slot = (c, Some(o)),
                    None => out.push((c, Some(o))),
                }
            }
        }
        out
    }

    /// Checks the part set: every connection (also those of options) shown exactly once, pins and connections that
    /// exist, one main symbol. `pins_of` gives the pin names of a library symbol, `None` when it is missing.
    pub fn check_parts(&self, pins_of: impl Fn(&str) -> Option<Vec<String>>) -> Vec<PartFinding> {
        let mut out = Vec::new();
        let mains = self.parts.iter().filter(|p| p.main).count();
        if !self.parts.is_empty() && mains != 1 {
            out.push(PartFinding::Mains(mains));
        }
        let all: Vec<(&Conn, Option<&DevOption>)> = self.connections.iter().map(|c| (c, None)).chain(self.options.iter().flat_map(|o| o.connections.iter().map(move |c| (c, Some(o))))).collect();
        let mut shown: Vec<(&str, usize, u16)> = Vec::new();
        for (i, part) in self.parts.iter().enumerate() {
            let pins = pins_of(&part.symbol);
            if pins.is_none() {
                out.push(PartFinding::NoSuchSymbol { part: i, symbol: part.symbol.clone() });
            }
            for m in &part.pins {
                if pins.as_ref().is_some_and(|p| m.pin as usize >= p.len()) {
                    out.push(PartFinding::NoSuchPin { part: i, pin: m.pin });
                } else if !all.iter().any(|(c, _)| c.name == m.conn) {
                    out.push(PartFinding::UnknownConn { part: i, pin: m.pin, conn: m.conn.clone() });
                } else {
                    shown.push((m.conn.as_str(), i, m.pin));
                }
            }
        }
        let mut seen: Vec<&str> = Vec::new();
        for (c, o) in all {
            if seen.contains(&c.name.as_str()) {
                continue;
            }
            seen.push(&c.name);
            let at: Vec<(usize, u16)> = shown.iter().filter(|s| s.0 == c.name).map(|s| (s.1, s.2)).collect();
            match at.len() {
                0 => out.push(PartFinding::NotShown { conn: c.name.clone(), option: o.map(|o| o.label.clone()) }),
                1 => {}
                _ => out.push(PartFinding::ShownTwice { conn: c.name.clone(), at }),
            }
        }
        out
    }

    /// A part for library symbol `symbol` with pins `pins`: each pin named like a connection that no part of the set
    /// shows yet is assigned to it, marked estimated.
    pub fn match_by_name(&self, symbol: &str, pins: &[String]) -> PartSymbol {
        let taken: Vec<&str> = self.parts.iter().flat_map(|p| p.pins.iter().map(|m| m.conn.as_str())).collect();
        let known = |n: &str| self.connections.iter().chain(self.options.iter().flat_map(|o| o.connections.iter())).any(|c| c.name == n);
        let pins = pins
            .iter()
            .enumerate()
            .filter(|(_, n)| !n.trim().is_empty() && known(n.trim()) && !taken.contains(&n.trim()))
            .map(|(i, n)| PinMap { pin: i as u16, conn: n.trim().to_string(), origin: Origin::Estimated })
            .collect();
        PartSymbol { symbol: symbol.to_string(), main: self.parts.iter().all(|p| !p.main), pins }
    }

    /// Whether an add-on of this type mounts on a carrier of type `carrier` (by type designation or id).
    pub fn mounts(&self, carrier: &DeviceType) -> bool {
        self.mounts_on.as_ref().is_some_and(|m| m.carriers.iter().any(|c| c.trim().eq_ignore_ascii_case(&carrier.typ) || c.trim() == carrier.meta.id))
    }

    /// The slot of this name.
    pub fn slot(&self, name: &str) -> Option<&SlotDef> {
        self.slots.iter().find(|s| s.name.trim().eq_ignore_ascii_case(name.trim()))
    }

    /// The groups of a device of this type with the options `chosen` (a port variant sets its protocol).
    pub fn groups_with<'a>(&'a self, chosen: &[String]) -> Vec<&'a ConnGroup> {
        let mut out: Vec<&ConnGroup> = self.groups.iter().collect();
        for o in self.options.iter().filter(|o| chosen.iter().any(|k| k.eq_ignore_ascii_case(&o.key))) {
            for g in &o.groups {
                match out.iter_mut().find(|x| x.name == g.name) {
                    Some(slot) => *slot = g,
                    None => out.push(g),
                }
            }
        }
        out
    }
}

/// The device type of an article by its type designation (`maker` narrows when given): released before draft,
/// deprecated last; case is ignored.
pub fn find<'a>(types: &'a [DeviceType], maker: &str, typ: &str) -> Option<&'a DeviceType> {
    let (maker, typ) = (maker.trim(), typ.trim());
    let rank = |s: Status| match s {
        Status::Released => 0,
        Status::Draft => 1,
        Status::Deprecated => 2,
    };
    types
        .iter()
        .filter(|t| !typ.is_empty() && t.typ.trim().eq_ignore_ascii_case(typ))
        .filter(|t| maker.is_empty() || t.maker.trim().is_empty() || t.maker.trim().eq_ignore_ascii_case(maker))
        .min_by_key(|t| rank(t.meta.status))
}

impl Entry for DeviceType {
    const DIR: &'static str = "geraetetypen";
    const KIND: &'static str = "geraetetyp";
    fn meta(&self) -> &Meta {
        &self.meta
    }
    fn meta_mut(&mut self) -> &mut Meta {
        &mut self.meta
    }
}
