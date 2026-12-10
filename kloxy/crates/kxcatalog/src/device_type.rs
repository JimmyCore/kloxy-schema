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
