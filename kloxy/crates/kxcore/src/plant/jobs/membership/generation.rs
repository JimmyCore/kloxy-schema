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

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PortLabel {
    key: String,
    port: String,
    point: String,
    text: String,
}

/// Only label a point that belongs to this generated device and its named signal pin.
fn label_points(project: &mut Project, groups: &[kxproject::AssemblyGroup], labels: &[PortLabel], repeat: bool) -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for label in labels {
        if label.text.trim().is_empty() || label.text.chars().count() > 80 || label.text.chars().any(char::is_control) || !seen.insert(&label.point) {
            return Err("Ungültige oder doppelte Punktbeschriftung.".into());
        }
        let mut candidates = groups.iter().flat_map(|g| g.devices.iter().map(move |d| (g, d))).filter(|(_, d)| d.key == label.key && d.pins.contains_key(&label.port));
        let Some((group, device)) = candidates.next() else { return Err("Anschluss fehlt.".into()) };
        if candidates.next().is_some() || !group.points.contains(&label.point) {
            return Err("Zuordnung prüfen.".into());
        }
        let (id, mut point) = {
            let objects = project.objects();
            let mut points =
                objects.data_points.iter().filter(|(_, p)| p.aggregate == device.tag && objects.plants.get(p.plant).is_some_and(|a| a.code == group.plant && p.key(&a.code) == label.point));
            let (id, p) = points.next().ok_or("Punkt fehlt.")?;
            let code = p.code();
            let pin = match (p.io, device.tag.as_str(), code.as_str()) {
                (kxproject::IoKind::Bus, _, _) => "BUS",
                (_, "MV001", "X01") => "U",
                _ => code.get(..1).ok_or("Punktfunktion fehlt.")?,
            };
            if points.next().is_some() || pin != label.port || (repeat && p.text != label.text) {
                return Err("Punkt oder Anschluss geändert.".into());
            }
            (id, p.clone())
        };
        if !repeat {
            point.text.clone_from(&label.text);
            project.apply(&Edit::Set(id.into(), Object::DataPoint(point))).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

impl ProjectDraft {
    pub(super) fn generate(&mut self, drawing: u32, family: Family, title: &str, labels: &[PortLabel]) -> Result<Value, String> {
        if labels.len() > 64 || title.trim().is_empty() || title.chars().count() > 40 || title.chars().any(char::is_control) || self.generated.is_some() {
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
            label_points(&mut current, &origin.groups, labels, true)?;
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
            label_points(&mut project, &origin.groups, labels, false)?;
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
