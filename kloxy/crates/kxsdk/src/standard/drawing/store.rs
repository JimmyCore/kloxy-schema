//! Reading and saving the standard and the check stamp of a project.

use super::config::{Change, LogEntry, Standard, TextStyle, TEXT_KINDS};
use super::repository::{CompanyFolder, Revision, StandardRepository};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DIR: &str = "Standard";
pub const FILE: &str = "standard.json";

pub fn standard_dir(company: &Path) -> PathBuf {
    company.join(DIR)
}

/// `<Name>.kx/standard.json`: with which version the project was checked.
pub fn project_stamp_path(schema: &Path) -> PathBuf {
    crate::files::companion_dir(schema).join("standard.json")
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectStamp {
    /// version of the standard at the last check
    pub checked: u32,
    pub date: String,
}

impl ProjectStamp {
    pub fn load(path: &Path) -> ProjectStamp {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(path, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)
    }
}

impl Standard {
    /// Reads the standard; `None` if there is none yet.
    pub fn load(company: &Path) -> Option<Standard> {
        Self::try_load(company).ok().flatten()
    }

    /// Distinguish a missing company standard from one whose locks cannot be read.
    pub fn try_load(company: &Path) -> std::io::Result<Option<Standard>> {
        CompanyFolder(company).load()
    }

    pub(super) fn read_file(company: &Path) -> std::io::Result<Option<Standard>> {
        let bytes = match std::fs::read(standard_dir(company).join(FILE)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let mut standard: Standard = serde_json::from_slice(&bytes)?;
        standard.complete();
        Ok(Some(standard))
    }

    /// Adds missing text kinds (older file, edited by hand).
    fn complete(&mut self) {
        if std::mem::take(&mut self.terminal_insert_locked) {
            self.locks.insert("numbering.terminal_insert".into());
        }
        for (k, _) in TEXT_KINDS {
            if !self.texts.iter().any(|t| t.kind == k) {
                self.texts.push(TextStyle { kind: k.to_string(), ..Default::default() });
            }
        }
    }

    /// Saves as a new version with a note. `expected` is the version read when
    /// opening: if someone else saved in the meantime, it is refused (no
    /// lock files, as with the catalogue).
    pub fn save_new_version(&mut self, company: &Path, expected: u32, note: &str, date: &str) -> std::io::Result<u32> {
        self.save_logged(company, expected, note, date, "", Vec::new())
    }

    /// [`Standard::save_new_version`] with the person who made the version and what it changed.
    pub fn save_logged(&mut self, company: &Path, expected: u32, note: &str, date: &str, author: &str, changes: Vec<Change>) -> std::io::Result<u32> {
        CompanyFolder(company).save(self, Revision { expected, note, date, author, changes })
    }

    pub(super) fn write_revision(&mut self, company: &Path, revision: Revision<'_>) -> std::io::Result<u32> {
        let Revision { expected, note, date, author, changes } = revision;
        let _guard = kxcatalog::store::lock_directory(&standard_dir(company))?;
        let cur = Standard::try_load(company)?.map(|s| s.version).unwrap_or(0);
        if cur != expected {
            return Err(std::io::Error::other(format!("Der Standard wurde inzwischen geändert (Version {cur}). Bitte neu laden.")));
        }
        self.version = cur + 1;
        let note = if note.trim().is_empty() { "ohne Notiz".to_string() } else { note.trim().to_string() };
        self.log.push(LogEntry { version: self.version, date: date.to_string(), note, author: author.trim().to_string(), changes });
        self.write_locked(company)?;
        Ok(self.version)
    }

    /// Writes the file as it is, through a temporary file; no new version.
    pub fn write(&self, company: &Path) -> std::io::Result<()> {
        let _guard = kxcatalog::store::lock_directory(&standard_dir(company))?;
        self.write_locked(company)
    }

    fn write_locked(&self, company: &Path) -> std::io::Result<()> {
        let dir = standard_dir(company);
        let tmp = dir.join(format!("{FILE}.tmp~"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(tmp, dir.join(FILE))
    }
}

#[cfg(test)]
mod numbering_tests {
    use super::*;
    use kxmodel::placing::TerminalInsert;

    #[test]
    fn legacy_company_values_are_explicit_and_missing_values_inherit() {
        let temp = kxtest::Temp::new("numbering-standard");
        let company = temp.path();
        let folder = standard_dir(company);
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(FILE);
        std::fs::write(&file, r#"{"terminal_insert":"next"}"#).unwrap();
        let old = Standard::try_load(company).unwrap().unwrap();
        assert_eq!(old.terminal_insert, Some(TerminalInsert::Next));
        assert!(!old.terminal_insert_locked);
        std::fs::write(&file, "{}").unwrap();
        assert_eq!(Standard::try_load(company).unwrap().unwrap().terminal_insert, None);
    }

    #[test]
    fn the_old_numbering_lock_becomes_a_lock_of_the_setting_and_is_not_written_again() {
        let temp = kxtest::Temp::new("numbering-legacy-lock");
        let company = temp.path();
        let folder = standard_dir(company);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(FILE), r#"{"terminal_insert":"between","terminal_insert_locked":true}"#).unwrap();
        let mut std = Standard::try_load(company).unwrap().unwrap();
        assert!(std.locks.contains("numbering.terminal_insert") && !std.terminal_insert_locked);
        std.save_new_version(company, 0, "", "2026-12-14").unwrap();
        let text = std::fs::read_to_string(folder.join(FILE)).unwrap();
        assert!(!text.contains("terminal_insert_locked") && text.contains("numbering.terminal_insert"), "{text}");
    }

    #[test]
    fn an_unreadable_standard_cannot_be_replaced_as_a_missing_one() {
        let temp = kxtest::Temp::new("numbering-invalid");
        let company = temp.path();
        let folder = standard_dir(company);
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(FILE);
        std::fs::write(&file, "{").unwrap();
        assert!(Standard::default().save_new_version(company, 0, "", "").is_err());
        assert_eq!(std::fs::read_to_string(file).unwrap(), "{");
    }
}
