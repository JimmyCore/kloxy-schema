//! What the picker shows: hits, variants of a family, roles, and what counts as a principle symbol.

use kxsdk::api::symbols::groups;
use kxsdk::api::tools::SymInfo;
use serde::Serialize;

/// A hit for the picker.
#[derive(Serialize, Clone, Debug)]
pub struct SymHit {
    pub id: String,
    pub name: String,
    pub group: String,
    pub meaning: kxsdk::api::symbols::meaning::Meaning,
    /// principle symbol (HVAC) or electrical symbol
    pub principle: bool,
    pub device: bool,
    /// label of the quick pick, otherwise empty
    pub label: String,
    /// trade group (`kxsdk::api::symbols::groups::FACH`, `antriebe`)
    pub fach: String,
    /// from an own library (company folder)
    pub own: bool,
    /// library in words (Grundsymbole, Firma Elektro …)
    pub library: String,
    /// search word that produced the hit, if not the name (synonym, own search word, trade group)
    pub via: String,
    /// listed last: other workspace or cabinet view
    pub aside: bool,
    /// name of the family («Schütz»), empty if the symbol stands alone
    pub family: String,
    /// all variants of the family in their order, including this symbol; empty if it stands alone
    pub variants: Vec<SymVariant>,
}

/// A variant of a family (`kxsdk::api::symbols::family`).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SymVariant {
    pub id: String,
    /// name of the variant («-11»)
    pub label: String,
}

/// A role (`kxsdk::api::symbols::roles`) that a symbol serves.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RoleUse {
    /// key in the company standard (`klemme.erste`)
    pub key: String,
    pub label: String,
}

/// Principle symbol: from the HVAC library or the company library "Firma HLK" and without electrical pins.
/// Electrical symbols of the company libraries (terminals in "Firma Elektro", sensors and drives in "Firma HLK" with
/// pins) are not principle symbols, even if "Firma" is in the name.
pub fn is_principle(s: &SymInfo) -> bool {
    groups::is_principle(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn info(group: &str, pins: usize) -> SymInfo {
        SymInfo {
            id: "X".into(),
            name: "x".into(),
            kind: String::new(),
            device: pins > 0,
            frame: [0.0; 4],
            pins: (0..pins).map(|k| (k.to_string(), [20.0 * k as f64, 0.0])).collect(),
            path: PathBuf::new(),
            group: group.into(),
        }
    }

    /// "Firma" in the name does not make a principle symbol; electrical symbols with pins never are.
    #[test]
    fn principle_is_hlk_without_electric_pins() {
        assert!(!is_principle(&info("Firma Elektro Klemmen", 2)));
        assert!(!is_principle(&info("Firma Kasten Motoren", 4)));
        assert!(!is_principle(&info("Firma HLK Fühler", 3)), "Fühler mit Klemmen gehört ins Elektroschema");
        assert!(is_principle(&info("Firma HLK Prinzip HLK", 0)));
        assert!(is_principle(&info("HLK-Technik Ventile", 0)));
        assert!(!is_principle(&info("Elektrotechnik Motoren", 3)));
    }
}
