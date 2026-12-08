//! Daily sum and daily limit of AI costs, over all tasks and projects, in `%APPDATA%\SchemaGPTuftraege\heute.json`.
//! A day starts at local midnight; the caller passes the offset to UTC, this crate has no time zone of its own.

use serde::{Deserialize, Serialize};

pub const FILE: &str = "heute.json";

/// Kosten des laufenden Tages.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Ledger {
    /// Tage seit 1970 (Ortszeit)
    pub day: i64,
    /// Kosten in Dollar seit Mitternacht
    pub cost: f64,
    /// für heute angehobene Grenze („Weiter“ an der Tagesgrenze), 0 = die Einstellung gilt
    pub raised: f64,
    #[serde(skip)]
    pub loaded: bool,
    #[serde(skip)]
    pub dirty: bool,
    /// Versatz Ortszeit − UTC in Minuten
    #[serde(skip)]
    pub tz_min: i32,
}

/// Für die Oberfläche: Tagessumme und gültige Grenze (0 = keine).
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct DayInfo {
    pub cost: f64,
    pub limit: f64,
}

pub fn today(tz_min: i32) -> i64 {
    (crate::agents::now_secs() as i64 + tz_min as i64 * 60).div_euclid(86_400)
}
