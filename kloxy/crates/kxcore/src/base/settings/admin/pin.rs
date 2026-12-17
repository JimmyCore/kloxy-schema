//! The version of the company standard a project follows, kept in the project itself.
//!
//! The project holds what the standard was when it took it over, so a change of the company folder reaches the project
//! only when its owner accepts it. The pin is one value of the project's own settings (`company.standard`) and takes part
//! in the undo steps of the project.

use super::super::cx::CompanyData;
use crate::workspace::Document;
use kxsdk::api::standard::company::CompanyProfile;
use kxsdk::api::standard::drawing::Standard;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The key in the project's own settings.
pub const KEY: &str = "company.standard";

/// The company standard as a project took it over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pin {
    pub version: u32,
    /// the day the project took it over
    pub date: String,
    /// the newest version the project looked at and chose not to follow; the offer rests until a newer one
    #[serde(default)]
    pub declined: u32,
    /// the standard without its log
    pub standard: Standard,
    pub profile: Option<CompanyProfile>,
    /// the fingerprints of the files that belong to the standard, as of that version
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

impl Pin {
    /// The company layer as it is in the folder now, to be followed.
    pub fn of(data: &CompanyData, files: BTreeMap<String, String>) -> Pin {
        let mut standard = data.standard.clone().unwrap_or_default();
        standard.log.clear();
        standard.files.clear();
        Pin { version: standard.version, date: kxmodel::form::today(), declined: 0, standard, profile: data.profile.clone(), files }
    }

    /// The pin as a value of the project's settings.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or_default()
    }
}

impl Document {
    /// The version of the company standard this project follows; `None` while it follows none and reads the folder.
    pub fn standard_pin(&self) -> Option<Pin> {
        self.project_setting(KEY).and_then(|v| serde_json::from_value(v).ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pin_keeps_the_standard_without_its_log_and_reads_back() {
        let mut s = Standard { version: 4, wire_width: 2.0, ..Default::default() };
        s.log.push(kxsdk::api::standard::drawing::LogEntry { version: 4, date: "2026-12-01".into(), note: "x".into(), author: String::new(), changes: vec![] });
        let data = CompanyData { dir: "x".into(), standard: Some(s), profile: None, error: None };
        let pin = Pin::of(&data, BTreeMap::new());
        assert_eq!((pin.version, pin.standard.wire_width, pin.standard.log.len()), (4, 2.0, 0));
        assert_eq!(serde_json::from_value::<Pin>(pin.to_json()).unwrap(), pin);
    }
}
