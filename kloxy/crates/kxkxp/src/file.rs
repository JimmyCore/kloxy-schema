//! The files of a kloxy schematic as types, one type per kind of line.
//!
//! A schematic is a folder `<name>.kxs`:
//! - `project.json`: format, version, name, the next ids and the sheets in the order of the book
//! - `devices.jsonl`, `cables.jsonl`, `placements.jsonl`, `potentials.jsonl`, `symbols.jsonl`, `forms.jsonl`: one
//!   object per line, sorted by id (symbols and forms by name)
//! - `plant.json` (only when there is one): the plant model, the aggregates and the records of the principle diagram
//! - `objects.kxp` (only when there is one): project articles and data points of a schematic without a project, as a
//!   project file
//! - `sheets/<number>.jsonl`: the head of the sheet in the first line, then one element per line, sorted by id
//!
//! Keys are English and carry their unit (`width_pt`, `cross_section_mm2`). Points are `[x, y]` in pt, y up. Colours
//! are `#rrggbb`. Every value that may be estimated carries its origin.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type P = [f64; 2];
pub type Rect = [f64; 4];

/// The value of `format` in `project.json`.
pub const FORMAT: &str = "kloxy";
/// The version this crate writes; older versions are read and brought up to it.
pub const VERSION: u32 = 4;

/// `project.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectFile {
    /// always `kloxy`
    pub format: String,
    pub version: u32,
    pub name: String,
    /// the id the next new sheet gets; ids are never given again
    pub next_sheet: u32,
    pub next_placement: i64,
    /// the id the next device or cable gets; both take their ids from this one counter
    pub next_device: i64,
    pub next_potential: u32,
    /// the sheets in the order of the book
    pub sheets: Vec<SheetEntry>,
    /// how device tags are typed and shown
    #[serde(default, skip_serializing_if = "TagRule::is_default")]
    pub tag_rule: TagRule,
    /// tagging by path: the tag of a device follows from sheet, tag letter and path; none = never set up, tags stay as given
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_tags: Option<PathTags>,
    /// the three project texts the forms show (project name, its second and third line)
    #[serde(default, skip_serializing_if = "no_texts")]
    pub texts: [String; 3],
    /// what the project calls its plants and places
    #[serde(default, skip_serializing_if = "Levels::is_empty")]
    pub levels: Levels,
    /// the letter profile the tags follow (`din40719`, `81346-2009`); empty = DIN 40719
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag_profile: String,
    /// what the project says besides its three texts (customer, author …), each held in the project or written into a
    /// free field of the forms; none = the project has not set any yet
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attributes: Option<Vec<AttributeRec>>,
    /// the project values the schematic last received from the project file it belongs to, to tell its own changes from
    /// the project's; none = it never received any
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub received: Option<ReceivedRec>,
    /// the logo the logo places of the forms show; none = they show none
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<LogoRec>,
    /// what the project keeps of its PLC besides the drawing and the seats: names, bus addresses, jumpers and settings
    /// of stations and cards, signal and field device of channels, the controllers of the I/O list; none = nothing
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plc: Option<kxmodel::PlcRecord>,
    /// what the generator drew and where every part came from, so that a later generation can tell its own work from the
    /// planner's; none = nothing was generated
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated: Option<GeneratedRec>,
    /// the sheets a list was written on (`devices`, `io`, `parts`: the key of the list), in order of the list
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub tables: std::collections::BTreeMap<String, Vec<u32>>,
    /// the cabinet views (rails, ducts and the device list of each place) and the sizes of the device types they use;
    /// none = no cabinet view
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cabinets: Option<kxmodel::Cabinets>,
    /// what an EWF project keeps in the header of its main file; none while the project has no header to take it from
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<ProjectHeader>,
    /// the values of the project's own settings, by key (the layer between the company's settings and the sheet)
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub settings: std::collections::BTreeMap<String, serde_json::Value>,
}

/// What the generator drew, part by part.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GeneratedRec {
    /// Content fingerprints of explicitly released plants, indexed by stable plant id.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub released: std::collections::BTreeMap<String, String>,
    /// Cabinet and bus overview pages with the elements owned by the generator.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<GeneratedPart>,
    pub parts: Vec<GeneratedPart>,
    /// the sheets the generator made (their ids), so that a new generation numbers them the same way
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sheets: Vec<u32>,
}

/// One part of a typical the generator drew: the aggregate it was for, the typical with its version, the part, and the
/// elements it made on the sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GeneratedPart {
    /// Retain ownership after the aggregate has been removed from the model.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub plant: String,
    /// Last generated choices, for merging changes to articles independently of layout.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub equipment: BTreeMap<String, String>,
    /// the aggregate as the project names it (`aggregate:12`)
    pub aggregate: String,
    pub typical: String,
    pub version: u32,
    pub part: String,
    /// the sheet it is on
    pub sheet: u32,
    /// the elements of the part, in drawing order
    pub elements: Vec<u32>,
    /// fingerprint of what the generator wanted to draw (typical version, texts, article, place)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub script: String,
    /// fingerprint of what the part looked like when it was drawn
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub drawn: String,
}

/// The logo of the project. Bytes are written one character per byte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum LogoRec {
    /// lines of text, centred in the logo place
    Text {
        lines: Vec<String>,
        size_pt: f64,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        bold: bool,
    },
    /// a PNG file, fitted into the logo place
    Picture { png: String },
    /// a drawing stream as EWF draws logos (its `Ext` record)
    Drawing { ewf: String },
}

impl LogoRec {
    /// Bytes as the file keeps them.
    pub fn text_of(bytes: &[u8]) -> String {
        bytes.iter().map(|b| *b as char).collect()
    }

    /// The bytes of a kept string.
    pub fn bytes_of(text: &str) -> Vec<u8> {
        text.chars().map(|c| c as u32 as u8).collect()
    }
}

/// One attribute of the project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AttributeRec {
    pub label: String,
    pub value: String,
    /// the free field of the forms that shows the value; none = the value stays in the project
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<FieldRec>,
}

/// What a schematic received from its project: the state of the project and the values it showed then.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReceivedRec {
    /// the state of the project the values came from
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stamp: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<ReceivedValue>,
}

/// One value of the project a schematic received.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReceivedValue {
    pub fact: ReceivedFact,
    pub value: String,
}

/// What a received value is a value of; the string is the label of the attribute or the code of the plant or place.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReceivedFact {
    Attribute(String),
    PlantName(String),
    PlantFunction(String),
    PlaceWithin(String),
}

/// A free field of the forms: its place (x, y, width, height) and the label next to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FieldRec {
    pub rect: [f64; 4],
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
}

fn no_texts(t: &[String; 3]) -> bool {
    t.iter().all(String::is_empty)
}

/// How a device tag typed by the user is read and how it is shown on the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TagRule {
    /// shown with a leading `-` (`-K1`)
    pub prefix: bool,
    /// typed lower case becomes upper case
    pub upper: bool,
}

impl Default for TagRule {
    fn default() -> TagRule {
        TagRule { prefix: true, upper: true }
    }
}

impl TagRule {
    fn is_default(&self) -> bool {
        *self == TagRule::default()
    }
}

/// The settings of the project that an EWF project keeps in the header of its main file: the standard it follows, the kind
/// of numbering of the tags, the highest sheet number and the view options.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectHeader {
    /// the standard the project follows, as the title block shows it (`DIN 40719-2`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub norm: String,
    /// the numbering kind of the tags and what goes with it (`knn_pre_upr_din`); the first part is the path rule when this
    /// project has one
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag_format: String,
    /// the highest sheet number; 0 = not set
    #[serde(default, skip_serializing_if = "no_pages")]
    pub max_pages: u32,
    /// the view options that are on (`snap`, `grid` …)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// what the view hides
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hide: String,
}

fn no_pages(n: &u32) -> bool {
    *n == 0
}

/// How tagging by path names the devices.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PathTags {
    /// the rule is switched off: the tags stay as given, the pattern, the options and the fixed tags are kept for when it
    /// is switched on again
    #[serde(default, skip_serializing_if = "is_false")]
    pub off: bool,
    /// `{blatt}`, `{bk}` (tag letter) and `{pfad}`; empty = `{blatt}{bk}{pfad}` (`101M2`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pattern: String,
    /// every index anew in reading order (otherwise fitting tags like `714W4.2` stay)
    #[serde(default, skip_serializing_if = "is_false")]
    pub reorder: bool,
    /// terminals standing apart in another path become a strip of their own
    #[serde(default, skip_serializing_if = "is_false")]
    pub split_strips: bool,
    /// cables keep running numbers (otherwise by path like devices)
    #[serde(default, skip_serializing_if = "is_false")]
    pub running_cables: bool,
    /// devices whose tag was given by hand: the rule leaves them
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixed: Vec<i64>,
}

impl PathTags {
    /// The options of the rule.
    pub fn options(&self) -> kxmodel::pathtags::PathTagOptions {
        kxmodel::pathtags::PathTagOptions { pattern: self.pattern.clone(), reorder: self.reorder, split_strips: self.split_strips, cables: !self.running_cables }
    }

    /// The devices the rule leaves.
    pub fn fixed(&self) -> std::collections::HashSet<kxmodel::DeviceId> {
        self.fixed.iter().map(|d| kxmodel::DeviceId::from_i64(*d)).collect()
    }
}

/// The names a designation shows above the tag (`==function =plant ++parent +place`), by the code of the plant or place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Levels {
    /// name of a plant
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub plant_names: BTreeMap<String, String>,
    /// the function a plant belongs to (`==function`)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub plant_functions: BTreeMap<String, String>,
    /// the place a place belongs to (`++parent`)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub place_parents: BTreeMap<String, String>,
}

impl Levels {
    pub fn is_empty(&self) -> bool {
        *self == Levels::default()
    }
}

/// A sheet in the book: its id stays, its number is what it is called and names its file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SheetEntry {
    pub id: u32,
    pub number: i64,
}

/// Where a value comes from, from the strongest claim to the weakest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// set by the user or a tool
    #[default]
    Set,
    /// read as stored in the file it was converted from
    Stored,
    /// followed from a fixed rule of the format it was converted from
    Rule,
    /// estimated; may be wrong
    Estimated,
}

/// A value with its origin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Known<T> {
    pub value: T,
    pub origin: Origin,
}

/// `devices.jsonl`: a device is a tag with all its placements.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeviceRec {
    pub id: i64,
    /// tag without prefix, plant and place (`101Q1`)
    pub tag: String,
    pub class: Class,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub plant: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
    /// what the project keeps of the device besides its tag
    #[serde(default, skip_serializing_if = "DeviceAttrs::is_empty")]
    pub attrs: DeviceAttrs,
}

/// What the project keeps of a device besides its tag and its placements: set by hand, not drawn on a sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeviceAttrs {
    /// supplied by others: checked for what is drawn, not ordered
    #[serde(default, skip_serializing_if = "is_false")]
    pub foreign: bool,
    /// options of its device type, by option key
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// add-ons mounted on it, by device type id, in the order they were mounted
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addons: Vec<String>,
    /// the carrier it is plugged into and the slot there
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<SeatRec>,
}

impl DeviceAttrs {
    fn is_empty(&self) -> bool {
        *self == DeviceAttrs::default()
    }
}

/// The slot of a carrier device a card is plugged into.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeatRec {
    pub carrier: i64,
    pub slot: String,
}

/// What a device is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    Terminal,
    Cable,
    Protection,
    Coil,
    Switch,
    Motor,
    Sensor,
    Actuator,
    Heater,
    PlcChannel,
    PlcModule,
    Break,
    Equipment,
    Other,
}

/// Role of a placement in its device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Main,
    Part,
    Linked,
    LinkedPart,
    Other,
}

/// `placements.jsonl`: a placement of a device on a sheet, as the project knows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlacementRec {
    pub id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<i64>,
    /// id of the sheet; 0 when it lies on none
    pub sheet: u32,
    /// sheet and path as printed (`101.3`); the store keeps it when the placement moves
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub location: String,
    pub class: Class,
    pub role: Role,
    /// letter of the kind (`K`, `M`, `X`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub letter: String,
    /// name of the symbol (`symbols.jsonl`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub symbol: String,
    /// title of the symbol
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub article: String,
    /// pin names in the order of the symbol
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<String>,
    /// main symbol of a part symbol, target of a reference
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<i64>,
    /// counterpart of a sheet reference
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partner: Option<i64>,
    /// card of a PLC channel row
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<i64>,
    /// slots for part symbols (contact mirror, channels)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<Slot>,
    /// free texts of the symbol by number
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<NumberedText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<Known<TerminalKind>>,
    /// the cable a cable symbol shows; cores find it through their main symbol
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<ChannelRec>,
}

/// A slot for a part symbol and the placement that takes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NumberedText {
    pub number: u8,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TerminalKind {
    Through,
    Disconnect,
    Fuse,
    Pe,
    N,
}

/// `cables.jsonl`: a cable is a tag with its type data and all its placements; it may have none.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CableRec {
    pub id: i64,
    /// tag without prefix, plant and place (`W1`)
    pub tag: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub plant: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub article: Option<Known<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<Known<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cores: Option<Known<u32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cross_section_mm2: Option<Known<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shielded: Option<Known<bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Known<CableEnd>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Known<CableEnd>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_m: Option<Known<f64>>,
    /// how it is laid (`Kabeltrasse`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laying: Option<Known<String>>,
    /// what it is for (`Speisung`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<Known<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outer_diameter_mm: Option<Known<f64>>,
    /// what was set at single cores; the others follow from the type of the cable
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub core_list: Vec<CoreRec>,
}

/// A core of a cable: its number and what was set at it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CoreRec {
    /// number of the core in the cable (`1`)
    pub name: String,
    /// IEC 60757 code (`BU`, `GNYE`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Known<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cross_section_mm2: Option<Known<f64>>,
    /// `phase`, `neutral`, `pe`, `signal`, `spare`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Known<String>>,
}

/// Where a cable starts or ends: `{"device": 7}` or `{"place": "UV1"}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum CableEnd {
    Device(i64),
    Place(String),
}

/// Attributes of a PLC channel. Class and signal by their codes (`DI`, `AI`; `4-20mA`, `Pt1000`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChannelRec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<Known<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<Known<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<Known<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PotentialKind {
    L1,
    L2,
    L3,
    N,
    Pe,
    Pen,
    DcPlus,
    DcZero,
    Other,
}

/// `potentials.jsonl`: a potential, set once at its source (a wire piece names it) and carried through the net.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PotentialRec {
    pub id: u32,
    pub name: Known<String>,
    pub kind: Known<PotentialKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volts: Option<Known<f64>>,
}

/// `symbols.jsonl`: the definition of a symbol the project uses, so the project reads without libraries.
///
/// Before version 2 the row held an EWF symbol file (`format` `ewf`, `body`); such a row is read as it is and turned into a
/// definition when the project is opened ([`crate::upgrade`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SymbolRec {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<kxmodel::symbol::SymbolDefinition>,
    /// version 1: the format of `body`; `ewf`: an EWF symbol file, one character per byte
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub format: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
}

/// `forms.jsonl`: the drawing of a form (frame, title block, fields empty), kept once for all sheets drawn on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FormRec {
    pub name: String,
    /// the format of `body`; `ewf`: an EWF sheet with only the form, one character per byte
    pub format: String,
    pub body: String,
    /// where lists go on this form, when the company set them; none = the area made from the drawing is used
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub list_areas: Vec<kxmodel::form::layout::ListArea>,
}

impl FormRec {
    /// Keeps `self` in `forms` once: the name of the kept form with the same drawing, else `self` is added, numbered
    /// on when its name is taken.
    pub fn keep(self, forms: &mut Vec<FormRec>) -> String {
        if let Some(f) = forms.iter().find(|f| f.format == self.format && f.body == self.body) {
            return f.name.clone();
        }
        let taken = |n: &str| forms.iter().any(|f| f.name == n);
        let name = if taken(&self.name) { (2..).map(|i| format!("{} {i}", self.name)).find(|n| !taken(n)).expect("a free name") } else { self.name.clone() };
        forms.push(FormRec { name: name.clone(), ..self });
        name
    }

    /// The definition as a form reader takes it; `None` for a format no reader knows.
    pub fn definition(&self) -> Option<kxmodel::edit::FormDef> {
        let body = self.body.chars().map(|c| c as u32 as u8).collect();
        (self.format == "ewf").then(|| kxmodel::edit::FormDef { name: self.name.clone(), body: kxmodel::edit::SymbolBody::Ewf(body) })
    }
}

impl SymbolRec {
    /// A row that keeps `definition`.
    pub fn of(name: &str, library: Option<String>, definition: kxmodel::symbol::SymbolDefinition) -> SymbolRec {
        SymbolRec { name: name.to_string(), library, definition: Some(definition), format: String::new(), body: String::new() }
    }

    /// A row that keeps an EWF symbol file as it is (for a symbol the model has no definition for).
    pub fn ewf(name: &str, library: Option<String>, bytes: &[u8]) -> SymbolRec {
        SymbolRec { name: name.to_string(), library, definition: None, format: "ewf".into(), body: bytes.iter().map(|b| *b as char).collect() }
    }

    /// The EWF symbol file of a version 1 row.
    pub fn ewf_bytes(&self) -> Option<Vec<u8>> {
        (self.format == "ewf").then(|| self.body.chars().map(|c| c as u32 as u8).collect())
    }

    /// The definition as operations take it; `None` for a format no reader knows.
    pub fn definition(&self) -> Option<kxmodel::edit::SymbolDef> {
        let body = match (&self.definition, self.ewf_bytes()) {
            (Some(d), _) => kxmodel::edit::SymbolBody::Own(std::sync::Arc::new(d.clone())),
            (None, Some(bytes)) => kxmodel::edit::SymbolBody::Ewf(bytes),
            _ => return None,
        };
        Some(kxmodel::edit::SymbolDef { name: self.name.clone(), library: self.library.clone(), body })
    }
}

/// What a sheet is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SheetKind {
    Electrical,
    Principle,
    List,
}

/// Paper, drawing frame, paths, zero point and grid of a sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Header {
    /// number as printed
    pub number: String,
    /// paper format (`A3`)
    pub format: String,
    /// x, y, width, height
    pub paper: Rect,
    /// x, y, width, height
    pub frame: Rect,
    /// x0, y0, dx, dy of the path grid
    pub paths: Rect,
    pub zero: P,
    pub grid_pt: f64,
}

/// Distances below the terminal line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bands {
    pub cable_pt: f64,
    pub device_pt: f64,
}

/// First line of a sheet file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SheetHead {
    pub id: u32,
    pub number: i64,
    /// the id the next new element gets; ids of deleted elements are never given again
    pub next_id: u32,
    pub header: Header,
    pub kind: Known<SheetKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal_line_pt: Option<Known<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bands: Option<Known<Bands>>,
    /// how wires were told apart from drawn lines
    pub wire_origin: Origin,
    /// plant (`=`) and place (`+`) of the sheet: a tag without its own shows them only where they differ from these
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub plant: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
    /// title of the sheet as the book lists it
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// revision index (`-` before the first revision)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub index: String,
    /// day the sheet was made, `yyyy-mm-dd`
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub created: String,
    /// the form the sheet is drawn on (`forms.jsonl`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    /// all elements in drawing order, the first at the bottom
    pub order: Vec<u32>,
}

/// How a line, a wire or an outline is drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    pub width_pt: f64,
    pub color: String,
    /// dash and gap in pt, alternating; empty for solid
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dash_pt: Vec<f64>,
}

/// What an area is filled with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Fill {
    None,
    /// the colour of the paper
    Paper,
    /// `#rrggbb`
    Color(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Left,
    Center,
    Right,
}

/// How a text is drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextLook {
    pub size_pt: f64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub font: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
    /// counter-clockwise
    #[serde(default, skip_serializing_if = "is_nought")]
    pub turn_deg: f64,
    /// 1 for single
    #[serde(default = "single", skip_serializing_if = "is_single")]
    pub line_spacing: f64,
    /// as a fraction of the size
    #[serde(default, skip_serializing_if = "is_nought")]
    pub char_spacing: f64,
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_nought(v: &f64) -> bool {
    *v == 0.0
}

fn single() -> f64 {
    1.0
}

fn is_single(v: &f64) -> bool {
    *v == 1.0
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

/// A drawn figure; `a` and `b` are opposite corners of its box.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "figure", rename_all = "snake_case", deny_unknown_fields)]
pub enum Figure {
    Rect {
        a: P,
        b: P,
    },
    RoundRect {
        a: P,
        b: P,
    },
    Oval {
        a: P,
        b: P,
    },
    /// quarter circle
    Arc {
        from: P,
        to: P,
    },
    Polygon {
        points: Vec<P>,
    },
    Arrow {
        from: P,
        to: P,
    },
}

/// Attributes of a conductor, on its first wire piece.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConductorRec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cross_section_mm2: Option<Known<f64>>,
    /// IEC 60757 code (`BU`, `GNYE`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Known<String>>,
    /// the cable core that carries the conductor
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core: Option<Known<CoreRefRec>>,
}

/// A core of a cable of the register: the id of the cable and the name of the core.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CoreRefRec {
    pub cable: i64,
    pub core: String,
}

/// One element of a sheet, a line of the sheet file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Item {
    /// a piece of a conductor
    Wire {
        id: u32,
        a: P,
        b: P,
        stroke: Stroke,
        /// the potential this piece carries from its source (`potentials.jsonl`)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        potential: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        conductor: Option<ConductorRec>,
        /// locked by the user (`Edit::SetLock`)
        #[serde(default, skip_serializing_if = "is_false")]
        user_lock: bool,
    },
    /// a drawn line, no conductor
    Line {
        id: u32,
        a: P,
        b: P,
        stroke: Stroke,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outline: Option<Rect>,
        /// locked by the user (`Edit::SetLock`)
        #[serde(default, skip_serializing_if = "is_false")]
        user_lock: bool,
    },
    Junction {
        id: u32,
        at: P,
        /// locked by the user (`Edit::SetLock`)
        #[serde(default, skip_serializing_if = "is_false")]
        user_lock: bool,
    },
    /// a free text, `at` the corner of its frame
    Text {
        id: u32,
        at: P,
        text: String,
        look: TextLook,
        /// the box the text is set in
        #[serde(default, skip_serializing_if = "Option::is_none")]
        area: Option<Rect>,
        /// placement the text belongs to (a label in the principle diagram)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placement: Option<i64>,
        /// locked by the user (`Edit::SetLock`)
        #[serde(default, skip_serializing_if = "is_false")]
        user_lock: bool,
    },
    Shape {
        id: u32,
        figure: Figure,
        stroke: Stroke,
        fill: Fill,
        /// the colour the area is filled with when it is filled, kept while it is not
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill_color: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outline: Option<Rect>,
        /// locked by the user (`Edit::SetLock`)
        #[serde(default, skip_serializing_if = "is_false")]
        user_lock: bool,
    },
    /// a placed symbol that is no device: a drawing from the library without tag, pins or register entry
    Graphic {
        id: u32,
        /// name of the symbol (`symbols.jsonl`)
        symbol: String,
        /// insertion point
        at: P,
        /// quarter turns counter-clockwise from the symbol as defined, after mirroring left and right
        #[serde(default, skip_serializing_if = "is_zero")]
        turn: u8,
        /// the symbol mirrored left and right before it is turned
        #[serde(default, skip_serializing_if = "is_false")]
        mirror: bool,
        /// outline of the drawing as it stands
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame: Option<Rect>,
        /// locked by the user (`Edit::SetLock`)
        #[serde(default, skip_serializing_if = "is_false")]
        user_lock: bool,
    },
    /// a placed symbol with its parts
    Device(Device),
    /// a text of a device outside its group
    DeviceText {
        id: u32,
        field: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<P>,
        look: TextLook,
        /// the box the text is set in
        #[serde(default, skip_serializing_if = "Option::is_none")]
        area: Option<Rect>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placement: Option<i64>,
        /// locked by the user (`Edit::SetLock`)
        #[serde(default, skip_serializing_if = "is_false")]
        user_lock: bool,
    },
    /// a part of the form (frame, title block). Without `part` it belongs to the sheet itself: a field or logo of a
    /// form being edited, free like the other parts and drawn from `outline` and `look`.
    Form {
        id: u32,
        form: FormKind,
        /// its object in the form of the sheet, by position
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outline: Option<Rect>,
        /// how a field of a form being edited sets its text
        #[serde(default, skip_serializing_if = "Option::is_none")]
        look: Option<TextLook>,
    },
    /// a list or work field
    Table {
        id: u32,
        table: TableKind,
        first: usize,
        rows: usize,
        filled: usize,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        place: String,
        /// locked with the form
        #[serde(default, skip_serializing_if = "is_false")]
        locked: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outline: Option<Rect>,
    },
    /// anything the converter met that has no type yet; kept so the drawing order stays whole
    Other { id: u32 },
}

impl Item {
    /// The symbol a device or a graphic is drawn from.
    pub fn symbol_name(&self) -> Option<&str> {
        match self {
            Item::Device(d) => Some(&d.symbol),
            Item::Graphic { symbol, .. } => Some(symbol),
            _ => None,
        }
    }

    pub fn id(&self) -> u32 {
        match self {
            Item::Wire { id, .. }
            | Item::Line { id, .. }
            | Item::Junction { id, .. }
            | Item::Text { id, .. }
            | Item::Shape { id, .. }
            | Item::Graphic { id, .. }
            | Item::DeviceText { id, .. }
            | Item::Form { id, .. }
            | Item::Table { id, .. }
            | Item::Other { id } => *id,
            Item::Device(d) => d.id,
        }
    }
}

/// Kind of a form part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FormKind {
    /// data field with its key (project name, sheet number …)
    Field(String),
    Logo,
    Other,
}

/// Kind of a list or work field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TableKind {
    Pages,
    Parts,
    Terminals,
    Cables,
    Cabinet,
    OtherList,
    /// cabinet view of a place
    Work,
}

/// A placed symbol: one group of parts on the sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Device {
    /// the first of its parts
    pub id: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<i64>,
    /// name of the symbol (`symbols.jsonl`); empty when there is none
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub symbol: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub article: String,
    pub class: Class,
    pub role: Role,
    /// the symbols that make up one device together (`Kle_X`); empty when none
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub family: String,
    /// insertion point
    pub at: P,
    /// quarter turns counter-clockwise from the symbol as defined, after mirroring left and right
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turn: u8,
    /// the symbol mirrored left and right before it is turned
    #[serde(default, skip_serializing_if = "is_false")]
    pub mirror: bool,
    /// outline of all parts
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<Rect>,
    /// outline of the symbol drawing
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<Rect>,
    /// locked with the form (e.g. the channel rows of a PLC card)
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// locked by the user (`Edit::SetLock`), all parts together
    #[serde(default, skip_serializing_if = "is_false")]
    pub user_lock: bool,
    /// all parts in drawing order
    pub parts: Vec<Part>,
}

/// A part of a placed symbol. `outline` is its box on the sheet, where it has one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "part", rename_all = "snake_case", deny_unknown_fields)]
pub enum Part {
    /// start or end of the group
    Frame {
        id: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outline: Option<Rect>,
    },
    /// the symbol drawing
    Symbol {
        id: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outline: Option<Rect>,
    },
    /// a text of the device (`tag`, `type`, `desc`, `text1` …, `other:<name>`)
    Text {
        id: u32,
        field: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<P>,
        look: TextLook,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outline: Option<Rect>,
    },
    /// a pin with the text that names it
    Pin {
        id: u32,
        name: String,
        at: P,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<PinLabel>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outline: Option<Rect>,
    },
    /// a point a wire ends on without ending open: the second side of a terminal (`side`), or a pass-through where
    /// the wire continues at the linked point behind the symbol
    Port {
        id: u32,
        at: P,
        #[serde(default, skip_serializing_if = "is_false")]
        side: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<PinLabel>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outline: Option<Rect>,
    },
    Other {
        id: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outline: Option<Rect>,
    },
}

impl Part {
    pub fn id(&self) -> u32 {
        match self {
            Part::Frame { id, .. } | Part::Symbol { id, .. } | Part::Text { id, .. } | Part::Pin { id, .. } | Part::Port { id, .. } | Part::Other { id, .. } => *id,
        }
    }

    pub fn outline(&self) -> Option<crate::file::Rect> {
        match self {
            Part::Frame { outline, .. } | Part::Symbol { outline, .. } | Part::Text { outline, .. } | Part::Pin { outline, .. } | Part::Port { outline, .. } | Part::Other { outline, .. } => *outline,
        }
    }
}

/// The text of a pin as drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PinLabel {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<P>,
    /// the box the text is set in; the outline of the part also covers its point
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Rect>,
    pub look: TextLook,
}

/// A sheet file: head and elements.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetFile {
    pub head: SheetHead,
    pub items: Vec<Item>,
}

/// The whole project as stored.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectData {
    pub project: ProjectFile,
    pub devices: Vec<DeviceRec>,
    pub cables: Vec<CableRec>,
    pub placements: Vec<PlacementRec>,
    pub potentials: Vec<PotentialRec>,
    pub symbols: Vec<SymbolRec>,
    pub forms: Vec<FormRec>,
    /// the aggregates of the plant and the records of the principle diagram (`plant.json`; a project without
    /// them has no file)
    pub plant: kxmodel::PlantModel,
    /// the runs of the check pipeline (`checks.json`; a project without runs has no file)
    pub checks: kxmodel::pipeline::CheckHistory,
    /// the project articles and data points of a schematic that belongs to no project, as the text of a project file
    /// (`objects.kxp`; empty: no file)
    pub objects: String,
}
