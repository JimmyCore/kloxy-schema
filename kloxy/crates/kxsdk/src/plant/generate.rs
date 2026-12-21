//! The build script of a plant: what has to be drawn, in which order, with which texts, and where every piece comes
//! from. It is data only: the same model, typicals and plan give the same script, and an executor draws it. The origin of
//! a step (aggregate, typical with its version, part) is what a later regeneration compares by.

use super::sheet_plan::Plan;
use crate::standard::sheet_structure::SheetRole;
use kxcatalog::{repository::EngineeringCatalog, Channel, PartKind, Typical};
use kxproject::{ObjectId, Project};
use std::collections::BTreeMap;

/// Where a drawn piece comes from.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct Origin {
    pub aggregate: ObjectId,
    pub typical: String,
    /// version of the typical when it was drawn
    pub version: u32,
    /// key of the part in the typical
    pub part: String,
}

/// One thing to do.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Step {
    /// a sheet that does not exist yet
    Sheet { number: i64, title: String, plant: String, place: String, role: SheetRole, template: String },
    /// a part of a typical, its left edge at `x`
    Part {
        sheet: i64,
        x: f64,
        what: PartKind,
        /// text field → text, placeholders filled
        texts: BTreeMap<String, String>,
        article: String,
        equipment: BTreeMap<String, String>,
        signal: String,
        channel: Option<Channel>,
        origin: Origin,
    },
}

impl Step {
    /// A fingerprint of what the step draws: the part, its place, its filled texts and article, and the version of the
    /// typical. A new generation compares it with the one the project file kept.
    pub fn fingerprint(&self) -> String {
        match self {
            Step::Sheet { number, title, role, template, .. } => super::regenerate::fnv_hex(&format!("sheet {number} {title} {role:?} {template}")),
            Step::Part { x, what, texts, article, signal, channel, origin, equipment, .. } => {
                let mut spec = serde_json::json!({"x": x, "what": what, "texts": texts, "article": article, "signal": signal, "channel": channel, "version": origin.version});
                if !equipment.is_empty() {
                    spec["equipment"] = serde_json::json!(equipment);
                }
                super::regenerate::fnv_hex(&spec.to_string())
            }
        }
    }
}

/// A placeholder of a typical the model could not fill, with the aggregate it was for.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Gap {
    pub aggregate: ObjectId,
    pub typical: String,
    pub part: String,
    pub field: String,
    pub why: String,
}

/// What generating a plant does.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Script {
    #[serde(skip_serializing_if = "super::assembly::Composition::is_empty")]
    pub composition: super::assembly::Composition,
    pub steps: Vec<Step>,
    pub gaps: Vec<Gap>,
}

/// The script for the sheets of `plan` that belong to `plant` (the code of a plant; empty: the project sheets).
/// Sheets whose number is in `existing` are not made again, their parts are still drawn.
pub fn script(project: &Project, cat: &dyn EngineeringCatalog, typicals: &[Typical], plan: &Plan, plant: &str, existing: &[i64]) -> Result<Script, String> {
    let mut out = Script::default();
    let no_options = BTreeMap::new();
    for sheet in plan.sheets.iter().filter(|s| s.plant == plant) {
        if !existing.contains(&sheet.number) {
            out.steps.push(Step::Sheet {
                number: sheet.number,
                title: sheet.title.clone(),
                plant: sheet.plant.clone(),
                place: sheet.place.clone(),
                role: sheet.role,
                template: sheet.template.clone(),
            });
        }
        // fill once per aggregate and typical
        let mut filled: BTreeMap<(ObjectId, String), kxproject::typical::Filled> = BTreeMap::new();
        for slot in &sheet.slots {
            let key = (slot.aggregate, slot.typical.clone());
            if !filled.contains_key(&key) {
                let typical = typicals.iter().find(|t| t.meta.id == slot.typical).ok_or_else(|| format!("Der Baustein «{}» gibt es nicht mehr.", slot.typical))?;
                filled.insert(key.clone(), project.fill_typical(cat, typical, slot.aggregate, &no_options)?);
            }
            let f = &filled[&key];
            let version = typicals.iter().find(|t| t.meta.id == slot.typical).map(|t| t.meta.version).unwrap_or(1);
            let part = f.parts.iter().find(|p| p.key == slot.part).ok_or_else(|| format!("Der Teil «{}» fehlt im Baustein «{}».", slot.part, slot.typical))?;
            let mut equipment = BTreeMap::new();
            if matches!(part.what, PartKind::Kit { .. } | PartKind::Feeder { .. }) {
                match project.equipment(cat, slot.aggregate) {
                    Ok(Some(c)) => {
                        for (key, value) in [("protection", c.protection), ("switching", c.switching), ("cable", c.cable)] {
                            if !value.is_empty() && (key == "cable" || matches!(part.what, PartKind::Kit { .. })) {
                                equipment.insert(key.into(), value);
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(why) => return Err(format!("{}: {why}", slot.aggregate.code())),
                }
            }
            out.steps.push(Step::Part {
                equipment,
                sheet: sheet.number,
                x: slot.x,
                what: part.what.clone(),
                texts: part.texts.clone(),
                article: part.article.clone(),
                signal: part.signal.clone(),
                channel: part.channel,
                origin: Origin { aggregate: slot.aggregate, typical: slot.typical.clone(), version, part: slot.part.clone() },
            });
        }
        for (key, f) in &filled {
            for u in f.unfilled.iter().filter(|u| sheet.slots.iter().any(|s| s.aggregate == key.0 && s.typical == key.1 && s.part == u.part)) {
                out.gaps.push(Gap { aggregate: key.0, typical: key.1.clone(), part: u.part.clone(), field: u.field.clone(), why: u.why.clone() });
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "generate_tests.rs"]
mod tests;
