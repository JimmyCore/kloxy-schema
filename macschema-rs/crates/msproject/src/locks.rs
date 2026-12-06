//! Locked objects: they can no longer be selected, moved or deleted until
//! they are unlocked again.
//!
//! EWF itself only locks drawing objects (`Line_lck`, `Text_lck` …,
//! the form); a locked wire would no longer count as wire and devices have
//! no locked kind at all. So kloxy.ai keeps its locks in its own file
//! `<Name>.schemagpt/sperren.json` and the schema stays unchanged.
//!
//! An object is recognised by what it is and where it lies (kind, place,
//! text; a device by its symbol and insertion point): a locked object does
//! not move, so this stays valid while other objects come and go.

use kxmodel::ElementId;
use msformat::doc::Doc;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Locks {
    /// page number -> keys of the locked objects
    #[serde(default)]
    pub pages: BTreeMap<i64, BTreeSet<String>>,
}

/// `<folder>/<Name>.schemagpt/sperren.json` next to the schema.
pub fn locks_path(schema: &Path) -> PathBuf {
    let name = schema.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Schema".into());
    let stem = name.trim_end_matches(".ewf").trim_end_matches(".ewd").to_string();
    schema.parent().unwrap_or(Path::new(".")).join(format!("{stem}.schemagpt")).join("sperren.json")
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

    /// The locked objects of a page (all parts of a locked device). The file keys objects by what they are and where
    /// they lie (`Doc::object_keys`), the session by their ids.
    pub fn locked_on(&self, page: i64, doc: &Doc) -> HashSet<ElementId> {
        let Some(keys) = self.pages.get(&page).filter(|k| !k.is_empty()) else { return HashSet::new() };
        doc.object_keys().into_iter().filter(|(_, k)| keys.contains(k)).map(|(id, _)| id).collect()
    }

    /// Every lock of the page still finds its object. The key of an object depends on where it lies: when a locked
    /// object is changed anyway, its lock would silently fall away.
    pub fn intact(&self, page: i64, doc: &Doc) -> bool {
        let Some(keys) = self.pages.get(&page).filter(|k| !k.is_empty()) else { return true };
        let have: HashSet<String> = doc.object_keys().into_iter().map(|(_, k)| k).collect();
        keys.iter().all(|k| have.contains(k))
    }

    /// Locks (`on`) or unlocks the objects `ids` of a page. Returns how many keys changed.
    pub fn set(&mut self, page: i64, doc: &Doc, ids: &[ElementId], on: bool) -> usize {
        let keys: BTreeSet<String> = doc.object_keys().into_iter().filter(|(id, _)| ids.contains(id)).map(|(_, k)| k).collect();
        let set = self.pages.entry(page).or_default();
        let n = keys.iter().filter(|k| set.contains(*k) != on).count();
        for k in keys {
            if on {
                set.insert(k);
            } else {
                set.remove(&k);
            }
        }
        if set.is_empty() {
            self.pages.remove(&page);
        }
        n
    }

    /// Unlocks everything on a page. Returns the number of keys removed.
    pub fn clear(&mut self, page: i64) -> usize {
        self.pages.remove(&page).map(|s| s.len()).unwrap_or(0)
    }

    /// A page got another number (moved).
    pub fn renumber(&mut self, old: i64, new: i64) {
        if let Some(s) = self.pages.remove(&old) {
            self.pages.insert(new, s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_and_wires_stay_locked_while_other_objects_come_and_go() {
        let Some((_b, mut s)) = crate::testutil::open("locks") else { return };
        s.ensure_loaded(11).unwrap();
        let doc = s.doc(11).unwrap().clone();
        let m = s.model(11).unwrap();
        let dev = m.devices[0].clone();
        let wire = m.wires.iter().find(|w| m.device_of(w.id).is_none()).unwrap().id;
        let mut l = Locks::default();
        // one part of a device locks the whole device
        assert!(l.set(11, &doc, &[dev.members[1], wire], true) > 0);
        let on = l.locked_on(11, &doc);
        assert!(dev.members.iter().all(|i| on.contains(i)) && on.contains(&wire));
        assert_eq!(on.len(), dev.members.len() + 1);
        assert!(l.intact(11, &doc));
        // an object before them goes away: the places shift, the locks stay
        let first_free = m.wires.iter().map(|w| w.id).find(|i| !on.contains(i) && m.pos_of(*i) < m.pos_of(dev.id)).or_else(|| m.texts.first().map(|t| t.id)).unwrap();
        s.delete_objects(11, &[first_free]);
        let doc2 = s.doc(11).unwrap();
        assert_eq!(l.locked_on(11, doc2), on);
        // saved and read again
        let dir = std::env::temp_dir().join(format!("msproject-locks-{}", std::process::id()));
        let p = locks_path(&dir.join("X.ewf"));
        l.save(&p).unwrap();
        assert_eq!(Locks::load(&p), l);
        // unlocked: the file goes away
        l.set(11, &doc, &[wire, dev.id], false);
        assert!(l.is_empty(11));
        l.save(&p).unwrap();
        assert!(!p.exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
