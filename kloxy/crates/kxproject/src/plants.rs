//! Plants of the project and the schematics that draw them.

use crate::kinds::{Linked, ObjectId};
use crate::structure::join;
use crate::{Cabinet, Id, Party, Space, Trade};

choice! {
    /// How far the work on a plant is, as the planner sets it. Whether it is offered or ordered follows from offers and
    /// orders ([`PlantStatus`]).
    Progress {
        #[default]
        Planned = "planned", "Geplant";
        InProgress = "in-progress", "In Ausführung";
        Commissioned = "commissioned", "In Betrieb";
    }
}

choice! {
    /// Status of a plant: its progress, or what offers and orders say about it.
    PlantStatus {
        #[default]
        Planned = "planned", "Geplant";
        Offered = "offered", "Offeriert";
        Ordered = "ordered", "Beauftragt";
        InProgress = "in-progress", "In Ausführung";
        Commissioned = "commissioned", "In Betrieb";
    }
}

choice! {
    /// A part of the work on a plant that one party takes.
    Scope {
        Planning = "planning", "Planung";
        #[default]
        Supply = "supply", "Lieferung";
        Mounting = "mounting", "Montage";
        Wiring = "wiring", "Verdrahtung";
        Commissioning = "commissioning", "Inbetriebnahme";
    }
}

/// Who takes a part of the work.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Assignment {
    pub scope: Scope,
    pub party: Id<Party>,
}

/// A plant (`=H12 Heizgruppe Nord`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Plant {
    /// AKS code without prefix (`H12`), unique in the project
    pub code: String,
    pub name: String,
    /// the higher-level function it belongs to, without prefix (`0100`, printed `==0100`)
    pub function: String,
    pub trade: Option<Id<Trade>>,
    /// key of the plant type in the company catalog
    pub plant_type: String,
    /// rooms, zones or buildings it serves
    pub serves: Vec<Id<Space>>,
    pub cabinet: Option<Id<Cabinet>>,
    pub progress: Progress,
    /// who plans, supplies, mounts, wires and commissions it; each scope at most once
    pub scopes: Vec<Assignment>,
    /// devices of the plant where another party takes a part of the work (the valve the heating installer supplies)
    pub devices: Vec<DeviceScopes>,
}

/// The parts of the work on one device of a plant that differ from the plant's.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DeviceScopes {
    /// the device tag without prefix (`M1`), as in the schematic; unique in the plant
    pub tag: String,
    /// each scope at most once
    pub scopes: Vec<Assignment>,
}

impl Plant {
    /// Who takes `scope` on the device `tag` of this plant: its own assignment, else the plant's.
    pub fn party_for(&self, tag: &str, scope: Scope) -> Option<Id<Party>> {
        let tag = tag.trim().trim_start_matches('-');
        let own = self.devices.iter().find(|d| d.tag == tag).and_then(|d| d.scopes.iter().find(|a| a.scope == scope));
        own.or_else(|| self.scopes.iter().find(|a| a.scope == scope)).map(|a| a.party)
    }
}

impl Linked for Plant {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> = self.trade.map(ObjectId::from).into_iter().collect();
        out.extend(self.serves.iter().map(|s| ObjectId::from(*s)));
        out.extend(self.cabinet.map(ObjectId::from));
        out.extend(self.scopes.iter().chain(self.devices.iter().flat_map(|d| &d.scopes)).map(|a| ObjectId::from(a.party)));
        out
    }

    fn name(&self) -> String {
        let code = if self.code.is_empty() { String::new() } else { format!("={}", self.code) };
        join(&code, &self.name)
    }

    fn unique_key(&self) -> Option<String> {
        (!self.code.is_empty()).then(|| self.code.clone())
    }
}

choice! {
    /// The format a schematic is stored in.
    SchematicFormat {
        #[default]
        Ewf = "ewf", "EWF";
        Kloxy = "kloxy", "kloxy";
    }
}

/// One schematic document of the project (a cabinet, a trade).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Schematic {
    /// unique in the project
    pub name: String,
    /// where the file lies, relative to the project file and with `/` (`Schrank 1/Anlage.ewf`); unique in the project
    pub path: String,
    pub format: SchematicFormat,
    pub cabinet: Option<Id<Cabinet>>,
    pub trade: Option<Id<Trade>>,
}

impl Schematic {
    /// The path with `/` and without surrounding blanks, as it is compared.
    pub fn file(&self) -> String {
        self.path.trim().replace('\\', "/")
    }
}

impl Linked for Schematic {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> = self.cabinet.map(ObjectId::from).into_iter().collect();
        out.extend(self.trade.map(ObjectId::from));
        out
    }

    fn name(&self) -> String {
        self.name.clone()
    }

    fn unique_key(&self) -> Option<String> {
        (!self.name.is_empty()).then(|| self.name.clone())
    }
}
