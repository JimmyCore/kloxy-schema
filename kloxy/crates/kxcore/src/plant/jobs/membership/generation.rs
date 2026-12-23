//! Materialise a requested assembly only in a disposable copy of a blank sheet.
use super::super::{
    starter::examples::{self, Family},
    Workspace,
};
use super::{local_path, ProjectDraft};
use serde_json::Value;
use std::path::PathBuf;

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
        let (_, selected) = members.iter().find(|(id, _)| id.as_u32() == drawing).ok_or("Zeichnung fehlt.")?;
        if members.iter().count() != 1 || self.inputs.len() != 1 || !selected.article_mappings.is_empty() {
            return Err("Neues Projekt mit einem leeren Schema erforderlich.".into());
        }
        let relative = local_path(&selected.file())?;
        let input = self.inputs.get(&relative).ok_or("Zeichnungsquelle fehlt.")?;
        let source = &input.source;
        if source.join(kxadapter::ewf::LINK_FILE).try_exists().map_err(|e| e.to_string())? {
            return Err("Verknüpfte Quelle geschützt.".into());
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
            Ok((cold.draft, Generated { relative, files, revision, result }))
        })?;
        self.check()?;
        self.draft = project;
        let result = output.result.clone();
        self.generated = Some(output);
        Ok(result)
    }
}
