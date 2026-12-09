//! Reading and saving the standard and the check stamp of a project.

use super::config::{LogEntry, Standard, TextStyle, TEXT_KINDS};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DIR: &str = "Standard";
pub const FILE: &str = "standard.json";

pub fn standard_dir(company: &Path) -> PathBuf {
    company.join(DIR)
}

/// `<Name>.schemagpt/standard.json`: with which version the project was checked.
pub fn project_stamp_path(schema: &Path) -> PathBuf {
    let name = schema.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Schema".into());
    let stem = name.trim_end_matches(".ewf").trim_end_matches(".ewd").to_string();
    schema.parent().unwrap_or(Path::new(".")).join(format!("{stem}.schemagpt")).join("standard.json")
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
        let b = std::fs::read(standard_dir(company).join(FILE)).ok()?;
        let mut s: Standard = serde_json::from_slice(&b).ok()?;
        s.complete();
        Some(s)
    }

    /// Adds missing text kinds (older file, edited by hand).
    fn complete(&mut self) {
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
        let cur = Standard::load(company).map(|s| s.version).unwrap_or(0);
        if cur != expected {
            return Err(std::io::Error::other(format!("Der Standard wurde inzwischen geändert (Version {cur}). Bitte neu laden.")));
        }
        self.version = cur + 1;
        let note = if note.trim().is_empty() { "ohne Notiz".to_string() } else { note.trim().to_string() };
        self.log.push(LogEntry { version: self.version, date: date.to_string(), note });
        let dir = standard_dir(company);
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!("{FILE}.tmp~"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(tmp, dir.join(FILE))?;
        Ok(self.version)
    }
}
