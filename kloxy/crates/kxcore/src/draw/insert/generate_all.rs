//! Generating the whole project: every plant that is complete is drawn, every plant that was drawn before is drawn
//! again next to the planner's hand work, and every plant that still lacks something is named with what it lacks.

use super::generate::Generated;
use crate::plant::principle::catalog_dir;
use crate::workspace::{Document, Workspace};
use kxproject::derive::MissingKind;
use kxproject::ObjectId;
use kxsdk::api::plant::sheet_plan::natural_key;
use serde::Serialize;

/// How far a plant is.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlantState {
    /// entered, but the model still lacks something
    Entered,
    /// nothing is lacking, nothing is drawn yet
    Complete,
    /// drawn by the generator
    Generated,
    Released,
}

/// One plant for the state list.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PlantRow {
    pub plant: ObjectId,
    pub code: String,
    pub name: String,
    pub state: PlantState,
    /// how many things the model still lacks for drawing (type and parameters)
    pub lacking: usize,
    /// how many parts of it the generator drew
    pub parts: usize,
}

/// What happened to one plant in a run.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PlantRun {
    pub code: String,
    pub state: PlantState,
    /// drawn (first time) or compared and drawn again
    pub done: Option<Generated>,
    /// why nothing was drawn
    pub left: Option<String>,
}

/// What generating the project did.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct ProjectRun {
    pub plants: Vec<PlantRun>,
    pub overviews: Vec<i64>,
    pub findings: Vec<String>,
}

impl Document {
    /// The plants of the project in the order of their codes, with how far each one is.
    pub fn engineering_plant_states(&self) -> Vec<PlantRow> {
        let Some(p) = self.objects_project() else { return Vec::new() };
        let cat = kxcatalog::store::company(&catalog_dir());
        let recorded: Vec<String> = self.kloxy.as_ref().and_then(|k| k.generated()).map(|g| g.parts.iter().map(|p| p.aggregate.clone()).collect()).unwrap_or_default();
        let mut rows: Vec<PlantRow> = p
            .objects()
            .plants
            .iter()
            .map(|(id, plant)| {
                let parts = p.aggregates_of_plant(&plant.code).iter().map(|a| recorded.iter().filter(|r| **r == a.code()).count()).sum::<usize>();
                // only a missing type or parameter stops the drawing; the rest (article, station, protection) stays in the list of what is missing
                let lacking = p.missing(&cat, id).iter().filter(|m| matches!(m.kind, MissingKind::Type | MissingKind::Parameter)).count();
                let state = if parts > 0 {
                    let release = self.kloxy.as_ref().and_then(|k| k.generated()).and_then(|g| g.released.get(&ObjectId::from(id).code()));
                    if release.is_some_and(|r| self.release_key(&plant.code).as_ref() == Some(r)) {
                        PlantState::Released
                    } else {
                        PlantState::Generated
                    }
                } else if lacking > 0 {
                    PlantState::Entered
                } else {
                    PlantState::Complete
                };
                PlantRow { plant: ObjectId::from(id), code: plant.code.clone(), name: plant.name.clone(), state, lacking, parts }
            })
            .collect();
        rows.sort_by_key(|r| natural_key(&r.code));
        rows
    }
}

impl Workspace {
    /// Draws every complete plant, draws the plants drawn before again, and names the plants that still lack something.
    /// A plant that cannot be drawn does not stop the others.
    pub fn engineering_generate_project(&mut self) -> Result<ProjectRun, String> {
        if !self.doc.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        let mut run = ProjectRun::default();
        for row in self.doc.engineering_plant_states() {
            let result = match row.state {
                PlantState::Entered => Err(format!("{} Angaben fehlen noch", row.lacking)),
                PlantState::Complete => self.engineering_generate(&row.code),
                PlantState::Generated => self.engineering_regenerate(&row.code),
                PlantState::Released => Err("Freigegebene Anlage bleibt unverändert.".into()),
            };
            run.plants.push(match result {
                Ok(g) => PlantRun { code: row.code, state: row.state, done: Some(g), left: None },
                Err(e) => PlantRun { code: row.code, state: row.state, done: None, left: Some(e) },
            });
        }
        self.generate_overviews(&mut run)?;
        Ok(run)
    }
}
