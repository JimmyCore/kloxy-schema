//! The company standard as data: text kinds, rule switches and target values.

use kxmodel::designation::Profile;
use kxmodel::Sheet;
use serde::{Deserialize, Serialize};

/// Text kinds of the devices the standard knows: (object kind, display name).
pub const TEXT_KINDS: [(&str, &str); 7] =
    [("sKen", "Kennzeichen (BMK)"), ("sTyp", "Typ"), ("sBez", "Bezeichnung"), ("sTx1", "Text 1 / AKS"), ("sOrt", "Ort"), ("sLge", "Lage / Verweis"), ("sAns", "Anschlüsse")];

pub fn text_kind_name(kind: &str) -> &'static str {
    TEXT_KINDS.iter().find(|k| k.0 == kind).map(|k| k.1).unwrap_or("Text")
}

/// Target values of a text kind. `None` = any.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextStyle {
    pub kind: String,
    pub size: Option<f64>,
    pub font: Option<String>,
    pub bold: Option<bool>,
}

/// One saved version of the standard: when, why, by whom and what changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    pub version: u32,
    pub date: String,
    pub note: String,
    /// the name of the person who maintains the standard; empty in a file of an older program
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
}

/// What a change of the standard touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    /// the value of a setting
    Value,
    /// the lock of a setting; `new` is `true` when it was fixed, `false` when freed
    Lock,
    /// a file of the standard (form, template, list definition, profile, pipeline); `key` is its path, `old` and `new` its fingerprint
    File,
}

/// One thing a version changed: what it was and what it became.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub key: String,
    pub kind: ChangeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Standard {
    pub version: u32,
    pub name: String,
    pub check_texts: bool,
    pub texts: Vec<TextStyle>,
    pub check_wires: bool,
    /// line width of the wires in pt (≥ 1, otherwise EWF does not count the line as a wire)
    pub wire_width: f64,
    pub check_grid: bool,
    /// grid of the device pins in pt
    pub grid: f64,
    pub check_terminals: bool,
    /// largest offset that still counts as "beside the line" (larger = a row of its own on purpose)
    pub terminal_tolerance: f64,
    /// number of a terminal placed between two of its strip: next free or intermediate (`4.1`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal_insert: Option<kxmodel::placing::TerminalInsert>,
    /// An older file locked the numbering rule with this switch; read into `locks` and never written.
    #[serde(skip_serializing)]
    pub terminal_insert_locked: bool,
    /// keys of the settings the company fixes for its projects
    pub locks: std::collections::BTreeSet<String>,
    /// values of the settings that have no field of their own, by key
    pub values: std::collections::BTreeMap<String, serde_json::Value>,
    /// field feeders: multi-core cables at a fixed distance below the terminal line, field devices below
    pub check_bands: bool,
    pub bands: crate::wiring::feeder::Bands,
    pub check_tags: bool,
    /// code letter profile (`Profile::id`)
    pub tag_profile: String,
    pub new_schematic_format: String,
    /// symbol style: swap old symbols for company symbols (only with the same pins)
    pub check_symbols: bool,
    pub symbol_map: Vec<crate::symbols::style::StyleMap>,
    /// role → symbol id where the company standard differs from the default ([`crate::symbols::roles`])
    pub symbol_roles: std::collections::BTreeMap<String, String>,
    /// role → size in percent a symbol of the role is placed at where the company draws it larger or smaller
    /// ([`kxmodel::scale`]); no entry: the size of the library
    pub symbol_scales: std::collections::BTreeMap<String, u32>,
    /// folder template for new projects (tab Blätter › Ordner)
    pub folders: Vec<String>,
    pub log: Vec<LogEntry>,
    /// fingerprints of the files that belong to the standard, by path in the company folder, as of the last version
    pub files: std::collections::BTreeMap<String, String>,
    /// page layout (height per device kind) for projects that have no circuit pages yet; read from a good schematic
    /// ([`super::learn`]). `None`: default.
    pub layout: Option<crate::standard::sheet_layout::Aufbau>,
}

impl Default for Standard {
    fn default() -> Self {
        Standard {
            version: 0,
            name: "Firmenstandard".into(),
            check_texts: true,
            texts: TEXT_KINDS.iter().map(|(k, _)| TextStyle { kind: k.to_string(), ..Default::default() }).collect(),
            check_wires: true,
            wire_width: 1.0,
            check_grid: true,
            grid: 10.0,
            check_terminals: true,
            terminal_tolerance: 20.0,
            terminal_insert: None,
            terminal_insert_locked: false,
            locks: Default::default(),
            values: Default::default(),
            check_bands: true,
            bands: Default::default(),
            check_tags: false,
            tag_profile: Profile::Din40719.id().into(),
            new_schematic_format: "kloxy".into(),
            check_symbols: true,
            symbol_map: Vec::new(),
            symbol_roles: Default::default(),
            symbol_scales: Default::default(),
            folders: crate::project::folders::DEFAULT_TREE.iter().map(|s| s.to_string()).collect(),
            log: Vec::new(),
            files: Default::default(),
            layout: None,
        }
    }
}

impl Standard {
    pub fn text(&self, kind: &str) -> Option<&TextStyle> {
        self.texts.iter().find(|t| t.kind == kind)
    }

    pub fn profile(&self) -> Profile {
        Profile::from_id(&self.tag_profile)
    }
}

/// Device texts of the page in drawing order, with their text kind as the standard names it (`sKen` …).
pub(super) fn texts_by_kind(m: &Sheet) -> Vec<(&kxmodel::DevText, String)> {
    let mut v: Vec<(&kxmodel::DevText, String)> = m.dev_texts().map(|t| (t, kxmodel::kindcode::field_kind(&t.field))).collect();
    v.sort_by_key(|t| t.0.id);
    v
}
