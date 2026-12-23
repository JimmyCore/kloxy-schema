//! Portable CH profile edits. Only the reviewed project copy receives the new pins.
use super::{local_path, ProjectDraft};
use crate::base::settings::admin::{Pin, PIN_KEY};
use kxsdk::api::standard::{drawing::Standard, sheet_structure::SheetStructure};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    name: String,
    version: u32,
    layout: String,
    naming: Option<String>,
    first_plant_sheet: Option<i64>,
    plant_block: Option<i64>,
    #[serde(default)]
    titles: BTreeMap<String, String>,
    #[serde(default)]
    typicals: BTreeMap<String, String>,
    terminal_insert: Option<kxmodel::placing::TerminalInsert>,
    terminal_tolerance: Option<f64>,
    exception: Option<String>,
}

impl Profile {
    fn build(&self) -> Result<Standard, String> {
        let mut standard: Standard = serde_json::from_str(include_str!("../starter/standard.json")).map_err(|e| e.to_string())?;
        if self.name.trim().is_empty() || self.name == standard.name || self.version == 0 {
            return Err("Firmenprofil und Version fehlen.".into());
        }
        let key = super::super::STRUCTURE;
        let mut structure: SheetStructure = match self.layout.as_str() {
            "standard" => serde_json::from_value(standard.values[key].clone()),
            "compact" => serde_json::from_str(include_str!("../starter/compact.json")),
            _ => return Err("Unbekannte Blattvorlage.".into()),
        }
        .map_err(|e| e.to_string())?;
        if let Some(n) = self.first_plant_sheet {
            structure.first_plant_sheet = n
        }
        if let Some(n) = self.plant_block {
            structure.plant_block = n
        }
        if structure.first_plant_sheet < structure.first_sheet + structure.project_roles.len() as i64
            || structure.plant_block < structure.plant_roles.len() as i64
            || structure.first_plant_sheet > 1_000_000
            || structure.plant_block > 10000
        {
            return Err("Blattbereiche überlappen oder sind zu gross.".into());
        }
        for (role, title) in &self.titles {
            let rule = structure.rules.iter_mut().find(|r| json!(r.role) == *role).ok_or("Blattrolle fehlt.")?;
            if title.trim().is_empty() {
                return Err("Blatttitel fehlt.".into());
            }
            rule.title.clone_from(title);
        }
        standard.values.insert(key.into(), json!(structure));
        standard.name.clone_from(&self.name);
        standard.version = self.version;
        if let Some(id) = &self.naming {
            if kxmodel::designation::Profile::from_id(id).id() != id {
                return Err("Kennzeichenprofil fehlt.".into());
            }
            standard.tag_profile.clone_from(id);
        }
        standard.terminal_insert = self.terminal_insert;
        if let Some(t) = self.terminal_tolerance {
            if t <= 0.0 || t > standard.terminal_tolerance || self.exception.as_ref().is_none_or(|s| s.trim().is_empty()) {
                return Err("Nur begründete strengere Toleranz erlaubt.".into());
            }
            standard.terminal_tolerance = t;
        }
        Ok(standard)
    }
}

impl ProjectDraft {
    pub fn profile(mut self, input: Value, publish: Option<(&Path, &str)>) -> Result<Value, String> {
        let spec: Profile = serde_json::from_value(input.clone()).map_err(|e| e.to_string())?;
        let mut standard = spec.build()?;
        let mut typicals = BTreeMap::new();
        if !spec.typicals.is_empty() {
            let catalog = kxcatalog::Catalog::open(&crate::plant::principle::catalog_dir());
            for (role, id) in &spec.typicals {
                let t = catalog.typical(id).filter(|t| t.meta.status == kxcatalog::Status::Released && !role.trim().is_empty()).ok_or("Freigegebenes Typikal fehlt.")?;
                typicals.insert(role, json!(t));
            }
        }
        standard.values.insert("company.typicals".into(), json!(typicals));
        standard.values.insert("company.source".into(), json!(spec));
        let mut head = self.draft.head().clone();
        let old = json!({"name":head.standard_profile,"version":head.standard_version});
        head.standard_profile.clone_from(&standard.name);
        head.standard_version = standard.version.to_string();
        self.draft.apply(&kxproject::Edit::SetHead(head)).map_err(|e| e.to_string())?;
        let mut affected = Vec::new();
        let mut updates = Vec::new();
        for (id, drawing) in self.draft.objects().schematics.iter() {
            let relative = local_path(&drawing.file())?;
            let folder = kxkxp::Folder::open(&self.inputs.get(&relative).ok_or("Quelle fehlt.")?.source).map_err(|e| e.to_string())?;
            let p = &folder.data.project;
            let prior = p.settings.get(PIN_KEY).cloned().map(serde_json::from_value::<Pin>).transpose().map_err(|e| e.to_string())?;
            let mut pin = prior.clone().unwrap_or_else(|| Pin { standard: standard.clone(), version: standard.version, date: String::new(), declined: 0, profile: None, files: BTreeMap::new() });
            let changed = prior.as_ref().is_none_or(|old| kxkxp::io::canonical(&old.standard) != kxkxp::io::canonical(&standard));
            if let Some(previous) = &prior {
                if previous.standard.name == standard.name && previous.version == standard.version && changed {
                    return Err("Versionskonflikt.".into());
                }
                if !previous.standard.locks.is_empty() || previous.standard.terminal_insert_locked {
                    return Err("Gesperrter Firmenstandard.".into());
                }
            }
            if changed {
                pin.date = kxmodel::form::today();
                pin.standard = standard.clone();
                pin.version = standard.version;
                pin.declined = 0;
                updates.push((relative, pin.to_json()));
            }
            affected.push(json!({"drawing":id.as_u32(),"sheets":p.sheets.iter().map(|s|s.number).collect::<Vec<_>>(),"devices":folder.data.devices.len(),"previous":prior.and_then(|v|v.standard.values.get("company.source").cloned()),"localLayout":p.settings.get(super::super::STRUCTURE)}));
        }
        let report =
            json!({"before":old,"profile":spec,"effective":standard,"affected":affected,"changes":updates.len(),"locked":["check_grid","check_wires","check_terminals"],"source":"Kloxy Schema CH 1"});
        let mut outputs = Vec::new();
        let file = self.file.file_name().ok_or("Datei fehlt.")?;
        let mut result = self.review_staged(&input, report, publish, |stage| {
            for (relative, pin) in updates {
                let dir = stage.join(relative);
                let mut folder = kxkxp::Folder::open(&dir).map_err(|e| e.to_string())?;
                folder.data.project.settings.insert(PIN_KEY.into(), pin.clone());
                if let Some(id) = &spec.naming {
                    folder.data.project.tag_profile.clone_from(id)
                }
                folder.save().map_err(|e| e.to_string())?;
                drop(folder);
                let reopened = kxadapter::native::open_kxs(&dir, None)?;
                let actual = reopened.folder.data.project.settings.get(PIN_KEY).ok_or("Bindung fehlt.")?;
                if kxkxp::io::canonical(actual) != kxkxp::io::canonical(&pin) {
                    return Err("Profilprüfung fehlgeschlagen.".into());
                }
            }
            outputs = Self::open(&stage.join(file))?.dependent_lists(true)?;
            Ok(())
        })?;
        if publish.is_some() {
            result["outputs"] = json!(outputs);
        }
        Ok(result)
    }
}
