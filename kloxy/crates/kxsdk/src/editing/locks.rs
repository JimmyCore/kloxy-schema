//! The locks of an EWF project in its companion file.
//!
//! EWF itself only locks drawing objects (`Line_lck`, `Text_lck` …, the form); a locked wire would no longer count as
//! wire and devices have no locked kind at all. So kloxy.ai keeps the locks of the user as an attribute of the
//! elements while a project is open (`Edit::SetLock`) and in its own file `<Name>.kx/sperren.json` beside the
//! schematic, which stays unchanged.
//!
//! The file knows an object by what it is and where it lies (kind, place, text; a device by its symbol and insertion
//! point): a locked object does not move, so this stays valid while other objects come and go.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Locks {
    /// page number -> keys of the locked objects
    #[serde(default)]
    pub pages: BTreeMap<i64, BTreeSet<String>>,
}

/// `<folder>/<Name>.kx/sperren.json` next to the schema.
pub fn locks_path(schema: &Path) -> PathBuf {
    crate::files::companion_dir(schema).join("sperren.json")
}

impl Locks {
    pub fn load(path: &Path) -> Locks {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Writes the file; without locks the file is removed (nothing left behind).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if self.pages.values().all(|s| s.is_empty()) {
            if path.exists() {
                std::fs::remove_file(path)?;
            }
            return Ok(());
        }
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, json)
    }

    pub fn is_empty(&self, page: i64) -> bool {
        self.pages.get(&page).map(|s| s.is_empty()).unwrap_or(true)
    }
}
