//! The bands: which kinds of device have a fixed height.

use kxewf::model;
use kxmodel::{Class, Role};

/// Kind of device with a fixed height on the sheet, from top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Band {
    Rails,
    Protect,
    Plc,
    Switch,
    Terminals,
    Cable,
    Field,
}

impl Band {
    pub const ALL: [Band; 7] = [Band::Rails, Band::Protect, Band::Plc, Band::Switch, Band::Terminals, Band::Cable, Band::Field];

    /// Name for messages to the user and the model.
    pub fn name(self) -> &'static str {
        match self {
            Band::Rails => "Schienen",
            Band::Protect => "Schutz",
            Band::Plc => "SPS-Kanäle",
            Band::Switch => "Schütze und Relais",
            Band::Terminals => "Klemmen",
            Band::Cable => "Kabel",
            Band::Field => "Feldgeräte",
        }
    }

    /// Key in stored data (`Aufbau::learned`).
    pub fn key(self) -> &'static str {
        match self {
            Band::Rails => "rails",
            Band::Protect => "protect",
            Band::Plc => "plc",
            Band::Switch => "switch",
            Band::Terminals => "terminals",
            Band::Cable => "cable",
            Band::Field => "field",
        }
    }

    /// Band of a symbol kind (`kind` of the symbol, e.g. `MGer_M`); `None`: the kind has no fixed height (contacts,
    /// boxes, references).
    pub fn of_kind(kind: &str) -> Option<Band> {
        let c = model::KindCode::parse(kind);
        Band::of(c.class(), c.role)
    }

    /// Band of a device by class and role: terminals and cables in every role, PLC channels as representation,
    /// protection, contactors and field devices only as main or part symbol (not their representations elsewhere).
    pub fn of(class: Class, role: Role) -> Option<Band> {
        match class {
            Class::Terminal => return Some(Band::Terminals),
            Class::Cable => return Some(Band::Cable),
            Class::PlcChannel if role == Role::Linked => return Some(Band::Plc),
            _ => {}
        }
        if !matches!(role, Role::Main | Role::Part) {
            return None;
        }
        match class {
            Class::Protection => Some(Band::Protect),
            Class::Coil => Some(Band::Switch),
            Class::Field(_) => Some(Band::Field),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_map_to_their_band() {
        assert_eq!(Band::of_kind("MGer_M"), Some(Band::Field));
        assert_eq!(Band::of_kind(" MGer_B "), Some(Band::Field));
        assert_eq!(Band::of_kind("mKle_X"), Some(Band::Terminals));
        assert_eq!(Band::of_kind("MKab_W"), Some(Band::Cable));
        assert_eq!(Band::of_kind("mGer_F"), Some(Band::Protect));
        assert_eq!(Band::of_kind("MKon_Q"), Some(Band::Protect));
        assert_eq!(Band::of_kind("MKon_K"), Some(Band::Switch));
        assert_eq!(Band::of_kind("LAbb_inp"), Some(Band::Plc));
        // contacts, boxes and references have no fixed height
        for k in ["LKon_NS", "LGer", "lAbb_nxt", "", "M"] {
            assert_eq!(Band::of_kind(k), None, "{k}");
        }
    }
}
