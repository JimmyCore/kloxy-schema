//! Kennbuchstaben-Profile: which letters a device tag (BMK) starts with.
//!
//! EWF derives the letter of a tag from the symbol kind (`MKon_K` →
//! `K`, DIN 40719). Other profiles map the same devices to the letter codes
//! of IEC/EN 81346-2 (2009 and 2020). The table is a proposal from public
//! secondary sources (see docs/schema-aufbau-norm.md); the standards
//! themselves are not freely available. Check before binding use.
//!
//! The tag stays what EWF stores: `Ken txt` = letters + number.
//! Switching the profile renames those letters and renumbers per letter;
//! only do it when the schema is not edited in EWF any more (EWF
//! numbers by the letters it finds in the tag, so it keeps working, but this
//! is not tested there).

use super::xref::que_slots;
use super::Session;
use crate::project::{rec_index, split_tag};
use crate::raw::Record;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Profile {
    /// single letters like EWF (K, Q, F, M, H, S, B, X, W)
    #[default]
    Din40719,
    /// IEC/EN 81346-2:2009 two letters (QA, KF, FC, MA, PF, SF, BT, XD, WD)
    Iec81346_2009,
    /// IEC/EN 81346-2:2020 (as 2009, switches SJ)
    Iec81346_2020,
}

impl Profile {
    pub const ALL: [Profile; 3] = [Profile::Din40719, Profile::Iec81346_2009, Profile::Iec81346_2020];

    pub fn name(self) -> &'static str {
        match self {
            Profile::Din40719 => "DIN 40719 (Standard)",
            Profile::Iec81346_2009 => "IEC 81346-2:2009",
            Profile::Iec81346_2020 => "IEC 81346-2:2020",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Profile::Din40719 => "din40719",
            Profile::Iec81346_2009 => "81346-2009",
            Profile::Iec81346_2020 => "81346-2020",
        }
    }

    pub fn from_id(s: &str) -> Profile {
        Profile::ALL.into_iter().find(|p| p.id() == s).unwrap_or_default()
    }
}

/// Facts about a device that the letter depends on.
#[derive(Clone, Debug, Default)]
pub struct DeviceInfo {
    /// symbol kind, e.g. `MKon_K`
    pub kind: String,
    /// library name of the master symbol ("Temperaturschalter" …)
    pub name: String,
    /// contactor with main contacts (a 3-pole slot on the coil)
    pub power: bool,
}

/// Letter code of a device in a profile.
pub fn code_for(profile: Profile, d: &DeviceInfo) -> String {
    let letter = d.kind.rsplit('_').next().unwrap_or("").to_string();
    if profile == Profile::Din40719 {
        return letter;
    }
    let group = d.kind.get(1..4).unwrap_or("");
    let name = d.name.to_lowercase();
    let c: &str = match (group, letter.as_str()) {
        ("Kon", "K") if d.power => "QA",
        ("Kon", "K") => "KF",
        ("Kon", "Q") | ("Kon", "F") | ("Ger", "F") => "FC",
        ("Ger", "Q") => "QB",
        ("Ger", "M") => "MA",
        ("Ger", "Y") => "MB",
        ("Ger", "H") => "PF",
        ("Kon", "S") | ("Ger", "S") => {
            if profile == Profile::Iec81346_2020 {
                "SJ"
            } else {
                "SF"
            }
        }
        ("Ger", "B") | ("Kon", "B") => {
            if name.contains("temperatur") {
                "BT"
            } else if name.contains("druck") {
                "BP"
            } else if name.contains("niveau") || name.contains("füll") || name.contains("fuell") {
                "BL"
            } else if name.contains("strömung") || name.contains("durchfluss") || name.contains("stroemung") {
                "BF"
            } else {
                "BG"
            }
        }
        ("Ger", "E") => "EB",
        ("Kle", _) => "XD",
        ("Kab", _) => "WD",
        _ => return letter,
    };
    c.to_string()
}

/// One mismatch.
#[derive(Clone, Debug, PartialEq)]
pub struct DesignationIssue {
    pub ken: i64,
    pub tag: String,
    pub expected: String,
    pub page: i64,
    pub sym: kxmodel::PlacementId,
}

impl Session {
    /// Devices (by Ken) with their kind facts, taken from the master symbols.
    fn device_infos(&self) -> BTreeMap<i64, (DeviceInfo, i64)> {
        let mut out: BTreeMap<i64, (DeviceInfo, i64)> = BTreeMap::new();
        let Some(p) = self.project() else { return out };
        for s in p.symbols() {
            let kind = s.get_str("kind").unwrap_or_default().trim().to_string();
            if !kind.starts_with('M') || kind.contains("Abb") || kind.contains("Com") {
                continue;
            }
            let Some(k) = s.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) else { continue };
            let power = que_slots(s).iter().any(|(slot, _)| slot.starts_with("L1") || slot.starts_with("L2") || slot.starts_with("L3"));
            let e = out.entry(k).or_insert_with(|| (DeviceInfo { kind: kind.clone(), name: String::new(), power: false }, rec_index(s)));
            e.0.power |= power;
            if e.0.name.is_empty() {
                e.0.name = s.get_str("name").unwrap_or_default();
            }
        }
        out
    }

    /// Tags whose letters differ from the profile.
    pub fn check_designations(&self, profile: Profile) -> Vec<DesignationIssue> {
        let Some(p) = self.project() else { return vec![] };
        let mut out = Vec::new();
        for (k, (info, sym)) in self.device_infos() {
            let Some(r) = p.ken(k) else { continue };
            let txt = r.get_str("txt").unwrap_or_default();
            let (letters, n) = split_tag(&txt);
            if n.is_none() || letters.is_empty() {
                continue;
            }
            let want = code_for(profile, &info);
            if letters != want {
                let page = p.sym(sym).and_then(|s| s.get_str("pge")).and_then(|i| i.trim().parse().ok()).and_then(|i| p.page_by_index(i)).map(|x| x.num).unwrap_or(0);
                out.push(DesignationIssue { ken: k, tag: txt.trim().to_string(), expected: want, page, sym: crate::devices::placement_id(sym) });
            }
        }
        out.sort_by(|a, b| (a.page, a.tag.as_str()).cmp(&(b.page, b.tag.as_str())));
        out
    }

    /// Renames the letters of all tags to the profile and renumbers per
    /// letter (by first appearance in the schema). Returns the number of
    /// changed tags.
    pub fn apply_designation_profile(&mut self, profile: Profile) -> std::io::Result<usize> {
        let issues = self.check_designations(profile);
        if issues.is_empty() {
            return Ok(0);
        }
        for n in self.page_list().iter().map(|p| p.0).collect::<Vec<_>>() {
            self.ensure_loaded(n)?;
        }
        let Some(p) = self.project() else { return Ok(0) };
        let mut renames: Vec<(i64, String, i64)> = Vec::new();
        for i in &issues {
            let n = p.ken(i.ken).and_then(|r| split_tag(&r.get_str("txt").unwrap_or_default()).1).unwrap_or(0);
            renames.push((i.ken, format!("{}{}", i.expected, n), n));
        }
        let count = renames.len();
        self.apply_ken_renames(&renames)?;
        // equal letters may now collide (Q and F both → FC): renumber per letter
        self.renumber_tags()?;
        Ok(count)
    }
}

#[allow(dead_code)]
fn _unused(_: &Record) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(kind: &str, name: &str, power: bool) -> DeviceInfo {
        DeviceInfo { kind: kind.into(), name: name.into(), power }
    }

    #[test]
    fn letters() {
        assert_eq!(code_for(Profile::Din40719, &d("MKon_K", "", true)), "K");
        assert_eq!(code_for(Profile::Iec81346_2009, &d("MKon_K", "", true)), "QA");
        assert_eq!(code_for(Profile::Iec81346_2009, &d("MKon_K", "", false)), "KF");
        assert_eq!(code_for(Profile::Iec81346_2009, &d("MKon_S", "", false)), "SF");
        assert_eq!(code_for(Profile::Iec81346_2020, &d("MKon_S", "", false)), "SJ");
        assert_eq!(code_for(Profile::Iec81346_2009, &d("MGer_B", "Temperaturschalter", false)), "BT");
        assert_eq!(code_for(Profile::Iec81346_2009, &d("MGer_H", "", false)), "PF");
        assert_eq!(code_for(Profile::Iec81346_2009, &d("MKon_Q", "", false)), "FC");
        assert_eq!(code_for(Profile::Iec81346_2009, &d("MGer_F", "", false)), "FC");
        assert_eq!(Profile::from_id("81346-2020"), Profile::Iec81346_2020);
        assert_eq!(Profile::from_id("x"), Profile::Din40719);
    }
}
