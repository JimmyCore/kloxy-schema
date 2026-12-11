//! Kennbuchstaben-Profile: which letters a device tag (BMK) starts with.
//!
//! EWF derives the letter of a tag from the symbol kind (`MKon_K` →
//! `K`, DIN 40719). Other profiles map the same devices to the letter codes
//! of IEC/EN 81346-2 (2009 and 2020). The table is a proposal from public
//! secondary sources; the standards
//! themselves are not freely available. Check before binding use.
//!
//! The tag stays what EWF stores: `Ken txt` = letters + number.
//! Switching the profile renames those letters and renumbers per letter;
//! only do it when the schema is not edited in EWF any more (EWF
//! numbers by the letters it finds in the tag, so it keeps working, but this
//! is not tested there).

use super::Session;
use kxmodel::placing::split_tag;
use kxmodel::{Class, Devices, PlacementInfo, Role};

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
    code(profile, d.kind.get(1..4).unwrap_or(""), d.kind.rsplit('_').next().unwrap_or(""), &d.name, d.power)
}

/// Letter code of a device read from the register, which keeps the class and the letter of its kind but not the group.
pub fn code_for_class(profile: Profile, class: Class, letter: &str, name: &str, power: bool) -> String {
    let group = match class {
        Class::Terminal => "Kle",
        Class::Cable => "Kab",
        Class::Protection | Class::Coil | Class::Switch => "Kon",
        Class::Field(_) | Class::Equipment => "Ger",
        Class::PlcModule => "Mod",
        Class::PlcChannel | Class::Break | Class::Other => "",
    };
    code(profile, group, letter, name, power)
}

/// The letter code of a device of kind group `group` (`Kon`, `Ger` …) and kind letter `letter`.
fn code(profile: Profile, group: &str, letter: &str, name: &str, power: bool) -> String {
    if profile == Profile::Din40719 {
        return letter.to_string();
    }
    let name = name.to_lowercase();
    let c: &str = match (group, letter) {
        ("Kon", "K") if power => "QA",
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
        _ => return letter.to_string(),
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

/// The tags of the register whose letters differ from the profile, by sheet and tag. A device counts through its main
/// symbols (not the references of a PLC channel or a break).
pub fn check_register(devices: &Devices, profile: Profile) -> Vec<DesignationIssue> {
    let mut out = Vec::new();
    for d in devices.devices() {
        let mains: Vec<&PlacementInfo> = devices.placements_of(d.id).filter(|p| p.role == Role::Main && !matches!(p.class, Class::PlcChannel | Class::Break)).collect();
        let Some(first) = mains.first() else { continue };
        let (letters, n) = split_tag(&d.tag);
        if n.is_none() || letters.is_empty() {
            continue;
        }
        let power = mains.iter().any(|p| p.slots.iter().any(|(slot, _)| slot.starts_with("L1") || slot.starts_with("L2") || slot.starts_with("L3")));
        let name = mains.iter().map(|p| p.name.as_str()).find(|n| !n.is_empty()).unwrap_or("");
        let want = code_for_class(profile, first.class, &first.letter, name, power);
        if letters != want {
            out.push(DesignationIssue { ken: d.id.as_i64(), tag: d.tag.trim().to_string(), expected: want, page: first.page, sym: first.id });
        }
    }
    out.sort_by(|a, b| (a.page, a.tag.as_str()).cmp(&(b.page, b.tag.as_str())));
    out
}

impl Session {
    /// Tags whose letters differ from the profile.
    pub fn check_designations(&self, profile: Profile) -> Vec<DesignationIssue> {
        check_register(&self.devices(), profile)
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
