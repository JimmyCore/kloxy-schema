//! The plant model of the project (`plant.json`): the aggregates and the records of the principle diagram.

use super::Project;
use kxmodel::PlantModel;

impl Project {
    /// The plant model: aggregates and the records of the principle diagram.
    pub fn plant(&self) -> &PlantModel {
        &self.folder.data.plant
    }

    /// Replaces the plant model; returns whether that changed anything. The undo step of the edit that calls it holds
    /// the difference.
    pub fn set_plant(&mut self, plant: PlantModel) -> bool {
        std::mem::replace(&mut self.folder.data.plant, plant.clone()) != plant
    }
}
