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

pub use kxmodel::designation::*;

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
