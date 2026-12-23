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
fn label_points(project: &mut Project, origin: &mut AssemblyOrigin, labels: &[PortLabel], repeat: bool) -> Result<(kxproject::Delta, Vec<Value>), String> {
    let mut delta = kxproject::Delta::default();
    let mut changes = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for label in labels {
        if label.text.trim().is_empty() || label.text.chars().count() > 80 || label.text.chars().any(char::is_control) || !seen.insert(&label.point) {
            return Err("Ungültige oder doppelte Punktbeschriftung.".into());
        }
        let mut candidates = origin.groups.iter().flat_map(|g| g.devices.iter().map(move |d| (g, d))).filter(|(_, d)| d.key == label.key && d.pins.contains_key(&label.port));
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
            if points.next().is_some() || pin != label.port {
                return Err("Punkt oder Anschluss geändert.".into());
            }
            (id, p.clone())
        };
        let base = origin.labels.get(&label.point);
        if repeat && base.is_none() && point.text != label.text {
            return Err("Generierter Ausgangswert fehlt.".into());
        }
        if repeat && base.is_some_and(|s| s != &point.text && s != &label.text) && point.text != label.text {
            return Err("Beschriftung beidseitig geändert.".into());
        }
        let keep = repeat && base == Some(&label.text) && point.text != label.text;
        if repeat && (point.text != label.text || base.is_some_and(|s| s != &label.text)) {
            changes.push(json!({"key":label.key,"point":label.point,"port":label.port,"base":base,"current":point.text,"requested":label.text,"protected":keep}));
        }
        if !repeat || base.is_some() {
            origin.labels.insert(label.point.clone(), label.text.clone());
        }
        if !keep && point.text != label.text {
            point.text.clone_from(&label.text);
            delta = delta.then(project.apply(&Edit::Set(id.into(), Object::DataPoint(point))).map_err(|e| e.to_string())?.delta);
        }
    }
    Ok((delta, changes))
}

/// Bind the generated field interfaces without claiming ownership of their coordinates.
fn interfaces(workspace: &Workspace, origin: &AssemblyOrigin) -> Result<String, String> {
    let mut entries = Vec::new();
    for group in &origin.groups {
        let model = workspace.doc.model(group.field).ok_or("Feldblatt fehlt.")?;
        for d in &model.devices {
            for p in &d.pins {
                entries.push((group.field, d.placement.map(|id| id.as_i64()), p.id.as_u32(), p.name.clone()));
            }
        }
        for entry in &group.devices {
            let mut devices = model.devices.iter().filter(|d| d.placement.map(|p| p.as_i64()) == Some(entry.placement));
            let device = devices.next().ok_or("Bauteil fehlt.")?;
            if devices.next().is_some() || device.pins.len() != entry.pins.len() || device.pins.iter().any(|pin| entry.pins.get(&pin.name) != Some(&i64::from(pin.id.as_u32()))) {
                return Err("Anschlüsse geändert.".into());
            }
        }
    }
    entries.sort();
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(&entries).map_err(|e| e.to_string())?)))
}

impl ProjectDraft {
    pub(super) fn generate(&mut self, drawing: u32, family: Family, title: &str, labels: &[PortLabel]) -> Result<(Value, kxproject::Delta), String> {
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
            let files = kxkxp::io::folder_files(source).map_err(|e| e.to_string())?;
            let manual = origin.drawing != drawing_fingerprint(&files);
            let mut current = self.draft.clone();
            let mut member = selected.clone();
            let mut next = origin.clone();
            if manual {
                if labels.is_empty() {
                    return Err("Bestehende Änderungen geschützt.".into());
                }
                if origin.interfaces.is_empty() || interfaces(&Workspace::open(source), origin)? != origin.interfaces {
                    return Err("Schnittstellen geändert.".into());
                }
            }
            let mut unmarked = member.clone();
            unmarked.assembly = None;
            current.apply(&Edit::Set(id.into(), Object::Schematic(unmarked))).map_err(|e| e.to_string())?;
            if labels.is_empty() && origin.project != project_fingerprint(&current, origin)? {
                return Err("Bestehende Änderungen geschützt.".into());
            }
            let (mut delta, changes) = label_points(&mut current, &mut next, labels, true)?;
            let mut result = json!({"title":title,"groups":origin.groups,"verified":false});
            if !changes.is_empty() || manual {
                result["regeneration"] = json!({"changes":changes,"drawingPreserved":manual,"templateVersion":origin.version});
            }
            if next != *origin || !delta.is_empty() {
                next.project = project_fingerprint(&current, &next)?;
                member.assembly = Some(next);
                let mut staged = self.draft.clone();
                if staged.reapply(&delta).map_err(|e| e.to_string())?.kept != 0 {
                    return Err("Projektkonflikt.".into());
                }
                delta = delta.then(staged.apply(&Edit::Set(id.into(), Object::Schematic(member))).map_err(|e| e.to_string())?.delta);
                self.check()?;
                self.draft = staged;
            } else {
                self.check()?;
            }
            return Ok((result, delta));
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
                interfaces: String::new(),
                labels: Default::default(),
                version: TEMPLATE_VERSION,
                title: title.into(),
                project: String::new(),
                drawing: drawing_fingerprint(&files),
                groups: serde_json::from_value(result["groups"].clone()).map_err(|e| e.to_string())?,
            };
            origin.interfaces = interfaces(&Workspace::open(&dir), &origin)?;
            for (_, p) in project.objects().data_points.iter() {
                let plant = project.objects().plants.get(p.plant).ok_or("Anlage fehlt.")?;
                let key = p.key(&plant.code);
                if origin.groups.iter().any(|g| g.points.contains(&key)) {
                    origin.labels.insert(key, p.text.clone());
                }
            }
            label_points(&mut project, &mut origin, labels, false)?;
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
        Ok((result, Default::default()))
    }
}
