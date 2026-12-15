//! The head data of a project.

use crate::kinds::ObjectId;
use crate::{Date, Id, Rate, Space};

choice! {
    /// Phase after SIA 112.
    Phase {
        Needs = "11", "11 Bedürfnisformulierung";
        Feasibility = "21", "21 Machbarkeitsstudie";
        PreliminaryDesign = "31", "31 Vorprojekt";
        #[default]
        Design = "32", "32 Bauprojekt";
        Permit = "33", "33 Bewilligungsverfahren";
        Tender = "41", "41 Ausschreibung";
        ExecutionDesign = "51", "51 Ausführungsprojekt";
        Execution = "52", "52 Ausführung";
        Handover = "53", "53 Inbetriebnahme, Abschluss";
        Operation = "61", "61 Betrieb";
    }
}

choice! {
    ProjectStatus {
        Acquisition = "acquisition", "Akquisition";
        #[default]
        Running = "running", "Laufend";
        Completed = "completed", "Abgeschlossen";
        Archived = "archived", "Archiviert";
    }
}

/// What the whole project is.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Head {
    pub number: String,
    pub name: String,
    pub short_name: String,
    /// project number in the ERP
    pub erp_number: String,
    pub phase: Phase,
    pub status: ProjectStatus,
    pub start: Option<Date>,
    pub handover: Option<Date>,
    pub warranty_end: Option<Date>,
    /// language of the documents (`de-CH`)
    pub language: String,
    /// ISO 4217 (`CHF`, `EUR`)
    pub currency: String,
    pub vat: Rate,
    /// the site (a space of kind site)
    pub site: Option<Id<Space>>,
    /// key of the standard profile (IEC 81346-2:2020 …)
    pub standard_profile: String,
    /// key of the client profile (AKS Bern …)
    pub client_profile: String,
    /// version of the company standard the project follows
    pub standard_version: String,
    /// Project override for numbering newly inserted terminals. Absent values inherit the company rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal_insert: Option<kxmodel::placing::TerminalInsert>,
    /// where a plant code must be unique: in its schematic, or in the whole project
    #[serde(skip_serializing_if = "crate::PlantScope::is_default")]
    pub plant_scope: crate::PlantScope,
}

impl Head {
    pub fn refs(&self) -> Vec<ObjectId> {
        self.site.map(ObjectId::from).into_iter().collect()
    }
}
