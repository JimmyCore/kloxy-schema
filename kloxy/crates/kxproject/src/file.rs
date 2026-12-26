//! The project file `<Name>.kxp`: canonical JSON text (the same project gives the same bytes), written atomically,
//! checked against the invariants when read. And the search that finds the project of a schematic: upward from the
//! schematic's folder, the first project that lists it.

mod save;
use crate::edit::Holder;
use crate::kinds::Tables;
use crate::{invariants, AttributeDef, EditError, Head, Id, Project, Schematic, Value};
pub(crate) use save::Revision;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Extension of a project file.
pub const EXTENSION: &str = "kxp";
/// Version of the file format this build writes and reads.
const FORMAT: u32 = 2;

/// Why a project file could not be read. German, for the user.
#[derive(Debug)]
pub enum FileError {
    Io(PathBuf, std::io::Error),
    /// not a project file of this format
    Text(String),
    /// written by a newer kloxy
    Newer(u32),
    /// readable, but it breaks a rule of the project
    Broken(EditError),
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileError::Io(p, e) => write!(f, "{} ist nicht lesbar: {e}", p.display()),
            FileError::Text(e) => write!(f, "Keine lesbare Projektdatei: {e}"),
            FileError::Newer(v) => write!(f, "Die Projektdatei ist im Format {v} geschrieben; diese kloxy-Version liest bis Format {FORMAT}."),
            FileError::Broken(e) => write!(f, "Die Projektdatei verletzt eine Regel: {e}"),
        }
    }
}

impl std::error::Error for FileError {}

#[derive(Serialize)]
struct FileOut<'a> {
    format: u32,
    #[serde(skip_serializing_if = "crate::planning::Planning::empty")]
    planning: &'a crate::planning::Planning,
    head: &'a Head,
    objects: &'a Tables,
    values: Vec<ValueOut<'a>>,
}

#[derive(Serialize)]
struct ValueOut<'a> {
    on: Holder,
    attribute: Id<AttributeDef>,
    value: &'a Value,
}

#[derive(Deserialize)]
struct FileIn {
    format: u32,
    #[serde(default)]
    planning: crate::planning::Planning,
    #[serde(default)]
    head: Head,
    #[serde(default)]
    objects: Tables,
    #[serde(default)]
    values: Vec<ValueIn>,
}

#[derive(Deserialize)]
struct ValueIn {
    on: Holder,
    attribute: Id<AttributeDef>,
    value: Value,
}

impl Project {
    /// The project as the text of its file.
    pub fn to_text(&self) -> String {
        let values = self.values().map(|(on, attribute, value)| ValueOut { on, attribute, value }).collect();
        let file = FileOut { format: if self.planning.empty() { 1 } else { FORMAT }, planning: &self.planning, head: self.head(), objects: self.objects(), values };
        let mut text = serde_json::to_string_pretty(&file).expect("a project always serializes");
        text.push('\n');
        text
    }

    /// Reads the text of a project file. A project that breaks a rule is refused, never repaired silently.
    pub fn from_text(text: &str) -> Result<Project, FileError> {
        let probe: serde_json::Value = serde_json::from_str(text).map_err(|e| FileError::Text(e.to_string()))?;
        let format = probe.get("format").and_then(|f| f.as_u64()).ok_or_else(|| FileError::Text("«format» fehlt".into()))?;
        if format > u64::from(FORMAT) {
            return Err(FileError::Newer(u32::try_from(format).unwrap_or(u32::MAX)));
        }
        let file: FileIn = serde_json::from_value(probe).map_err(|e| FileError::Text(e.to_string()))?;
        debug_assert!(file.format <= FORMAT);
        let values = file.values.into_iter().map(|v| ((v.on, v.attribute), v.value)).collect();
        if file.format < 2 && !file.planning.empty() {
            return Err(FileError::Text("Planung benötigt Projektformat 2.".into()));
        }
        let mut p = Project::from_parts(file.head, file.objects, values);
        p.planning = file.planning;
        invariants::check(&p).map_err(FileError::Broken)?;
        Ok(p)
    }

    /// Reads a project file.
    pub fn read(path: &Path) -> Result<Project, FileError> {
        let text = std::fs::read_to_string(path).map_err(|e| FileError::Io(path.to_path_buf(), e))?;
        Self::from_file_text(path, &text)
    }

    /// Preserve the exact disk revision when the caller has already bounded the read.
    pub fn from_file_text(path: &Path, text: &str) -> Result<Project, FileError> {
        let mut project = Project::from_text(text)?;
        project.revision = Revision::loaded(path, text).map_err(|e| FileError::Io(path.to_path_buf(), e))?;
        Ok(project)
    }

    /// Writes the project file: first a temporary file beside it, then renamed, so a crash leaves the old file whole.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        self.revision.write(path, &self.to_text())
    }

    /// Undo file creation only while the file still belongs to the same saved revision.
    pub fn remove_if_unchanged(&self, path: &Path) -> std::io::Result<()> {
        self.revision.remove(path)
    }

    /// The schematic of this project at `file`, for a project file at `project_file`.
    pub fn schematic_at(&self, project_file: &Path, file: &Path) -> Option<Id<Schematic>> {
        let dir = project_file.parent().unwrap_or(Path::new("."));
        let want = same_file_key(file);
        self.objects().schematics.iter().find(|(_, s)| !s.file().is_empty() && same_file_key(&dir.join(s.file())) == want).map(|(id, _)| id)
    }
}

/// The project a schematic belongs to.
#[derive(Debug)]
pub struct Found {
    /// the project file
    pub file: PathBuf,
    pub project: Project,
    /// the schematic in it
    pub schematic: Id<Schematic>,
}

/// Searches upward from the folder of `schematic` for a project file that lists it; the nearest one wins. A project
/// file on the way that cannot be read is reported with its error, so the schematic does not open as if it had no
/// project.
pub fn find_project(schematic: &Path) -> Result<Option<Found>, FileError> {
    search_owners(schematic, false)
}

/// Explicit project jobs cannot choose an owner by filename or directory order.
pub fn unique_project(schematic: &Path) -> Result<Option<Found>, FileError> {
    search_owners(schematic, true)
}

fn search_owners(schematic: &Path, strict: bool) -> Result<Option<Found>, FileError> {
    let mut owner = None;
    let start = plain(schematic.canonicalize().unwrap_or_else(|_| schematic.to_path_buf()));
    for dir in start.ancestors().skip(1) {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case(EXTENSION))).collect();
        files.sort();
        for file in files {
            let project = Project::read(&file)?;
            if let Some(id) = project.schematic_at(&file, schematic) {
                if strict {
                    let key = same_file_key(schematic);
                    let ambiguous = project.objects().schematics.iter().any(|(other, s)| other != id && !s.file().is_empty() && same_file_key(&dir.join(s.file())) == key);
                    if ambiguous || owner.is_some() {
                        return Err(FileError::Text("Mehrdeutige Projektzuordnung.".into()));
                    }
                }
                owner = Some(Found { file, project, schematic: id });
                if !strict {
                    return Ok(owner);
                }
            }
        }
    }
    Ok(owner)
}

/// A path without the `\\?\` prefix Windows gives a canonical path, as the user knows it.
fn plain(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => p,
    }
}

/// A key that is the same for two spellings of one file: the real path when it exists, else the path with `/` and in
/// lower case (Windows compares names without case).
fn same_file_key(p: &Path) -> String {
    let real = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let mut key = String::new();
    for c in real.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if let Some(i) = key.rfind('/') {
                    key.truncate(i);
                }
            }
            c => {
                if !key.is_empty() && !key.ends_with('/') {
                    key.push('/');
                }
                key.push_str(&c.as_os_str().to_string_lossy().to_lowercase());
            }
        }
    }
    key
}
