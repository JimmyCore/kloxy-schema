//! What an agent's answer was read from: the objects of the project file, each sheet, the company catalogue and the
//! company standard. The numbers are only compared for equality; a part that changed gets a new one.
//!
//! - project objects: a counter that rises with every change of the project file or the schematic's own objects (a
//!   change of objects, undo, redo, discarding, rolling back)
//! - sheet: a number per sheet that is new whenever its model differs from the one seen before; an unchanged sheet keeps
//!   its number, also when its model was built again
//! - catalogue: the files of the catalogue folder (name, size, time)
//! - rules: the version of the company standard the project is checked against

use super::Document;
use kxagents::answer::Revision;
use kxmodel::{Sheet, SheetId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct Revisions {
    project: u64,
    /// per sheet its number and the model it was given for
    sheets: RefCell<HashMap<SheetId, (u64, Arc<Sheet>)>>,
    next: Cell<u64>,
}

impl Revisions {
    pub(crate) fn project_changed(&mut self) {
        self.project += 1;
    }
}

impl Document {
    /// The revision of the objects of the project file (plants, data points, aggregates …).
    pub fn project_revision(&self) -> u64 {
        self.revs.project
    }

    /// The objects of the project file changed.
    pub(crate) fn project_changed(&mut self) {
        self.revs.project_changed();
    }

    /// The revision of sheet `num`; `None` for a sheet that does not exist.
    pub fn sheet_revision(&self, num: i64) -> Option<(SheetId, u64)> {
        let id = self.sheet_id(num)?;
        let model = self.model(num)?;
        let mut seen = self.revs.sheets.borrow_mut();
        let rev = match seen.get_mut(&id) {
            Some((rev, was)) if Arc::ptr_eq(was, &model) => *rev,
            Some((rev, was)) if **was == *model => {
                *was = model;
                *rev
            }
            _ => {
                let rev = self.revs.next.get() + 1;
                self.revs.next.set(rev);
                seen.insert(id, (rev, model));
                rev
            }
        };
        Some((id, rev))
    }

    /// The revision of the company catalogue.
    pub fn catalog_revision(&self) -> u64 {
        folder_stamp(&crate::base::settings::catalog_dir())
    }

    /// The revision of the rules the project is checked against: the version of its company standard, 0 without one.
    pub fn rules_revision(&self) -> u64 {
        self.std_load().map_or(0, |s| u64::from(s.version))
    }

    /// The revision of what an answer read: project objects, catalogue, rules and the sheets `pages`.
    pub fn revision_of(&self, pages: &[i64]) -> Revision {
        let mut r = Revision { project: self.project_revision(), catalog: self.catalog_revision(), rules: self.rules_revision(), sheets: Vec::new() };
        for p in pages {
            if let Some((id, rev)) = self.sheet_revision(*p) {
                r.read_sheet(id, rev);
            }
        }
        r
    }
}

/// A number for the files of a folder and its subfolders: their names, sizes and times. 0 for a missing folder.
fn folder_stamp(root: &Path) -> u64 {
    let mut files: Vec<(String, u64, u128)> = Vec::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                todo.push(e.path());
            } else {
                let at = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
                let name = e.path().strip_prefix(root).map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                files.push((name, meta.len(), at));
            }
        }
    }
    if files.is_empty() {
        return 0;
    }
    files.sort();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    files.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::folder_stamp;

    #[test]
    fn a_folder_stamp_follows_its_files() {
        let t = kxtest::Temp::new("folder-stamp");
        let dir = t.path().join("Katalog");
        assert_eq!(folder_stamp(&dir), 0, "missing folder");
        std::fs::create_dir_all(dir.join("Artikel")).unwrap();
        std::fs::write(dir.join("Artikel").join("a.json"), "{}").unwrap();
        let one = folder_stamp(&dir);
        assert_ne!(one, 0);
        assert_eq!(folder_stamp(&dir), one, "unchanged");
        std::fs::write(dir.join("Artikel").join("a.json"), "{ }").unwrap();
        assert_ne!(folder_stamp(&dir), one, "a file changed");
    }
}
