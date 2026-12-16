//! Where things are: the building structure, the locations of the reference designation and the cabinets.

use crate::kinds::{Linked, ObjectId};
use crate::{Address, Id, Party};

choice! {
    /// What a part of the building structure is. A building lies on a site, a floor in a building, a room on a floor;
    /// a zone groups rooms of a site, building or floor.
    SpaceKind {
        Site = "site", "Areal";
        #[default]
        Building = "building", "Gebäude";
        Floor = "floor", "Geschoss";
        Room = "room", "Raum";
        Zone = "zone", "Zone";
    }
}

impl SpaceKind {
    /// May a space of this kind lie in one of kind `parent` (`None`: at the top)?
    pub fn may_lie_in(self, parent: Option<SpaceKind>) -> bool {
        use SpaceKind::*;
        matches!((self, parent), (Site, None) | (Building, None | Some(Site)) | (Floor, Some(Building)) | (Room, Some(Floor)) | (Zone, Some(Site | Building | Floor)))
    }
}

/// A part of the building structure: site, building, floor, room or zone.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Space {
    pub kind: SpaceKind,
    pub parent: Option<Id<Space>>,
    /// short code (`B1`, `E2`, `2.14`), unique among its siblings
    pub code: String,
    pub name: String,
    pub address: Address,
    /// official register id: EGRID of a site, EGID of a building
    pub register_id: String,
    /// use of a room or zone (`Technik`, `Büro`)
    pub usage: String,
    /// net floor area of a room or zone in m²; from the IFC model when it is linked
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area_m2: Option<f64>,
    /// clear height of a room in m; from the IFC model when it is linked
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_m: Option<f64>,
    /// GlobalId of the object in an imported IFC model
    pub ifc_guid: String,
}

impl Linked for Space {
    fn refs(&self) -> Vec<ObjectId> {
        self.parent.map(ObjectId::from).into_iter().collect()
    }

    fn name(&self) -> String {
        join(&self.code, &self.name)
    }

    fn unique_key(&self) -> Option<String> {
        let parent = self.parent.map(|p| p.as_u32()).unwrap_or(0);
        (!self.code.is_empty()).then(|| format!("{parent}/{}", self.code))
    }
}

choice! {
    /// The two location levels of the reference designation after IEC 81346.
    LocationLevel {
        /// `++`: building, floor
        Higher = "higher", "Übergeordneter Ort (++)";
        /// `+`: cabinet, field
        #[default]
        Place = "place", "Ort (+)";
    }
}

impl LocationLevel {
    pub fn prefix(self) -> &'static str {
        match self {
            LocationLevel::Higher => "++",
            LocationLevel::Place => "+",
        }
    }
}

choice! {
    /// What a location is.
    LocationKind {
        Building = "building", "Gebäude";
        Floor = "floor", "Geschoss";
        Room = "room", "Raum";
        #[default]
        Cabinet = "cabinet", "Schaltschrank";
        Field = "field", "Feld";
        Other = "other", "Anderes";
    }
}

/// A location of the reference designation (`++B1.E2`, `+SGK01`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Location {
    pub level: LocationLevel,
    /// code without prefix (`SGK01`)
    pub code: String,
    pub name: String,
    pub kind: LocationKind,
    /// where it is in the building structure
    pub space: Option<Id<Space>>,
    /// the higher location a place lies in (`+SGK01` in `++B1.E2`)
    pub within: Option<Id<Location>>,
}

impl Location {
    /// The code as printed (`+SGK01`).
    pub fn designation(&self) -> String {
        format!("{}{}", self.level.prefix(), self.code)
    }
}

impl Linked for Location {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> = self.space.map(ObjectId::from).into_iter().collect();
        out.extend(self.within.map(ObjectId::from));
        out
    }

    fn name(&self) -> String {
        join(&self.designation(), &self.name)
    }

    fn unique_key(&self) -> Option<String> {
        (!self.code.is_empty()).then(|| self.designation())
    }
}

choice! {
    /// Network form of the supply.
    NetworkForm {
        #[default]
        TnS = "tn-s", "TN-S";
        TnCS = "tn-c-s", "TN-C-S";
        TnC = "tn-c", "TN-C";
        Tt = "tt", "TT";
        It = "it", "IT";
    }
}

choice! {
    /// Alternating or direct current.
    Current {
        #[default]
        Ac = "ac", "AC";
        Dc = "dc", "DC";
    }
}

/// A control voltage of a cabinet (`24 V DC`).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Voltage {
    pub volts: f64,
    pub current: Current,
}

impl std::fmt::Display for Voltage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} V {}", self.volts, self.current.label())
    }
}

/// A switchgear assembly at a location, with the data EN 61439 asks for.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Cabinet {
    /// its place (`+SGK01`); one cabinet per place
    pub location: Id<Location>,
    pub name: String,
    pub network_form: Option<NetworkForm>,
    pub rated_current_a: Option<f64>,
    /// prospective short-circuit current at the feed
    pub short_circuit_ka: Option<f64>,
    /// protective device before the feed (`3x 40 A gG`)
    pub upstream_protection: String,
    pub control_voltages: Vec<Voltage>,
    /// degree of protection (`IP54`)
    pub ip_rating: String,
    /// the sections (fields) of the assembly, in order (`Einspeisung`, `Steuerung`)
    pub sections: Vec<String>,
    /// the party that builds it
    pub builder: Option<Id<Party>>,
}

impl Linked for Cabinet {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out = vec![ObjectId::from(self.location)];
        out.extend(self.builder.map(ObjectId::from));
        out
    }

    fn name(&self) -> String {
        self.name.clone()
    }

    fn unique_key(&self) -> Option<String> {
        Some(format!("ort {}", self.location.as_u32()))
    }
}

/// `code name`, or the one that is set.
pub(crate) fn join(code: &str, name: &str) -> String {
    match (code.is_empty(), name.is_empty()) {
        (false, false) => format!("{code} {name}"),
        (false, true) => code.to_string(),
        _ => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_nest_site_building_floor_room() {
        use SpaceKind::*;
        assert!(Site.may_lie_in(None));
        assert!(Building.may_lie_in(Some(Site)));
        assert!(Building.may_lie_in(None));
        assert!(Room.may_lie_in(Some(Floor)));
        assert!(Zone.may_lie_in(Some(Building)));
        assert!(!Room.may_lie_in(Some(Building)));
        assert!(!Site.may_lie_in(Some(Site)));
        assert!(!Zone.may_lie_in(Some(Zone)));
    }

    #[test]
    fn codes_round_trip_and_voltages_print() {
        assert_eq!(NetworkForm::from_code(NetworkForm::TnCS.code()), Some(NetworkForm::TnCS));
        assert_eq!(Voltage { volts: 24.0, current: Current::Dc }.to_string(), "24 V DC");
        assert_eq!(Location { level: LocationLevel::Place, code: "SGK01".into(), ..Default::default() }.designation(), "+SGK01");
    }
}
