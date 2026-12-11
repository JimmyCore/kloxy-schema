//! The locks of an EWF project in its companion file.
//!
//! EWF itself only locks drawing objects (`Line_lck`, `Text_lck` …, the form); a locked wire would no longer count as
//! wire and devices have no locked kind at all. So kloxy.ai keeps the locks of the user as an attribute of the
//! elements while a project is open (`Edit::SetLock`) and in its own file `<Name>.kx/sperren.json` beside the
//! schematic, which stays unchanged.
//!
//! The file knows an object by what it is and where it lies (kind, place, text; a device by its symbol and insertion
//! point): a locked object does not move, so this stays valid while other objects come and go.

use kxewf::session::Session;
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

/// Where the locks of the open schematic live; `None` for a session without a place on disk.
pub fn file_of(s: &Session) -> Option<PathBuf> {
    crate::project::sidecar::schema_path(s).map(|p| locks_path(&p))
}

/// The locks the companion file names (apply them with `Session::apply_lock_keys`, as when the project opens).
pub fn load_from(s: &Session) -> Locks {
    file_of(s).map(|p| Locks::load(&p)).unwrap_or_default()
}

/// Writes the locks of the session to the companion file (errors are reported, not swallowed).
pub fn save_from(s: &Session) -> std::io::Result<()> {
    match file_of(s) {
        Some(p) => Locks { pages: s.lock_keys() }.save(&p),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_and_wires_stay_locked_while_other_objects_come_and_go() {
        let (_b, mut s) = crate::testutil::open_a3("locks");
        s.ensure_loaded(11).unwrap();
        let m = s.model(11).unwrap();
        let dev = m.devices[0].clone();
        let wire = m.wires.iter().find(|w| m.device_of(w.id).is_none()).unwrap().id;
        // one part of a device locks the whole device
        assert!(s.set_user_lock(11, &[dev.members[1], wire], true) > 0);
        let on = s.model(11).unwrap().user_locked.clone();
        assert!(dev.members.iter().all(|i| on.contains(i)) && on.contains(&wire));
        assert_eq!(on.len(), dev.members.len() + 1);
        // the file names them by what they are and where they lie
        let keys = Locks { pages: s.lock_keys() };
        assert_eq!(keys.pages[&11].len(), 2, "one key for the device, one for the wire");
        // an object before them goes away: the places shift, the locks stay
        let first_free = m.wires.iter().map(|w| w.id).find(|i| !on.contains(i) && m.pos_of(*i) < m.pos_of(dev.id)).or_else(|| m.texts.first().map(|t| t.id)).unwrap();
        s.delete_objects(11, &[first_free]);
        assert_eq!(s.model(11).unwrap().user_locked.len(), on.len());
        // saved, read again and applied once the locks are off
        let dir = std::env::temp_dir().join(format!("kxsdk-locks-{}", std::process::id()));
        let p = locks_path(&dir.join("X.ewf"));
        let l = Locks { pages: s.lock_keys() };
        l.save(&p).unwrap();
        assert_eq!(Locks::load(&p), l);
        s.set_user_lock(11, &[wire, dev.id], false);
        assert!(s.lock_keys().is_empty());
        s.apply_lock_keys(&Locks::load(&p).pages);
        assert_eq!(s.model(11).unwrap().user_locked.len(), on.len());
        // unlocked: the file goes away
        s.set_user_lock(11, &[wire, dev.id], false);
        Locks { pages: s.lock_keys() }.save(&p).unwrap();
        assert!(!p.exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
