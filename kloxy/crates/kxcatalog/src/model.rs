//! Catalog entries. One JSON file per entry, English keys, German values.
//!
//! Rules:
//! * an entry is never deleted, only `Deprecated` (projects link to it directly),
//! * every save raises `version` by one,
//! * only `Released` entries are offered for new work.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Life cycle of an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// being written, not offered for new work
    #[default]
    Draft,
    Released,
    /// kept for old projects, `successor` may name the replacement
    Deprecated,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Draft => "Entwurf",
            Status::Released => "freigegeben",
            Status::Deprecated => "abgekündigt",
        }
    }
}

/// Common header of every entry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    /// stable, readable id; also the file name (`a-z 0-9 . _ -`)
    pub id: String,
    #[serde(default = "one")]
    pub version: u32,
    #[serde(default)]
    pub status: Status,
    /// UTC, `2026-11-17T09:30:00Z`
    #[serde(default)]
    pub changed_at: String,
    #[serde(default)]
    pub changed_by: String,
    /// id of the entry that replaces this one (when deprecated)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub successor: Option<String>,
}

fn one() -> u32 {
    1
}

impl Meta {
    pub fn new(id: &str) -> Meta {
        Meta { id: id.into(), version: 1, status: Status::Draft, changed_at: String::new(), changed_by: String::new(), successor: None }
    }
}

/// AKS function letter of a data point (VDI 3814).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Function {
    /// alarm / fault
    A,
    /// operating state
    B,
    /// feedback of a command
    R,
    /// switching command
    S,
    /// measured value
    X,
    /// setpoint / control value
    Y,
}

impl Function {
    pub fn letter(self) -> char {
        match self {
            Function::A => 'A',
            Function::B => 'B',
            Function::R => 'R',
            Function::S => 'S',
            Function::X => 'X',
            Function::Y => 'Y',
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Function::A => "Alarm / Störung",
            Function::B => "Betriebsmeldung",
            Function::R => "Rückmeldung",
            Function::S => "Schaltbefehl",
            Function::X => "Messwert",
            Function::Y => "Stellbefehl",
        }
    }
}

/// Signal type at the controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Channel {
    #[serde(rename = "DI")]
    Di,
    #[serde(rename = "DO")]
    Do,
    #[serde(rename = "AI")]
    Ai,
    #[serde(rename = "AO")]
    Ao,
    /// field bus (M-Bus, Modbus, BACnet …): cannot be checked against wiring
    #[serde(rename = "BUS")]
    Bus,
}

impl Channel {
    pub fn code(self) -> &'static str {
        match self {
            Channel::Di => "DI",
            Channel::Do => "DO",
            Channel::Ai => "AI",
            Channel::Ao => "AO",
            Channel::Bus => "BUS",
        }
    }
}

/// Parameter of an aggregate type (drive, control type, power …).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParamDef {
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// allowed values; empty = free input
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
}

/// "Only if parameter `param` is one of `equals`."
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    pub param: String,
    pub equals: Vec<String>,
}

/// A data point every aggregate of this type has (target state).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DatapointTemplate {
    pub function: Function,
    pub channel: Channel,
    pub text: String,
    /// required points are reported when not wired; optional ones are only offered
    #[serde(default)]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Condition>,
    /// what the point is (`run`, `fault`): a device profile gives the value of the same key when the aggregate is on a bus
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    /// signal of the field device (`Pt1000`, `0-10V`); empty: the article says it
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signal: String,
}

/// How the aggregate looks in the electrical schema.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Electrical {
    /// company macro (`Makros/<name>.ewd`) placed in the column
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company_macro: Option<String>,
    /// built-in package of the editor (`kxsdk::api::wiring::kits`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kit: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AggregateType {
    #[serde(flatten)]
    pub meta: Meta,
    /// AKS code, two capital letters (`PU`)
    pub code: String,
    pub name: String,
    /// trades: `H`, `L`, `K`, `S` …
    #[serde(default)]
    pub trades: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub category: String,
    /// library symbol id in the principle schematic (`KTY001`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub electrical: Option<Electrical>,
    #[serde(default)]
    pub params: Vec<ParamDef>,
    #[serde(default)]
    pub datapoints: Vec<DatapointTemplate>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// A product is an article of the company: an aggregate (pump, valve with its aggregate type) or an electrical article
/// (contactor, terminal, without aggregate type). The catalog is the company's article master: price, supplier and remark
/// live here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Product {
    #[serde(flatten)]
    pub meta: Meta,
    #[serde(default)]
    pub maker: String,
    /// type designation of the maker
    pub typ: String,
    /// id of the aggregate type this product belongs to; empty for electrical articles
    #[serde(default)]
    pub aggregate_type: String,
    /// designation (`Leistungsschütz 3P 9 A`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// article group of the symbols the article fits (`K3L-10`), as EWF's article data name it
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// date of the price list the price comes from (`2026-12-05`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub price_date: String,
    /// remark of the company
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub article_no: String,
    /// Order number assigned by the manufacturer, independent of company and supplier.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub order_number: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gtin: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub supplier: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub etim: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub datasheet: String,
    /// technical data by parameter key (`power_kw` → `0,25`)
    #[serde(default)]
    pub data: BTreeMap<String, String>,
    /// how the article is connected (signal, supply, terminals, electrical symbol)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<Connection>,
    /// id of the device profile of a device that sits on a bus; empty: none
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub profile: String,
    /// the ETIM features of the manufacturer data (BMEcat), as they came
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<EtimFeature>,
    /// type data when the article is a cable
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<CableData>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<crate::equipment::evidence::Record>,
}

/// Type data of a cable article: what every cable of this article has, so it is not typed per cable.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CableData {
    pub cores: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cross_section_mm2: Option<f64>,
    #[serde(default)]
    pub shielded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outer_diameter_mm: Option<f64>,
    /// IEC 60757 colour code of each core in order (`GNYE`, `BU` …), empty for a numbered core; no entries: as the
    /// designation gives them
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub core_colors: Vec<String>,
    #[serde(default)]
    pub origin: crate::device_type::Origin,
}

/// One ETIM feature of an article: `EF000123`, its value (a number, a text or a value code `EV…`)
/// and the unit the manufacturer gave.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EtimFeature {
    pub id: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
}

/// The signal kinds the product form offers until a company sets its own list (free text is allowed as well).
pub const SIGNALS: [&str; 9] = ["0–10 V", "2–10 V", "4–20 mA", "Pt1000", "Ni1000", "NTC", "Kontakt", "Bus", "230 V"];

/// One terminal of an article: the label on the device and what it carries.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Terminal {
    /// label on the device (`1`, `L`, `Y`)
    pub name: String,
    /// what it carries (`+24 V`, `Signal`), may be empty
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub function: String,
}

/// The connection picture of an article (plan C2): what a device of this article needs and how it
/// is wired. Terminals are in the order of the pins of the electrical symbol.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    /// signal kind (`Pt1000`, `0–10 V`), see [`SIGNALS`]
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signal: String,
    /// supply (`24 V AC/DC`), empty for passive devices
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub supply: String,
    /// power in VA
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub va: Option<f64>,
    /// measuring range (`-50…150 °C`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub range: String,
    /// electrical symbol of the company library or EWF (`ETR016`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub symbol: String,
    #[serde(default)]
    pub terminals: Vec<Terminal>,
}

impl Connection {
    /// `1:+24 V, 2:GND, 3:Signal` → terminals. A part without a colon is a name only.
    pub fn parse_terminals(text: &str) -> Vec<Terminal> {
        text.split([',', ';'])
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .map(|p| match p.split_once(':') {
                Some((n, f)) => Terminal { name: n.trim().to_string(), function: f.trim().to_string() },
                None => Terminal { name: p.to_string(), function: String::new() },
            })
            .collect()
    }

    /// The terminals as the editor shows them (`1:+24 V, 2:GND`).
    pub fn terminals_text(&self) -> String {
        self.terminals.iter().map(|t| if t.function.is_empty() { t.name.clone() } else { format!("{}:{}", t.name, t.function) }).collect::<Vec<_>>().join(", ")
    }

    /// Nothing filled in.
    pub fn is_empty(&self) -> bool {
        *self == Connection::default()
    }
}

/// Metadata shared by catalog entries.
pub trait Entry {
    fn meta(&self) -> &Meta;
    fn meta_mut(&mut self) -> &mut Meta;
}

impl Entry for AggregateType {
    fn meta(&self) -> &Meta {
        &self.meta
    }
    fn meta_mut(&mut self) -> &mut Meta {
        &mut self.meta
    }
}

impl Entry for Product {
    fn meta(&self) -> &Meta {
        &self.meta
    }
    fn meta_mut(&mut self) -> &mut Meta {
        &mut self.meta
    }
}

/// A data point of one aggregate, numbered per function (`S01`, `A01`, `A02` …).
#[derive(Clone, Debug, PartialEq)]
pub struct ExpectedPoint<'a> {
    pub code: String,
    pub template: &'a DatapointTemplate,
}

impl AggregateType {
    /// Parameter value: given one, else the default, else empty.
    pub fn param_value(&self, key: &str, given: &BTreeMap<String, String>) -> String {
        given.get(key).cloned().or_else(|| self.params.iter().find(|p| p.key == key).and_then(|p| p.default.clone())).unwrap_or_default()
    }

    /// Target data points for the given parameters, in catalog order, numbered per function.
    pub fn expected_points(&self, given: &BTreeMap<String, String>) -> Vec<ExpectedPoint<'_>> {
        let mut count: BTreeMap<Function, u32> = BTreeMap::new();
        let mut out = Vec::new();
        for t in &self.datapoints {
            if let Some(c) = &t.when {
                let v = self.param_value(&c.param, given);
                if !c.equals.contains(&v) {
                    continue;
                }
            }
            let n = count.entry(t.function).or_default();
            *n += 1;
            out.push(ExpectedPoint { code: format!("{}{:02}", t.function.letter(), n), template: t });
        }
        out
    }
}

const MAX_ID_LEN: usize = 64;

/// Leave room for the suffix before checking a proposed id against existing entries.
pub fn available_id(base: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut suffix = String::new();
    let mut next = 2;
    loop {
        let end = base.floor_char_boundary((MAX_ID_LEN - suffix.len()).min(base.len()));
        let id = format!("{}{suffix}", base[..end].trim_end_matches('-'));
        if !taken(&id) {
            return id;
        }
        suffix = format!("-{next}");
        next += 1;
    }
}

/// Whether `id` is usable as entry id and file name.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_ID_LEN && !id.starts_with('.') && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
}
