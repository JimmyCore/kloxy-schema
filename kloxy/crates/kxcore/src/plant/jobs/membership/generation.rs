//! Materialise a requested assembly only in a disposable copy of a blank sheet.
use super::super::{
    starter::examples::{self, Family},
    Workspace,
};
use super::{local_path, ProjectDraft};
use kxproject::{AssemblyOrigin, Edit, Object, Project};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

const TEMPLATE_VERSION: u32 = 1;

fn drawing_fingerprint(files: &kxkxp::io::Files) -> String {
    let mut hash = Sha256::new();
    for (name, bytes) in files {
        for part in [name.as_bytes(), bytes.as_slice()] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
    }
    format!("{:x}", hash.finalize())
}

fn project_fingerprint(project: &Project, origin: &AssemblyOrigin) -> Result<String, String> {
    let request = serde_json::to_vec(&(&origin.template, origin.version, &origin.title, &origin.groups)).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", Sha256::new().chain_update(project.to_text()).chain_update(request).finalize()))
}

pub(super) struct Generated {
    pub relative: PathBuf,
    pub files: kxkxp::io::Files,
    pub revision: u64,
    pub result: Value,
}

impl ProjectDraft {
    pub(super) fn generate(&mut self, drawing: u32, family: Family, title: &str) -> Result<Value, String> {
        if title.trim().is_empty() || title.chars().count() > 40 || title.chars().any(char::is_control) || self.generated.is_some() {
            return Err("Ungültiger Zeichnungsauftrag.".into());
        }
        self.check()?;
        let members = &self.draft.objects().schematics;
        let (id, selected) = members.iter().find(|(id, _)| id.as_u32() == drawing).ok_or("Zeichnung fehlt.")?;
        if members.iter().count() != 1 || self.inputs.len() != 1 || !selected.article_mappings.is_empty() {
            return Err("Neues Projekt mit einem leeren Schema erforderlich.".into());
        }
        let relative = local_path(&selected.file())?;
        let input = self.inputs.get(&relative).ok_or("Zeichnungsquelle fehlt.")?;
        let source = &input.source;
        if source.join(kxadapter::ewf::LINK_FILE).try_exists().map_err(|e| e.to_string())? {
            return Err("Verknüpfte Quelle geschützt.".into());
        }
        let template = serde_json::to_value(family).map_err(|e| e.to_string())?.as_str().ok_or("Vorlage fehlt.")?.to_owned();
        if let Some(origin) = &selected.assembly {
            if origin.template != template || origin.title != title || origin.version != TEMPLATE_VERSION {
                return Err("Geänderter Auftrag erfordert einen Abgleich.".into());
            }
            let mut current = self.draft.clone();
            let mut unmarked = selected.clone();
            unmarked.assembly = None;
            current.apply(&Edit::Set(id.into(), Object::Schematic(unmarked))).map_err(|e| e.to_string())?;
            let files = kxkxp::io::folder_files(source).map_err(|e| e.to_string())?;
            if origin.project != project_fingerprint(&current, origin)? || origin.drawing != drawing_fingerprint(&files) {
                return Err("Bestehende Änderungen geschützt.".into());
            }
            self.check()?;
            return Ok(json!({"title":title,"groups":origin.groups,"verified":false}));
        }
        let filename = self.file.file_name().ok_or("Projekt fehlt.")?;
        let (project, output) = kxadapter::native::stage_import(&std::env::temp_dir().join("drawing"), false, |stage| {
            let file = stage.join(filename);
            self.draft.save(&file).map_err(|e| e.to_string())?;
            let dir = stage.join(&relative);
            let files = kxkxp::io::folder_files(source).map_err(|e| e.to_string())?;
            kxkxp::io::put_folder_files(&dir, &files).map_err(|e| e.to_string())?;
            if super::drawing_digest(&dir).map_err(super::io)? != input.revision {
                return Err("Zeichnungsquelle wurde geändert.".into());
            }
            let mut w = Workspace::open(&dir);
            if w.doc.project.as_ref().is_none_or(|p| p.project != self.draft) {
                return Err("Projektzuordnung fehlt.".into());
            }
            let folder = &mut w.doc.kloxy.as_mut().ok_or("Schema fehlt.")?.folder;
            let [sheet] = folder.data.project.sheets.as_slice() else {
                return Err("Nur ein leeres Startblatt ist erlaubt.".into());
            };
            if sheet.number != 1 || !folder.read(sheet.id).map_err(|e| e.to_string())?.items.is_empty() {
                return Err("Startblatt enthält Änderungen.".into());
            }
            let result = examples::generate(&mut w, family, title)?;
            w.save()?;
            drop(w);
            let cold = ProjectDraft::open(&file)?;
            let revision = cold.inputs.get(&relative).ok_or("Zeichnung fehlt.")?.revision;
            let files = kxkxp::io::folder_files(&dir).map_err(|e| e.to_string())?;
            let mut project = cold.draft;
            let mut origin = AssemblyOrigin {
                template,
                version: TEMPLATE_VERSION,
                title: title.into(),
                project: String::new(),
                drawing: drawing_fingerprint(&files),
                groups: serde_json::from_value(result["groups"].clone()).map_err(|e| e.to_string())?,
            };
            origin.project = project_fingerprint(&project, &origin)?;
            let mut member = project.objects().schematics.get(id).ok_or("Zeichnung fehlt.")?.clone();
            member.assembly = Some(origin);
            project.apply(&Edit::Set(id.into(), Object::Schematic(member))).map_err(|e| e.to_string())?;
            Ok((project, Generated { relative, files, revision, result }))
        })?;
        self.check()?;
        self.draft = project;
        let result = output.result.clone();
        self.generated = Some(output);
        Ok(result)
    }
}
