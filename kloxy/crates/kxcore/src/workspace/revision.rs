//! What an agent's answer was read from: the objects of the project file, each sheet, the company catalogue and the
//! company standard. The numbers are only compared for equality; a part that changed gets a new one.
//!
//! - project objects: a number that is new whenever the project file's objects or the schematic's own objects differ
//!   from those seen before, whichever path changed them
//! - sheet: a number per sheet that is new whenever its model differs from the one seen before; an unchanged sheet keeps
//!   its number, also when its model was built again
//!
//! Numbers come from one counter for the whole program: a schematic opened again or a restored version never repeats a
//! number an agent read before.
//! - catalogue: the files of the catalogue folder (name, size, time)
//! - rules: the version of the company standard the project is checked against
//! - settings: the company and project values the project resolves to (rail sets, numbering, norms …)
//!
//! The findings of an open proposal are evaluated once per state of these and of the proposal, then reused.

use super::Document;
use kxagents::answer::Revision;
use kxmodel::{Sheet, SheetId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct Revisions {
    /// the number of the project objects and what it was given for: the project file's objects, the own objects
    project: RefCell<Option<(u64, Option<kxproject::Project>, String)>>,
    /// per sheet its number and the model it was given for
    sheets: RefCell<HashMap<SheetId, (u64, Arc<Sheet>)>>,
    /// the last evaluation of a proposal's findings and what it depended on
    pub(crate) verified: Option<(Checked, Vec<String>)>,
    /// how many times a proposal's findings were evaluated
    pub(crate) evaluations: u64,
}

/// What the findings of a proposal depend on: every sheet, the project objects, catalogue, rules and settings, and the
/// proposal itself (owner, baseline, its changes, whether the user worked next to it).
#[derive(PartialEq, Eq)]
pub(crate) struct Checked {
    revision: Revision,
    settings: u64,
    owner: u64,
    baseline: (Vec<i64>, u64),
    steps: usize,
    copied: Vec<(i64, i64)>,
    worked: bool,
}

/// A revision number not given before in this program.
fn next() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed) + 1
}

impl Document {
    /// The revision of the objects of the project file (plants, data points, aggregates …), or of the schematic's own
    /// objects without a project.
    pub fn project_revision(&self) -> u64 {
        let project = self.project.as_ref().map(|l| &l.project);
        let own = self.kloxy.as_ref().map_or("", |k| k.own_objects());
        let mut seen = self.revs.project.borrow_mut();
        match &*seen {
            Some((rev, p, o)) if p.as_ref() == project && o == own => *rev,
            _ => {
                let rev = next();
                *seen = Some((rev, project.cloned(), own.to_string()));
                rev
            }
        }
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
                let rev = next();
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

    /// What the findings of proposal `p` depend on now.
    pub(crate) fn checked(&self, p: &kxsdk::api::tools::Proposal) -> Checked {
        let mut base: Vec<String> = p.base.findings.iter().cloned().collect();
        base.extend(p.base.standard.iter().map(|(k, n)| format!("{k}:{n}")));
        base.sort();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        base.hash(&mut h);
        Checked {
            revision: self.revision_of(&self.page_nums()),
            settings: self.settings_revision(),
            owner: p.session_id,
            baseline: (p.base_pages(), h.finish()),
            steps: p.steps().len(),
            copied: p.copied.clone(),
            worked: self.kloxy.as_ref().is_some_and(|k| p.user_worked(k)),
        }
    }

    /// How many times the findings of a proposal were evaluated (a repeated check of an unchanged one reuses the last).
    pub fn proposal_evaluations(&self) -> u64 {
        self.revs.evaluations
    }

    /// The revision of the settings the project resolves to: a number for the effective value of every company and
    /// project setting, through the same resolver the rules read them with.
    pub fn settings_revision(&self) -> u64 {
        use crate::base::settings::{Cx, Scope, ALL};
        let cx = Cx::of(self);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for d in ALL.iter().filter(|d| d.has_scope(Scope::Company) || d.has_scope(Scope::Project)) {
            (d.meta().key, d.resolve_json(&cx).value.to_string()).hash(&mut h);
        }
        h.finish()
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
