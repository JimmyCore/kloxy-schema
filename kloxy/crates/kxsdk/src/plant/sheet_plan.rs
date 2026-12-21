//! Planning the sheets of a project from its engineering model: which sheets there are, under which numbers, and where on
//! them every part of every aggregate's typical stands. No sheet is read or written: the plan is data, the same model, the
//! same typicals and the same structure give the same plan, and the generator draws it.
//!
//! Order never follows the order the model holds its objects in: plants go by their code, aggregates by their tag, both
//! in natural order (`H2` before `H12`).

use crate::standard::sheet_structure::{PartTarget, SheetRole, SheetStructure};
use crate::wiring::group::{kit_width, FEEDER_WIDTH};
use crate::wiring::kits::KITS;
use kxcatalog::{PartKind, Typical};
use kxproject::{ObjectId, Project};
use std::collections::BTreeMap;

/// One part of a typical on a sheet.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Slot {
    pub aggregate: ObjectId,
    /// id of the typical
    pub typical: String,
    /// key of the part in the typical
    pub part: String,
    /// left edge on the sheet
    pub x: f64,
    pub width: f64,
}

/// A sheet to make.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PlannedSheet {
    pub number: i64,
    pub title: String,
    /// code of the plant (`H12`); empty on a project sheet
    pub plant: String,
    /// place of the plant's cabinet (`SGK01`); empty when it has none
    pub place: String,
    pub role: SheetRole,
    /// sheet template under `Vorlagen/`; empty: the company's form
    pub template: String,
    pub slots: Vec<Slot>,
}

/// An aggregate the plan cannot place.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Unplaced {
    pub aggregate: ObjectId,
    /// `H12.PU001`
    pub tag: String,
    pub why: String,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Plan {
    pub sheets: Vec<PlannedSheet>,
    pub unplaced: Vec<Unplaced>,
}

/// Width a part takes in a row when nothing better is known: a package by its cores, a field feeder by its fixed width.
pub fn default_width(part: &PartKind) -> f64 {
    match part {
        PartKind::Kit { name } => KITS.iter().position(|k| k.name.eq_ignore_ascii_case(name.trim())).map(kit_width).unwrap_or(120.0),
        PartKind::Feeder { .. } => FEEDER_WIDTH,
        PartKind::Macro { .. } => 200.0,
        PartKind::Symbol { .. } => 80.0,
    }
}

fn target_of(part: &PartKind) -> PartTarget {
    match part {
        PartKind::Kit { .. } => PartTarget::Kit,
        PartKind::Feeder { .. } => PartTarget::Feeder,
        PartKind::Macro { .. } => PartTarget::Macro,
        PartKind::Symbol { .. } => PartTarget::Symbol,
    }
}

/// Text in natural order: runs of digits compare as numbers.
pub fn natural_key(s: &str) -> Vec<(bool, String, u64)> {
    let mut out = Vec::new();
    let mut digits = String::new();
    let mut letters = String::new();
    let flush = |digits: &mut String, letters: &mut String, out: &mut Vec<(bool, String, u64)>| {
        if !letters.is_empty() {
            out.push((false, std::mem::take(letters), 0));
        }
        if !digits.is_empty() {
            out.push((true, String::new(), std::mem::take(digits).parse().unwrap_or(0)));
        }
    };
    for c in s.chars() {
        if c.is_ascii_digit() {
            if !letters.is_empty() {
                flush(&mut digits, &mut letters, &mut out);
            }
            digits.push(c);
        } else {
            if !digits.is_empty() {
                flush(&mut digits, &mut letters, &mut out);
            }
            letters.push(c);
        }
    }
    flush(&mut digits, &mut letters, &mut out);
    out
}

/// The numbers of one run of sheets: the next free one at or after the cursor, never one of `taken`.
struct Numbers<'a> {
    next: i64,
    taken: &'a [i64],
    /// first number that is no longer allowed
    end: i64,
}

impl Numbers<'_> {
    fn take(&mut self, what: &str) -> Result<i64, String> {
        while self.taken.contains(&self.next) {
            self.next += 1;
        }
        if self.next >= self.end {
            return Err(format!("{what} braucht mehr Blattnummern, als zur Verfügung stehen (bis {}).", self.end - 1));
        }
        self.next += 1;
        Ok(self.next - 1)
    }
}

/// Plans the sheets of `project`: the project sheets, then per plant its sheets, with the parts of the typical of every
/// aggregate in order on the sheet their kind goes on. `taken` are numbers of sheets that exist and stay (drawn by hand);
/// `width` says how wide a part is. An aggregate with no typical, or with a part no sheet is named for, is listed in
/// `unplaced` and does not stop the plan.
pub fn plan_sheets(project: &Project, typicals: &[Typical], st: &SheetStructure, taken: &[i64], width: &dyn Fn(&PartKind) -> f64) -> Result<Plan, String> {
    plan_selected(project, typicals, st, taken, width, |_| true)
}

/// Keep project-wide numbering stable while drawing only the selected owners.
pub fn plan_selected(project: &Project, typicals: &[Typical], st: &SheetStructure, taken: &[i64], width: &dyn Fn(&PartKind) -> f64, include: impl Fn(ObjectId) -> bool) -> Result<Plan, String> {
    let path = &st.paths;
    if ![path.grid, path.first_x, path.gap, path.right].iter().all(|n| n.is_finite()) || path.grid <= 0. || path.gap < 0. || path.first_x >= path.right {
        return Err("Blattgrenzen, Abstand oder Raster ungültig.".into());
    }
    let snap = |x: f64| (x / path.grid).ceil() * path.grid;
    let left = snap(path.first_x);
    let mut plan = Plan::default();
    let mut project_numbers = Numbers { next: st.first_sheet, taken, end: st.first_plant_sheet };
    for role in &st.project_roles {
        let rule = st.rule(*role).ok_or_else(|| format!("Die Blattart {role:?} hat keine Regel in der Blattstruktur."))?;
        plan.sheets.push(PlannedSheet {
            number: project_numbers.take("Das Projekt")?,
            title: rule.title.clone(),
            plant: String::new(),
            place: String::new(),
            role: *role,
            template: rule.template.clone(),
            slots: Vec::new(),
        });
    }

    let covered: BTreeMap<ObjectId, Option<String>> = project.typical_coverage(typicals).into_iter().map(|c| (c.aggregate, c.typical)).collect();
    let mut plants: Vec<(ObjectId, &kxproject::Plant)> = project.objects().plants.iter().map(|(id, p)| (ObjectId::Plant(id), p)).collect();
    plants.sort_by_key(|(_, p)| natural_key(&p.code));
    for (k, (plant_id, plant)) in plants.iter().enumerate() {
        if !include(*plant_id) {
            continue;
        }
        let base = st.first_plant_sheet + k as i64 * st.plant_block;
        let mut numbers = Numbers { next: base, taken, end: base + st.plant_block };
        let place = plant.cabinet.and_then(|c| project.objects().cabinets.get(c)).and_then(|c| project.objects().locations.get(c.location)).map(|l| l.code.clone()).unwrap_or_default();
        let label = |role: SheetRole| -> Result<(String, String), String> {
            let rule = st.rule(role).ok_or_else(|| format!("Die Blattart {role:?} hat keine Regel in der Blattstruktur."))?;
            Ok((format!("{} {} / {}", plant.code, plant.name, rule.title).replace("  ", " "), rule.template.clone()))
        };

        // what goes on which role, in the order of the aggregates
        let mut aggregates: Vec<(ObjectId, String, &kxproject::Aggregate)> = Vec::new();
        for (id, a) in project.objects().aggregates.iter() {
            if kxproject::ObjectId::from(a.plant) == *plant_id {
                aggregates.push((ObjectId::Aggregate(id), a.tag(), a));
            }
        }
        aggregates.sort_by_key(|(_, tag, _)| natural_key(tag));
        let mut wanted: BTreeMap<SheetRole, Vec<(ObjectId, String, String, f64)>> = BTreeMap::new();
        for (id, tag, _) in &aggregates {
            let name = format!("{}.{tag}", plant.code);
            let Some(tid) = covered.get(id).cloned().flatten() else {
                plan.unplaced.push(Unplaced { aggregate: *id, tag: name, why: "Kein Baustein zeichnet dieses Aggregat.".into() });
                continue;
            };
            let Some(typical) = typicals.iter().find(|t| t.meta.id == tid) else { continue };
            let options = BTreeMap::new();
            let parts = typical.parts_for(&options)?;
            // a part no sheet is named for leaves the whole aggregate to the planner, so a half circuit is not planned
            let roles: Vec<Option<SheetRole>> = parts.iter().map(|p| st.role_of(target_of(&p.what))).collect();
            if roles.iter().any(Option::is_none) {
                plan.unplaced.push(Unplaced { aggregate: *id, tag: name, why: format!("Für einen Teil des Bausteins «{}» ist kein Blatt in der Blattstruktur genannt.", typical.name) });
                continue;
            }
            for (part, role) in parts.iter().zip(roles.into_iter().flatten()) {
                wanted.entry(role).or_default().push((*id, tid.clone(), part.key.clone(), width(&part.what)));
            }
        }

        for role in &st.plant_roles {
            let items = wanted.remove(role).unwrap_or_default();
            let rule = st.rule(*role).ok_or_else(|| format!("Die Blattart {role:?} hat keine Regel in der Blattstruktur."))?;
            if items.is_empty() && !rule.always {
                continue;
            }
            let (title, template) = label(*role)?;
            let mut sheets: Vec<Vec<Slot>> = vec![Vec::new()];
            let mut x = left;
            // Keep the parts of an aggregate together whenever they fit a fresh sheet.
            for group in items.chunk_by(|a, b| a.0 == b.0) {
                let mut span = 0.;
                for (_, _, part, w) in group {
                    if !w.is_finite() || *w <= 0. || left + w > path.right {
                        return Err(format!("Bauteil {part} passt nicht auf das Blatt."));
                    }
                    span = snap(span) + w + path.gap;
                }
                let width = span - path.gap;
                if x > left && x + width > path.right && left + width <= path.right {
                    sheets.push(Vec::new());
                    x = left
                }
                for (aggregate, typical, part, w) in group {
                    if x + w > path.right {
                        sheets.push(Vec::new());
                        x = left
                    }
                    sheets.last_mut().expect("a sheet").push(Slot { aggregate: *aggregate, typical: typical.clone(), part: part.clone(), x, width: *w });
                    x = snap(x + w + path.gap);
                }
            }
            let many = sheets.len() > 1;
            for (i, slots) in sheets.into_iter().enumerate() {
                plan.sheets.push(PlannedSheet {
                    number: numbers.take(&format!("Die Anlage {}", plant.code))?,
                    title: if many { format!("{title} ({})", i + 1) } else { title.clone() },
                    plant: plant.code.clone(),
                    place: place.clone(),
                    role: *role,
                    template: template.clone(),
                    slots,
                });
            }
        }
        // parts that went on a role the plant has no sheet for are not lost: the structure is wrong, say so
        if let Some((role, _)) = wanted.into_iter().next() {
            return Err(format!("Die Anlage {} hat Teile für das Blatt {role:?}, aber die Blattstruktur führt dieses Blatt nicht unter den Anlageblättern.", plant.code));
        }
    }
    Ok(plan)
}

#[cfg(test)]
#[path = "sheet_plan_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
mod selection_tests {
    use super::*;
    use kxproject::{Edit, Object, Plant, Schematic};

    #[test]
    fn selected_owner_keeps_its_block_when_two_schematics_share_a_code() {
        let mut p = Project::new();
        let mut ids = Vec::new();
        for name in ["Alpha", "Beta"] {
            let Some(ObjectId::Schematic(id)) = p.apply(&Edit::Add(Object::Schematic(Schematic { name: name.into(), path: format!("{name}.ewf"), ..Default::default() }))).unwrap().new else {
                panic!()
            };
            let plant = Plant { name: name.into(), code: "H01".into(), schematic: Some(id), ..Default::default() };
            ids.push(p.apply(&Edit::Add(Object::Plant(plant))).unwrap().new.unwrap());
        }
        let st = SheetStructure::default();
        let all = plan_sheets(&p, &[], &st, &[], &default_width).unwrap();
        let selected = plan_selected(&p, &[], &st, &[], &default_width, |id| id == ids[1]).unwrap();
        let sheets: Vec<_> = selected.sheets.iter().filter(|s| s.plant == "H01").collect();
        assert!(!sheets.is_empty());
        assert!(sheets.iter().all(|s| s.title.contains("Beta") && all.sheets.contains(s)));
    }
}
