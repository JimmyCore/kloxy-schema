//! Plants made from the plant types of the company catalog, the data points derived for them, and what a plant still
//! lacks. Each change is one undo step like the other changes of the tables.

use crate::base::settings::GENERATION_BACNET_FIRST;
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::principle::catalog_dir;
use crate::workspace::{Document, Workspace};
use kxcatalog::repository::{AggregateTypes, EngineeringCatalog};
use kxproject::derive::{DeriveRules, Missing, NewPlant};
use kxproject::ObjectId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// An option of a plant type, as the dialog asks for it.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PlantOption {
    pub key: String,
    pub label: String,
    pub choices: Vec<String>,
    pub default: String,
}

/// A plant type to offer.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PlantTypeOut {
    pub id: String,
    pub name: String,
    pub options: Vec<PlantOption>,
    /// what a plant of this type consists of (`2 × PU Umwälzpumpe`)
    pub aggregates: Vec<String>,
}

/// What the dialog sends to make a plant.
#[derive(Deserialize, Clone, Debug)]
pub struct NewPlantIn {
    pub plant_type: String,
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub options: BTreeMap<String, String>,
}

/// A gap of a plant, for the list.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct MissingOut {
    pub object: ObjectId,
    pub kind: kxproject::derive::MissingKind,
    pub text: String,
}

impl From<Missing> for MissingOut {
    fn from(m: Missing) -> MissingOut {
        MissingOut { object: m.object, kind: m.kind, text: m.text }
    }
}

impl Document {
    pub(crate) fn derive_rules(&self) -> DeriveRules {
        DeriveRules { bacnet_first: Some(GENERATION_BACNET_FIRST.value_in(self)).filter(|n| *n > 0).map(|n| n as u32) }
    }

    /// The plant types of the company catalog that are offered for new work.
    pub fn engineering_plant_types(&self) -> Vec<PlantTypeOut> {
        let cat = kxcatalog::store::company(&catalog_dir());
        cat.offered_plant_types()
            .into_iter()
            .map(|t| PlantTypeOut {
                id: t.meta.id.clone(),
                name: t.name.clone(),
                options: t
                    .options
                    .iter()
                    .map(|o| PlantOption {
                        key: o.key.clone(),
                        label: if o.label.is_empty() { o.key.clone() } else { o.label.clone() },
                        choices: o.choices.clone(),
                        default: o.default.clone().unwrap_or_default(),
                    })
                    .collect(),
                aggregates: t
                    .aggregates
                    .iter()
                    .map(|a| {
                        let name = if a.name.is_empty() { cat.aggregate_type(&a.aggregate_type).map(|x| x.name.clone()).unwrap_or_default() } else { a.name.clone() };
                        let what = format!("{} {name}", a.code).trim().to_string();
                        if a.count > 1 {
                            format!("{} × {what}", a.count)
                        } else {
                            what
                        }
                    })
                    .collect(),
            })
            .collect()
    }

    /// Check a proposed import against the same catalogue and plant scope as creation.
    pub(crate) fn capture_options(&self, rows: &[NewPlantIn]) -> Result<Vec<Vec<kxcatalog::ParamDef>>, String> {
        let project = self.objects_project().ok_or("Kein Schema geöffnet.")?;
        let schematic = self.project.as_ref().map(|link| link.schematic);
        let cat = kxcatalog::store::company(&catalog_dir());
        let types = cat.offered_plant_types();
        rows.iter()
            .map(|row| {
                if let Some(id) = project.plant_of(&row.code, schematic) {
                    return Err(format!("Anlage {} ist bereits vorhanden ({}). Bestehende Werte zuerst prüfen.", row.code, ObjectId::from(id).code()));
                }
                let ty = types.iter().find(|t| t.meta.id == row.plant_type).ok_or_else(|| format!("{} · Unbekannter Anlagentyp {}", row.code, row.plant_type))?;
                ty.plan(&row.options).map_err(|e| format!("{} · {e}", row.code))?;
                Ok(ty.options.clone())
            })
            .collect()
    }

    /// Makes a plant of a plant type with its options: the plant, its aggregates, their data points, bus devices and
    /// consumers, in one undo step. Gives the new plant.
    pub fn engineering_plant_make(&mut self, input: &NewPlantIn) -> Result<(ObjectId, String), String> {
        self.engineering_plants_make(std::slice::from_ref(input))?.pop().ok_or("Die Anlage wurde nicht angelegt.".into())
    }

    pub(crate) fn engineering_plants_make(&mut self, rows: &[NewPlantIn]) -> Result<Vec<(ObjectId, String)>, String> {
        let cat = kxcatalog::store::company(&catalog_dir());
        let rules = self.derive_rules();
        let mut made = Vec::new();
        self.objects_commit(|p, schematic| {
            let mut changes = Vec::new();
            for input in rows {
                let (m, deltas) = p.make_plant(&cat, &NewPlant { schematic, plant_type: input.plant_type.trim(), code: &input.code, name: &input.name, options: &input.options }, &rules)?;
                changes.extend(deltas);
                let code = input.code.trim().trim_start_matches('=');
                let name = cat.plant_type(input.plant_type.trim()).map(|t| t.name.clone()).unwrap_or_default();
                made.push((ObjectId::from(m.plant), format!("Anlage ={code} aus «{name}» angelegt: {} Aggregate. {}", m.aggregates, m.derived.message())));
            }
            Ok((changes, String::new()))
        })?;
        Ok(made)
    }

    /// Derives what the aggregates of a plant need and the project lacks; what is there stays. One undo step.
    pub fn engineering_plant_derive(&mut self, plant: ObjectId) -> Result<String, String> {
        let ObjectId::Plant(id) = plant else { return Err(format!("{} ist keine Anlage.", plant.code())) };
        let cat = kxcatalog::store::company(&catalog_dir());
        let rules = self.derive_rules();
        self.objects_commit(|p, _| {
            let derived = p.derive_plant(&cat, id, &rules)?;
            let message = derived.message();
            Ok((derived.deltas, message))
        })
    }

    /// What a plant still lacks.
    pub fn engineering_missing(&self, plant: ObjectId) -> Result<Vec<MissingOut>, String> {
        let ObjectId::Plant(id) = plant else { return Err(format!("{} ist keine Anlage.", plant.code())) };
        let p = self.objects_project().ok_or("Kein Schema geöffnet.")?;
        Ok(p.missing(&kxcatalog::store::company(&catalog_dir()), id).into_iter().map(MissingOut::from).collect())
    }
}

impl Workspace {
    pub fn engineering_make(&mut self, input: &NewPlantIn) -> CommandOut {
        match self.doc.engineering_plant_make(input) {
            Ok((_, message)) => out(self, true, message, vec![]),
            Err(e) => out(self, false, e, vec![]),
        }
    }

    pub fn engineering_derive(&mut self, plant: ObjectId) -> CommandOut {
        match self.doc.engineering_plant_derive(plant) {
            Ok(message) => out(self, true, message, vec![]),
            Err(e) => out(self, false, e, vec![]),
        }
    }
}
