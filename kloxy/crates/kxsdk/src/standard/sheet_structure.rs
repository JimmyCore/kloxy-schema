//! The sheet structure of a company: which sheets a project has, in which order and under which numbers, what goes on
//! which sheet, and where on a sheet the next circuit stands. The generator plans sheets from it; the data is one setting
//! of the company, not a constant of the code.

use serde::{Deserialize, Serialize};

/// What a sheet is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetRole {
    Cover,
    Contents,
    PlantCover,
    Principle,
    Power,
    Control,
    Field,
}

/// What a part of a typical draws; decides the sheet it goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartTarget {
    Kit,
    Feeder,
    Macro,
    Symbol,
}

/// How a sheet of one role looks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoleRule {
    pub role: SheetRole,
    /// the words after the plant in the title (`Leistung`), or the whole title of a project sheet
    pub title: String,
    /// sheet template under `Vorlagen/`; empty: the company's form of the sheet type
    #[serde(default)]
    pub template: String,
    /// the sheet is there even when nothing is drawn on it (a cover)
    #[serde(default)]
    pub always: bool,
}

/// Where circuits stand on a sheet, left to right in the grid of the paths.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PathRule {
    /// left edge of the first circuit
    pub first_x: f64,
    /// right limit: a circuit that would reach beyond it goes to a new sheet
    pub right: f64,
    /// air between two circuits
    pub gap: f64,
    /// circuits start on a multiple of it
    pub grid: f64,
}

/// The sheet structure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetStructure {
    /// number of the first sheet of the project
    pub first_sheet: i64,
    /// sheets that come once before the plants, in order
    pub project_roles: Vec<SheetRole>,
    /// number of the first sheet of the first plant
    pub first_plant_sheet: i64,
    /// numbers a plant has for its sheets: the next plant starts that much higher
    pub plant_block: i64,
    /// sheets of a plant, in order
    pub plant_roles: Vec<SheetRole>,
    pub rules: Vec<RoleRule>,
    /// which sheet a part goes on
    pub parts: Vec<(PartTarget, SheetRole)>,
    pub paths: PathRule,
}

impl SheetStructure {
    /// The rule of a role.
    pub fn rule(&self, role: SheetRole) -> Option<&RoleRule> {
        self.rules.iter().find(|r| r.role == role)
    }

    /// The sheet a part of this kind goes on.
    pub fn role_of(&self, target: PartTarget) -> Option<SheetRole> {
        self.parts.iter().find(|(t, _)| *t == target).map(|(_, r)| *r)
    }
}

fn rule(role: SheetRole, title: &str, always: bool) -> RoleRule {
    RoleRule { role, title: title.into(), template: String::new(), always }
}

impl Default for SheetStructure {
    fn default() -> SheetStructure {
        SheetStructure {
            first_sheet: 1,
            project_roles: vec![SheetRole::Cover, SheetRole::Contents],
            first_plant_sheet: 100,
            plant_block: 100,
            plant_roles: vec![SheetRole::PlantCover, SheetRole::Principle, SheetRole::Power, SheetRole::Control, SheetRole::Field],
            rules: vec![
                rule(SheetRole::Cover, "Deckblatt", true),
                rule(SheetRole::Contents, "Inhaltsverzeichnis", true),
                rule(SheetRole::PlantCover, "Anlagedeckblatt", true),
                rule(SheetRole::Principle, "Prinzipschema", false),
                rule(SheetRole::Power, "Leistung", false),
                rule(SheetRole::Control, "Steuerung", false),
                rule(SheetRole::Field, "Feld", false),
            ],
            parts: vec![(PartTarget::Symbol, SheetRole::Principle), (PartTarget::Kit, SheetRole::Power), (PartTarget::Macro, SheetRole::Control), (PartTarget::Feeder, SheetRole::Field)],
            paths: PathRule { first_x: 120.0, right: 1500.0, gap: 20.0, grid: 10.0 },
        }
    }
}
