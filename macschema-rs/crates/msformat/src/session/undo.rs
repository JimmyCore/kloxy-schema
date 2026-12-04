//! Rückgängig-Zustände: Schnappschuss erstellen und wiederherstellen.

use super::*;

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
