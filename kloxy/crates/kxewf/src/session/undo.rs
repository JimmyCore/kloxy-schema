//! Rückgängig-Zustände: Schnappschuss erstellen und wiederherstellen.

use super::*;
use std::sync::Arc;

impl Snapshot {
    /// Derselbe Stand wie `later`? Ein Blatt, das in `later` nur dazugeladen ist (nicht bearbeitet), zählt nicht als
    /// Änderung; ein bearbeitetes, ein weggefallenes Blatt und eine andere Projektdatei schon.
    pub fn same_as(&self, later: &Snapshot) -> bool {
        let same_main = match (&self.main, &later.main) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
            (a, b) => a.is_none() == b.is_none(),
        };
        let same_pages = self.pages.iter().all(|(n, d, _)| later.pages.iter().any(|(m, e, _)| m == n && (Arc::ptr_eq(d, e) || d.gen() == e.gen())))
            && later.pages.iter().all(|(m, _, dirty)| !dirty || self.pages.iter().any(|(n, _, _)| n == m));
        same_main && same_pages && self.removed == later.removed && self.delete_files == later.delete_files
    }
}

impl Session {
    // ------------------------------------------------------------ undo

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            main: self.project().map(|p| p.main.clone()),
            main_modified: self.project().map(|p| p.is_modified()).unwrap_or(false),
            pages: self.pages.iter().map(|(n, p)| (*n, p.doc.clone(), p.dirty)).collect(),
            removed: self.removed_syms.clone(),
            delete_files: self.delete_files.clone(),
        }
    }

    pub fn restore(&mut self, s: Snapshot) {
        if let (Some(m), Some(p)) = (s.main, self.project_mut()) {
            p.main = m;
            p.reload_pages();
            if s.main_modified {
                p.mark_modified();
            }
        }
        // Pages are replaced completely (page numbers may have changed);
        // pages not in the snapshot are reloaded from disk when needed.
        // Restored pages are written on the next save (harmless if unchanged).
        // Ein Blatt, das seit dem Schnappschuss nicht angefasst wurde, ist dasselbe geteilte Dokument: es behält seinen
        // Zustand (sonst schriebe das nächste Speichern alle Blätter neu, samt Vorschau).
        let mut old = std::mem::take(&mut self.pages);
        self.pages = s
            .pages
            .into_iter()
            .map(|(n, doc, _)| {
                let dirty = old.remove(&n).map(|cur| !std::sync::Arc::ptr_eq(&cur.doc, &doc) || cur.dirty).unwrap_or(true);
                (n, PageState { doc, dirty })
            })
            .collect();
        self.removed_syms = s.removed;
        self.delete_files = s.delete_files;
    }

    /// The page numbers the project lists now.
    pub(super) fn listed_pages(&self) -> BTreeSet<i64> {
        self.project().map(|p| p.pages.iter().map(|x| x.num).collect()).unwrap_or_default()
    }

    /// After a step went back or forth: a sheet the project no longer lists has its file deleted at the next save, and a
    /// sheet listed again keeps its file.
    pub(super) fn track_page_files(&mut self, before: &BTreeSet<i64>) {
        let now = self.listed_pages();
        let gone: Vec<i64> = before.difference(&now).copied().collect();
        self.delete_files.extend(gone);
        self.delete_files.retain(|n| !now.contains(n));
    }

    /// Ist der Stand noch der von `snap`? Blätter, die seither nur geladen (nicht bearbeitet) wurden, zählen nicht.
    pub fn unchanged_since(&self, snap: &Snapshot) -> bool {
        snap.same_as(&self.snapshot())
    }

    /// Restores a snapshot of the *same* project state (same pages), including the
    /// "changed" flags, so that a discarded proposal leaves nothing to save.
    pub fn restore_exact(&mut self, s: Snapshot) {
        let dirty: Vec<(i64, bool)> = s.pages.iter().map(|(n, _, d)| (*n, *d)).collect();
        let main_modified = s.main_modified;
        self.restore(s);
        for (n, d) in dirty {
            if let Some(p) = self.pages.get_mut(&n) {
                p.dirty = d;
            }
        }
        if !main_modified {
            if let Some(p) = self.project_mut() {
                p.clear_modified();
            }
        }
    }
}
