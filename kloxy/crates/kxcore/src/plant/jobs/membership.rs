//! Host-owned, copy-on-publish membership changes for native projects.
//! A script may refer to drawing ids. Only the host supplies paths.
mod articles;

/// Reuse the installation checks for local reviews of the currently loaded drawing.
pub(crate) fn verified_mappings(store: &dyn kxmodel::edit::Store, drawing: &kxproject::Schematic) -> std::collections::BTreeSet<kxmodel::PlacementId> {
    if drawing.article_mappings.is_empty() {
        return Default::default();
    }
    let catalog = kxcatalog::store::company(&crate::base::settings::catalog_dir());
    let index = articles::ArticleIndex::new(&catalog);
    drawing.article_mappings.iter().filter(|m| m.principle.is_some() && index.unique(&m.article).and_then(|p| articles::check_mapping(store, m, p)).is_ok()).map(|m| m.placement).collect()
}
mod decisions;
mod generation;
mod history;
mod inspect;
mod pack;
pub use pack::product_pack;
mod products;
mod profile;
mod review;
mod session;
mod studio;
use super::{drawing_digest, Project};
use kxproject::{Edit, Id, Object, ObjectId, Schematic, SchematicFormat};
pub use session::{NativeAccess, NativeJob};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
pub use studio::{ModulePreview, StudioModule};

#[derive(Clone)]
struct Input {
    standalone: bool,
    source: PathBuf,
    revision: u64,
}

pub struct ProjectDraft {
    file: PathBuf,
    original: Project,
    source_text: String,
    draft: Project,
    inputs: BTreeMap<PathBuf, Input>,
    reviewed_history: Option<Vec<String>>,
    generated: Option<generation::Generated>,
}

fn reserved(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT")).is_some_and(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
}

fn local_path(relative: &str) -> Result<PathBuf, String> {
    let parts = relative.split('/');
    if parts.clone().any(|p| p.eq_ignore_ascii_case("Project.kxp.history"))
        || !relative.to_ascii_lowercase().ends_with(".kxs")
        || parts.clone().any(|p| p.is_empty() || reserved(p) || p.trim() != p || p.ends_with('.') || p.contains(['\\', ':', '<', '>', '"', '|', '?', '*']) || p.chars().any(char::is_control))
    {
        return Err("Ungültiger relativer Zeichnungspfad.".into());
    }
    Ok(parts.collect())
}

fn check_label(name: &str) -> Result<(), String> {
    if name.is_empty() || name.trim() != name || name.chars().any(char::is_control) {
        return Err("Ungültiger Zeichnungsname.".into());
    }
    Ok(())
}

fn io(error: std::io::Error) -> String {
    error.to_string()
}

impl Input {
    fn read(path: &Path, standalone: bool) -> Result<Self, String> {
        let source = path.canonicalize().map_err(io)?;
        if !source.extension().is_some_and(|s| s.eq_ignore_ascii_case("kxs")) {
            return Err("KXS erwartet.".into());
        }
        validate_files(&source)?;
        let revision = drawing_digest(&source).map_err(io)?;
        kxadapter::native::open_kxs(&source, None)?;
        Ok(Self { source, revision, standalone })
    }
    fn check(&self) -> Result<(), String> {
        validate_files(&self.source)?;
        if drawing_digest(&self.source).map_err(io)? != self.revision {
            return Err("Zeichnung inzwischen geändert.".into());
        }
        Ok(())
    }
}

// A drawing may have sidecars. Copy only native format files. Reject links
// before the native reader follows them, including the sheets directory.
pub(super) fn validate_files(dir: &Path) -> Result<(), String> {
    let check = |path: &Path| -> Result<(), String> {
        if path.canonicalize().map_err(io)? != path {
            return Err("Externe Zeichnungsverknüpfung.".into());
        }
        Ok(())
    };
    check(dir)?;
    for entry in fs::read_dir(dir).map_err(io)? {
        let entry = entry.map_err(io)?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.eq_ignore_ascii_case(kxkxp::io::SHEETS) {
            check(&path)?;
            for sheet in fs::read_dir(path).map_err(io)? {
                let path = sheet.map_err(io)?.path();
                check(&path)?;
                if path.is_file() {
                    kxscript::host::open_input(&path).map_err(io)?;
                }
            }
        } else if kxkxp::io::is_format_file(&name.to_lowercase()) {
            kxscript::host::open_input(&path).map_err(io)?;
        }
    }
    Ok(())
}

impl ProjectDraft {
    /// Open the host's native source project. No writes, including on cancellation.
    pub fn open(file: &Path) -> Result<Self, String> {
        let file = file.canonicalize().map_err(io)?;
        if !file.extension().is_some_and(|v| v.eq_ignore_ascii_case("kxp")) {
            return Err("KXP erwartet.".into());
        }
        let dir = file.parent().ok_or("Projektordner fehlt.")?;
        kxscript::host::open_input(&file).map_err(io)?;
        let source_text = String::from_utf8(kxkxp::io::read_limited(&file).map_err(io)?).map_err(|_| "Ungültiger Projekttext.")?;
        let original = Project::from_file_text(&file, &source_text).map_err(|e| e.to_string())?;
        let mut inputs = BTreeMap::new();
        for (id, drawing) in original.objects().schematics.iter() {
            if drawing.format != SchematicFormat::Kloxy {
                return Err("Nur native Zeichnungen sind für diese Kopie verfügbar.".into());
            }
            let relative = local_path(&drawing.file())?;
            let path = dir.join(&relative);
            if path.canonicalize().map_err(io)? != path {
                return Err("Zeichnung ausserhalb des Projekts.".into());
            }
            let owner = kxproject::unique_project(&path).map_err(|e| e.to_string())?.ok_or("Projektzuordnung fehlt.")?;
            if owner.file.canonicalize().map_err(io)? != file || owner.schematic != id {
                return Err("Mehrdeutige Projektzuordnung.".into());
            }
            let input = Input::read(&path, false)?;
            inputs.insert(relative, input);
        }
        Ok(Self { file, source_text, draft: original.clone(), original, inputs, reviewed_history: None, generated: None })
    }

    pub fn project(&self) -> &Project {
        &self.draft
    }

    /// Attach a private copy of a standalone native drawing. Do not adopt
    /// files in place or resolve a name collision by changing the label.
    pub fn attach(&mut self, source: &Path, name: &str) -> Result<Id<Schematic>, String> {
        self.attach_change(source, name).map(|(id, _)| id)
    }
    fn attach_change(&mut self, source: &Path, name: &str) -> Result<(Id<Schematic>, kxproject::Delta), String> {
        check_label(name)?;
        let file = source.file_name().and_then(|s| s.to_str()).ok_or("Dateiname fehlt.")?;
        let relative = local_path(file)?;
        if self.inputs.keys().any(|p| p.to_string_lossy().eq_ignore_ascii_case(file)) {
            return Err("Zeichnung bereits vorhanden.".into());
        }
        if kxproject::unique_project(source).map_err(|e| e.to_string())?.is_some() {
            return Err("Zeichnung ist bereits einem Projekt zugeordnet.".into());
        }
        let input = Input::read(source, true)?;
        let added = kxsdk::api::project::solution::add_schematic(&mut self.draft, name, file).map_err(|e| e.to_string())?;
        let Some(ObjectId::Schematic(id)) = added.new else { unreachable!() };
        self.inputs.insert(relative, input);
        Ok((id, added.delta))
    }

    /// Rename the project label only. The relative path and all object ids stay fixed.
    pub fn rename(&mut self, id: Id<Schematic>, name: &str) -> Result<(), String> {
        self.rename_change(id, name).map(drop)
    }
    fn rename_change(&mut self, id: Id<Schematic>, name: &str) -> Result<kxproject::Delta, String> {
        check_label(name)?;
        let mut item = self.draft.objects().schematics.get(id).ok_or("Zeichnung fehlt.")?.clone();
        if item.name == name {
            return Ok(Default::default());
        }
        item.name = name.into();
        self.draft.apply(&Edit::Set(id.into(), Object::Schematic(item))).map(|r| r.delta).map_err(|e| e.to_string())
    }

    /// The original and the new copy retain the KXS. Domain checks reject
    /// removing a membership with live dependencies.
    pub fn detach(&mut self, id: Id<Schematic>) -> Result<(), String> {
        self.detach_change(id).map(drop)
    }
    fn detach_change(&mut self, id: Id<Schematic>) -> Result<kxproject::Delta, String> {
        if self.draft.objects().schematics.get(id).is_some_and(|d| !d.article_mappings.is_empty()) {
            return Err("Zeichnung hat Artikelzuordnungen.".into());
        }
        self.draft.apply(&Edit::Remove(id.into())).map(|r| r.delta).map_err(|e| e.to_string())
    }

    fn check(&self) -> Result<(), String> {
        if let Some(reviewed) = &self.reviewed_history {
            if &self.history()? != reviewed {
                return Err("Projektverlauf inzwischen geändert.".into());
            }
        }
        kxscript::host::open_input(&self.file).map_err(io)?;
        if kxkxp::io::read_limited(&self.file).map_err(io)? != self.source_text.as_bytes() {
            return Err("Quelldatei inzwischen geändert.".into());
        }
        for input in self.inputs.values() {
            input.check()?;
            if input.standalone && kxproject::unique_project(&input.source).map_err(|e| e.to_string())?.is_some() {
                return Err("Zeichnung inzwischen einem Projekt zugeordnet.".into());
            }
        }
        Ok(())
    }

    /// Publish in a fresh sibling folder. Neither a project directory nor
    /// a drawing may be used as a staging area for its own copy.
    pub fn publish(&self, target: &Path) -> Result<PathBuf, String> {
        self.publish_guarded(target, false, || true)
    }

    /// Private recovery archive. Unlike a handover this includes superseded content.
    pub fn archive(&self, target: &Path) -> Result<PathBuf, String> {
        self.publish_guarded(target, true, || true)
    }

    pub fn publish_guarded(&self, target: &Path, history: bool, allowed: impl Fn() -> bool) -> Result<PathBuf, String> {
        self.publish_to(target, history, allowed, |_| Ok(()))
    }

    pub(super) fn publish_checked(&self, target: &Path, verify: impl FnOnce(&Path) -> Result<(), String>) -> Result<PathBuf, String> {
        self.publish_to(target, false, || true, verify)
    }

    fn publish_to(&self, target: &Path, history: bool, allowed: impl Fn() -> bool, verify: impl FnOnce(&Path) -> Result<(), String>) -> Result<PathBuf, String> {
        let guard = || if allowed() { Ok(()) } else { Err("Veröffentlichung abgebrochen.".to_string()) };
        guard()?;
        if target.try_exists().map_err(io)? {
            return Err("Zielordner bereits vorhanden.".into());
        }
        let included = |relative: &PathBuf| [&self.original, &self.draft].into_iter().any(|p| p.objects().schematics.iter().any(|(_, d)| local_path(&d.file()).as_ref().ok() == Some(relative)));
        let filename = self.file.file_name().ok_or("Projektdatei fehlt.")?;
        let parent = target.parent().ok_or("Zielordner fehlt.")?.canonicalize().map_err(io)?;
        if self.file.parent().is_some_and(|dir| parent.starts_with(dir)) || self.inputs.values().any(|i| parent.starts_with(&i.source)) {
            return Err("Ziel innerhalb der Zeichnung.".into());
        }
        kxadapter::native::stage_import_guarded(
            target,
            true,
            |stage| {
                let project = stage.join(filename);
                for (relative, input) in self.inputs.iter().filter(|(path, _)| included(path)) {
                    guard()?;
                    let dir = stage.join(relative);
                    validate_files(&input.source)?;
                    let expected = if let Some(g) = self.generated.as_ref().filter(|g| g.relative == *relative) {
                        kxkxp::io::put_folder_files(&dir, &g.files).map_err(io)?;
                        g.revision
                    } else {
                        let files = kxkxp::io::folder_files(&input.source).map_err(io)?;
                        kxkxp::io::put_folder_files(&dir, &files).map_err(io)?;
                        input.revision
                    };
                    if drawing_digest(&dir).map_err(io)? != expected {
                        return Err("Kopie weicht von Quelle ab.".into());
                    }
                }
                if self.original == self.draft {
                    fs::write(&project, &self.source_text).map_err(io)?;
                } else {
                    // Decline a membership edit when round-tripping would silently
                    // discard fields belonging to an unsupported project version.
                    let value = |s: &str| serde_json::from_str::<serde_json::Value>(s).map_err(|e| e.to_string());
                    if value(&self.source_text)? != value(&self.original.to_text())? {
                        return Err("Projekt enthält nicht unterstützte Daten.".into());
                    }
                    self.draft.save(&project).map_err(io)?;
                }
                if Project::read(&project).map_err(|e| e.to_string())? != self.draft {
                    return Err("Projektkopie ungültig.".into());
                }
                let staged_file = project.canonicalize().map_err(io)?;
                for relative in self.inputs.keys().filter(|path| included(path)) {
                    let dir = stage.join(relative);
                    kxadapter::native::open_kxs(&dir, None)?;
                    let expected = self.draft.schematic_at(&project, &dir);
                    let found = kxproject::unique_project(&dir).map_err(|e| e.to_string())?;
                    if found.as_ref().map(|x| x.schematic) != expected || found.is_some_and(|x| x.file.canonicalize().as_ref().ok() != Some(&staged_file)) {
                        return Err("Zuordnung in der Kopie stimmt nicht.".into());
                    }
                }
                guard()?;
                verify(stage)?;
                if history {
                    self.save_history(&project)?;
                }
                Ok(())
            },
            || {
                self.check()?;
                guard()
            },
        )?;
        Ok(target.join(filename))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn members_use_portable_relative_paths() {
        for bad in ["NUL.kxs", "com1/Other.kxs", "Lpt².kxs", "..", "../Other.kxs", "C:/Other.kxs", "/Other.kxs", "X//Other.kxs", "X/./Other.kxs", "Other.kxs:alias.kxs", "X. /Other.kxs", "Other.ewf"]
        {
            assert!(local_path(bad).is_err(), "{bad}");
        }
        assert_eq!(local_path("Haus 2/Kälte.kxs").unwrap(), Path::new("Haus 2").join("Kälte.kxs"));
    }
}
