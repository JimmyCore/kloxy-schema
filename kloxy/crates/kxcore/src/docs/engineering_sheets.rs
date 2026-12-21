//! The sheets a project needs, planned from its engineering model, the typicals and the company's sheet structure.

use super::engineering_typicals::{company_files_dir, typicals_in};
use crate::base::settings::GENERATION_SHEET_STRUCTURE;
use crate::plant::principle::catalog_dir;
use crate::workspace::Document;
use kxadapter::ewf::macro_drawing;
use kxcatalog::{PartKind, Typical};
use kxkxp::drawing::Drawing;
use kxsdk::api::plant::generate::{script, Script};
use kxsdk::api::plant::sheet_plan::{default_width, plan_selected, Plan};

/// Width of a drawn part: the box of its drawing, or the default when the drawing cannot be read.
fn drawn_width(part: &PartKind) -> f64 {
    let PartKind::Macro { file } = part else { return default_width(part) };
    let folder = crate::base::settings::company_dir().join("Makros");
    let drawing = ["kxd", "ewd"].iter().map(|e| folder.join(format!("{file}.{e}"))).find(|p| p.is_file()).and_then(|p| {
        if p.extension().is_some_and(|e| e == "kxd") {
            Drawing::load(&p).ok()
        } else {
            macro_drawing(&p).ok()
        }
    });
    drawing.and_then(|d| d.bbox()).map(|b| (b[2] - b[0]).abs().max(1.0)).unwrap_or_else(|| default_width(part))
}

impl Document {
    pub(crate) fn generation_scope(&self, project: &kxproject::Project, plant: &kxproject::Plant) -> bool {
        let schematic = self.project.as_ref().map(|l| l.schematic);
        let cabinet = schematic.and_then(|id| project.objects().schematics.get(id)).and_then(|s| s.cabinet);
        crate::plant::plc::in_plc_scope(plant, schematic, cabinet)
    }

    pub(crate) fn generation_owner(&self, project: &kxproject::Project, code: &str) -> Result<kxproject::Id<kxproject::Plant>, String> {
        let id = project.point_plant(code, self.project.as_ref().map(|l| l.schematic)).map_err(|e| e.to_string())?.ok_or("Anlage fehlt.")?;
        project
            .objects()
            .plants
            .get(id)
            .filter(|p| p.code == code && self.generation_scope(project, p))
            .map(|_| id)
            .ok_or_else(|| format!("Anlage {code} gehört nicht zu diesem Schema oder Schaltschrank."))
    }

    /// The sheets to make for the open project and where every part of every aggregate stands on them. Changes nothing.
    pub fn engineering_sheet_plan(&self) -> Result<Plan, String> {
        let project = self.objects_project().ok_or("Kein Schema geöffnet.")?;
        let cat = kxcatalog::store::company(&catalog_dir());
        let typicals: Vec<Typical> = typicals_in(&cat, &company_files_dir()).into_iter().map(|(t, _)| t).collect();
        let structure = GENERATION_SHEET_STRUCTURE.value_in(self);
        plan_selected(&project, &typicals, &structure, &self.page_nums(), &drawn_width, |id| {
            let kxproject::ObjectId::Plant(p) = id else { return false };
            project.objects().plants.get(p).is_some_and(|x| self.generation_scope(&project, x))
        })
    }

    /// What generating plant `plant` (its code) draws: the sheets that do not exist yet and the parts of its typicals,
    /// with the placeholders filled. Changes nothing.
    pub fn engineering_script(&self, plant: &str) -> Result<Script, String> {
        self.engineering_script_with(plant, &[])
    }

    /// [`Self::engineering_script`] where the sheets numbered `keep` count as free: the plan gives them the numbers they
    /// had, and they are not made again.
    pub fn engineering_script_with(&self, plant: &str, keep: &[i64]) -> Result<Script, String> {
        let project = self.objects_project().ok_or("Kein Schema geöffnet.")?;
        let cat = kxcatalog::store::company(&catalog_dir());
        let plant = plant.trim().trim_start_matches('=');
        let owner = self.generation_owner(&project, plant)?;
        project.generation_requirements(owner)?;
        let mut gaps = std::collections::BTreeMap::new();
        let typicals: Vec<Typical> = super::engineering_typicals::with_recipes(&cat, &company_files_dir(), |kind, connection, msg| {
            gaps.insert((kind.to_owned(), connection.to_owned()), msg);
        })
        .into_iter()
        .map(|(t, _)| t)
        .collect();
        if !gaps.is_empty() {
            let scope = project.aggregate_ids(owner);
            for c in project.typical_coverage(&typicals) {
                if c.typical.is_none() && scope.contains(&c.aggregate) {
                    if let Some(e) = gaps.get(&(c.aggregate_type, c.connection)) {
                        return Err(format!("{} · {e}", c.tag));
                    }
                }
            }
        }
        let structure = GENERATION_SHEET_STRUCTURE.value_in(self);
        let taken = self.page_nums();
        let free: Vec<i64> = taken.iter().copied().filter(|n| !keep.contains(n)).collect();
        let plan = plan_selected(&project, &typicals, &structure, &free, &drawn_width, |id| id == kxproject::ObjectId::Plant(owner))?;
        if !plan.sheets.iter().any(|s| s.plant == plant) {
            return Err(format!("Die Anlage «{plant}» gibt es im Projekt nicht."));
        }
        let mut script = script(&project, &cat, &typicals, &plan, plant, &taken)?;
        let circuits = reviewed_circuits(&catalog_dir().join("Verbindungen"))?;
        if !circuits.is_empty() {
            let scope = project.objects().plants.iter().filter(|(_, p)| self.generation_scope(&project, p)).flat_map(|(id, _)| project.aggregate_ids(id)).collect();
            script.composition = kxsdk::api::plant::assembly::compose(&project, &typicals, &scope, plant, &circuits);
            for (part, why) in &script.composition.blocked {
                script.gaps.push(kxsdk::api::plant::generate::Gap {
                    aggregate: kxproject::ObjectId::Plant(owner),
                    typical: String::new(),
                    part: part.clone(),
                    field: "connection".into(),
                    why: why.clone(),
                });
            }
        }
        Ok(script)
    }
}

fn reviewed_circuits(dir: &std::path::Path) -> Result<Vec<kxsdk::api::plant::assembly::Circuit>, String> {
    let files = match std::fs::read_dir(dir) {
        Ok(files) => files,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
    };
    let mut links = Vec::new();
    for file in files {
        let path = file.map_err(|e| e.to_string())?.path();
        if path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".circuit.json")) {
            let data = std::fs::read(&path).map_err(|e| e.to_string())?;
            let mut circuits: Vec<kxsdk::api::plant::assembly::Circuit> = serde_json::from_slice(&data).map_err(|e| format!("{} · {e}", path.display()))?;
            links.append(&mut circuits);
        }
    }
    Ok(links)
}
