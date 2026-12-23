//! Portable recovery for native project copies. Index entries never contain
//! host paths. One immutable blob per distinct native file, shared by revisions.
use super::{io, local_path, ProjectDraft};
use kxkxp::io::{folder_files, is_format_file, put_folder_files, read_limited};
use kxproject::Project;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    project: String,
    drawings: BTreeMap<String, BTreeMap<String, String>>,
}
type Index = Vec<Snapshot>;

fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn directory(file: &Path) -> PathBuf {
    file.with_extension("kxp.history")
}

fn read(dir: &Path, name: &str) -> Result<Vec<u8>, String> {
    let file = dir.join(name);
    if file.canonicalize().map_err(io)? != file {
        return Err("Externer Verlaufspfad.".into());
    }
    read_limited(&file).map_err(io)
}

fn load(dir: &Path) -> Result<Index, String> {
    if !dir.try_exists().map_err(io)? {
        return Ok(vec![]);
    }
    let snapshots: Index = serde_json::from_slice(&read(dir, "index.json")?).map_err(|e| e.to_string())?;
    for snapshot in &snapshots {
        for path in snapshot.drawings.keys() {
            local_path(path)?;
        }
        for names in snapshot.drawings.values() {
            if names.keys().any(|n| !is_format_file(n)) {
                return Err("Ungültige Zeichnungsdatei.".into());
            }
        }
        if snapshot.blobs().any(|s| s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit())) {
            return Err("Ungültige Versionskennung.".into());
        }
    }
    Ok(snapshots)
}

fn blob(dir: &Path, id: &str) -> Result<Vec<u8>, String> {
    let data = read(dir, id)?;
    if digest(&data) != id {
        return Err("Beschädigter Projektverlauf.".into());
    }
    Ok(data)
}

fn store(dir: &Path, data: &[u8]) -> Result<String, String> {
    let id = digest(data);
    let path = dir.join(&id);
    if !path.try_exists().map_err(io)? {
        fs::write(path, data).map_err(io)?;
    }
    Ok(id)
}

impl Snapshot {
    fn id(&self) -> Result<String, String> {
        Ok(digest(&serde_json::to_vec(self).map_err(|e| e.to_string())?))
    }
    fn blobs(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.project).chain(self.drawings.values().flat_map(|d| d.values()))
    }
    fn capture(file: &Path, dir: &Path, expected: &Project) -> Result<Self, String> {
        let raw = read_limited(file).map_err(io)?;
        let project = Project::from_text(std::str::from_utf8(&raw).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        if &project != expected {
            return Err("Projekt inzwischen geändert.".into());
        }
        let root = file.parent().ok_or("Projektordner fehlt.")?.canonicalize().map_err(io)?;
        let mut drawings = BTreeMap::new();
        for (_, drawing) in project.objects().schematics.iter() {
            let path = root.join(local_path(&drawing.file())?);
            super::validate_files(&path)?;
            let mut files = BTreeMap::new();
            for (name, bytes) in folder_files(&path).map_err(io)? {
                files.insert(name, store(dir, &bytes)?);
            }
            drawings.insert(drawing.file(), files);
        }
        Ok(Self { project: store(dir, &raw)?, drawings })
    }
}

fn transfer(source: &Path, destination: &Path, index: &Index) -> Result<(), String> {
    fs::create_dir(destination).map_err(io)?;
    for id in index.iter().flat_map(Snapshot::blobs).collect::<BTreeSet<_>>() {
        fs::write(destination.join(id), blob(source, id)?).map_err(io)?;
    }
    Ok(())
}
fn write(dir: &Path, index: &Index) -> Result<(), String> {
    let raw = serde_json::to_vec(index).map_err(|e| e.to_string())?;
    if raw.len() > kxkxp::io::MAX_FILE_BYTES {
        return Err("Verlauf zu gross.".into());
    }
    fs::write(dir.join("index.json"), raw).map_err(io)
}

impl ProjectDraft {
    pub(super) fn save_history(&self, copy: &Path) -> Result<(), String> {
        let source = directory(&self.file);
        let destination = directory(copy);
        let mut index = load(&source)?;
        if let Some(reviewed) = &self.reviewed_history {
            if &index.iter().map(Snapshot::id).collect::<Result<Vec<_>, _>>()? != reviewed {
                return Err("Projektverlauf inzwischen geändert.".into());
            }
        }
        transfer(&source, &destination, &index)?;
        for (file, expected) in [(&self.file as &Path, &self.original), (copy, &self.draft)] {
            let next = Snapshot::capture(file, &destination, expected)?;
            if index.last().map(Snapshot::id).transpose()?.as_ref() != Some(&next.id()?) {
                index.push(next);
            }
        }
        write(&destination, &index)
    }
    pub fn history(&self) -> Result<Vec<String>, String> {
        Self::saved_revisions(&self.file)
    }

    pub fn saved_revisions(file: &Path) -> Result<Vec<String>, String> {
        let file = file.canonicalize().map_err(io)?;
        if !file.extension().is_some_and(|v| v.eq_ignore_ascii_case("kxp")) {
            return Err("KXP erwartet.".into());
        }
        load(&directory(&file))?.iter().map(Snapshot::id).collect()
    }

    /// Recovery is independent of the current drawing bytes. Publish only after
    /// every file matches its recorded digest and the native reader reopens it.
    pub fn restore(file: &Path, id: &str, target: &Path) -> Result<PathBuf, String> {
        let file = file.canonicalize().map_err(io)?;
        if !file.extension().is_some_and(|s| s.eq_ignore_ascii_case("kxp")) {
            return Err("KXP erwartet.".into());
        }
        let name = file.file_name().ok_or("Projektname fehlt.")?;
        let parent = target.parent().ok_or("Ziel fehlt.")?.canonicalize().map_err(io)?;
        if target.try_exists().map_err(io)? || parent.starts_with(file.parent().ok_or("Projektordner fehlt.")?) {
            return Err("Neuen Zielordner wählen.".into());
        }
        let source = directory(&file);
        let index = load(&source)?;
        let snapshot = index.iter().find(|s| s.id().as_deref() == Ok(id)).ok_or("Version fehlt.")?;
        kxadapter::native::publish_import(target, |stage| {
            let copy = stage.join(name);
            let dest = directory(&copy);
            let recovered = vec![Snapshot { project: snapshot.project.clone(), drawings: snapshot.drawings.clone() }];
            transfer(&source, &dest, &recovered)?;
            write(&dest, &recovered)?;
            fs::write(&copy, blob(&source, &snapshot.project)?).map_err(io)?;
            let original = Project::read(&copy).map_err(|e| e.to_string())?;
            if original.objects().schematics.len() != snapshot.drawings.len() {
                return Err("Unvollständige Zeichnungsliste.".into());
            }
            for (_, drawing) in original.objects().schematics.iter() {
                let mut files = BTreeMap::new();
                for (name, key) in snapshot.drawings.get(&drawing.file()).ok_or("Zeichnung fehlt.")? {
                    files.insert(name.clone(), blob(&source, key)?);
                }
                put_folder_files(&stage.join(local_path(&drawing.file())?), &files).map_err(io)?;
            }
            ProjectDraft::open(&copy)?;
            Ok(())
        })?;
        Ok(target.join(name))
    }
}
