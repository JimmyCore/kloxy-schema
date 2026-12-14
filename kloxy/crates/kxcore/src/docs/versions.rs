//! Versions in the workspace: when a version is recorded, and restoring one.
//!
//! Versions work on an EWF project and on a kloxy schematic; a version holds the files as they are saved.
//!
//! A version is recorded by „Version festhalten“ (`ver.save`), when an AI proposal is accepted or discarded, when a
//! revision is released, and before another version is restored if something changed since the last one. It holds the
//! saved state: a changed schema is saved first. Only a discarded proposal is recorded from memory (the file stays
//! untouched).

use crate::commands::CommandOut;
use crate::workspace::{Document, Workspace};
use kxdocs::versions::{self as ver, Files, Note, VerInfo, VerKind, VerOut, Version, VersionFolder, NOT_A_PROJECT};
use std::path::PathBuf;

impl Workspace {
    /// Records the state as a version (saves first if needed). Gives `None` when nothing changed since the head.
    pub(crate) fn ver_commit(&mut self, note: Note) -> Result<Option<Version>, String> {
        let folder = self.doc.ver_folder().ok_or(NOT_A_PROJECT)?;
        let mut st = folder.read()?;
        // the first version: the schema as it lies on disk, before the change recorded now
        let root = if st.versions.is_empty() { Some(folder.add_root(&mut st, &self.doc.ver_disk_files()?)?) } else { None };
        // a discarded proposal comes from memory (discarding restores everything exactly); otherwise the saved state
        let files = if note.kind == VerKind::Verworfen {
            match (self.doc.session.as_ref(), self.doc.kloxy.as_mut()) {
                (Some(s), _) => ver::memory_files(s, &self.doc.proj_dir()?, self.doc.ver_sidecar())?,
                (None, Some(k)) => ver::kloxy_memory_files(k)?,
                (None, None) => return Err(NOT_A_PROJECT.into()),
            }
        } else {
            if self.doc.is_dirty() {
                self.save()?;
            }
            self.doc.ver_disk_files()?
        };
        folder.commit(&mut st, root, note, &files)
    }

    /// „Version festhalten“ with the user's text.
    pub fn ver_save(&mut self, message: &str) -> Result<VerOut, String> {
        self.doc.proposal.guard()?;
        let text = message.trim();
        let text = if text.is_empty() { "Stand festgehalten" } else { text };
        match self.ver_commit(Note::new(VerKind::Stand, text, "Du"))? {
            Some(v) => Ok(self.doc.ver_out(format!("Version {} festgehalten.", ver::short(&v.id)), vec![])),
            None => Ok(self.doc.ver_out("Keine Änderungen seit der letzten Version.", vec![])),
        }
    }

    /// Records quietly after an event (AI, release); an error becomes a message, never an abort.
    pub(crate) fn ver_note(&mut self, note: Note) -> Option<String> {
        self.doc.ver_folder()?;
        self.ver_commit(note).err().map(|e| format!("Version nicht festgehalten: {e}"))
    }

    /// Restores version `id`: replaces the schema files (and the plant model of an EWF project) on disk and reloads the schema. Unsaved work is
    /// recorded first. Afterwards `id` is the head: working on starts a branch there. Undo steps are lost (reload).
    pub fn ver_restore(&mut self, id: &str) -> Result<VerOut, String> {
        self.doc.proposal.guard()?;
        let folder = self.doc.ver_folder().ok_or(NOT_A_PROJECT)?;
        let st = folder.read()?;
        let v = ver::find(&st, id)?;
        if st.head.as_deref() == Some(v.id.as_str()) && !self.doc.is_dirty() && self.doc.ver_disk_files().map(|f| ver::same_files(&v, &f)).unwrap_or(false) {
            return Ok(self.doc.ver_out(format!("Version {} ist schon der aktuelle Stand.", ver::short(&v.id)), vec![]));
        }
        let data = folder.load(&v)?;
        // record unsaved work (the head moves onto it, then on to the chosen version)
        self.ver_commit(Note::new(VerKind::Auto, "Vor dem Zurückholen gesichert", "Du"))?;
        if self.doc.path.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        self.doc.ver_put(&data)?;
        let fresh = self.reopen();
        if !fresh.doc.is_open() {
            return Err(format!("Version zurückgeholt, das Schema liess sich aber nicht neu laden: {}", fresh.doc.error.clone().unwrap_or_default()));
        }
        self.replace_with(fresh);
        // the state before restoring is a version: no backup copy of the folder at the next save
        if let Some(s) = self.doc.session.as_mut() {
            s.mark_backed_up();
        }
        self.doc.touch_all();
        folder.set_head(&v.id)?;
        let ch = self.doc.page_nums();
        Ok(self.doc.ver_out(format!("Version {} zurückgeholt: {}. Wer jetzt weiterarbeitet, beginnt einen Zweig.", ver::short(&v.id), v.message), ch))
    }
}

impl Document {
    pub(crate) fn ver_out(&self, message: impl Into<String>, changed: Vec<i64>) -> VerOut {
        VerOut { message: message.into(), changed, info: self.versions() }
    }

    pub fn versions(&self) -> VerInfo {
        match self.ver_folder() {
            Some(f) => f.info(self.is_dirty()),
            None => VerInfo::unavailable(),
        }
    }

    /// The version folder, only for projects (`.ewf`) and kloxy schematics.
    pub(crate) fn ver_folder(&self) -> Option<VersionFolder> {
        self.rev_dir().map(|d| VersionFolder::inside(&d))
    }

    fn ver_disk_files(&self) -> Result<Files, String> {
        match &self.kloxy {
            Some(_) => ver::kloxy_disk_files(&self.proj_dir()?),
            None => ver::disk_files(&self.proj_dir()?, self.ver_sidecar()),
        }
    }

    /// Makes the schema files on disk those of a version.
    fn ver_put(&self, data: &Files) -> Result<(), String> {
        let dir = self.proj_dir()?;
        match (&self.kloxy, &self.path) {
            (Some(_), _) => ver::put_kloxy_files(&dir, data),
            (None, Some(path)) => ver::put_files(&dir, &kxsdk::project::sidecar::sidecar_path(path), data),
            (None, None) => Err(NOT_A_PROJECT.to_string()),
        }
    }

    /// The folder of the schema files: the project folder of an EWF project, the folder of a kloxy schematic.
    fn proj_dir(&self) -> Result<PathBuf, String> {
        match (&self.session, &self.kloxy) {
            (Some(s), _) => s.project().map(|p| p.dir.clone()),
            (None, Some(_)) => self.path.clone(),
            (None, None) => None,
        }
        .ok_or_else(|| NOT_A_PROJECT.to_string())
    }

    /// The plant model as it stands in memory (saved or not), else from disk. A kloxy schematic has
    /// none.
    fn ver_sidecar(&self) -> Option<Vec<u8>> {
        match (&self.kp, &self.path) {
            (Some(kp), _) => serde_json::to_string_pretty(kp).ok().map(String::into_bytes),
            (None, Some(path)) => std::fs::read(kxsdk::project::sidecar::sidecar_path(path)).ok(),
            _ => None,
        }
    }
}

/// `ver.save`: record a version. Argument: the text (empty = „Stand festgehalten“).
pub fn ver_save_cmd(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    match w.ver_save(arg.unwrap_or("")) {
        Ok(o) => crate::out::ok(w, o.message, vec![]),
        Err(e) => crate::out::no(w, e),
    }
}
