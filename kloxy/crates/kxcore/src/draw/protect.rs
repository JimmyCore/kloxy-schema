//! Locks: locked objects can no longer be selected, moved or deleted until they are free again.
//! The locks live in `<Name>.schemagpt/sperren.json` next to the schematic (see `kxsdk::editing::locks`), the schematic
//! itself stays unchanged. Locks are not part of the undo history; form parts (`_lck`) stay as they are.

use crate::base::geometry::GroupBox;
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxmodel::ElementId;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

impl Workspace {
    pub(crate) fn load_locks(&mut self) {
        self.doc.locks = self.doc.locks_file().map(|p| kxsdk::editing::locks::Locks::load(&p)).unwrap_or_default();
        *self.doc.lock_cache.borrow_mut() = None;
        self.tool.locked_click = None;
    }
}

impl Document {
    /// Writes the locks to the file (errors are reported, not swallowed).
    pub(crate) fn save_locks(&mut self) -> Result<(), String> {
        *self.lock_cache.borrow_mut() = None;
        match self.locks_file() {
            Some(p) => self.locks.save(&p).map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    pub fn has_locks(&self, page: i64) -> bool {
        !self.locks.is_empty(page)
    }

    /// Where the locks of the open schematic live.
    pub(crate) fn locks_file(&self) -> Option<PathBuf> {
        self.session.as_ref().and_then(kxsdk::project::sidecar::schema_path).map(|p| kxsdk::editing::locks::locks_path(&p))
    }

    /// Objects of the page the user has locked (all parts of a locked device).
    pub fn locked_set(&self, page: i64) -> Rc<HashSet<ElementId>> {
        if let Some((p, g, s)) = self.lock_cache.borrow().as_ref() {
            if *p == page && *g == self.gen {
                return s.clone();
            }
        }
        let set = match self.session.as_ref().and_then(|s| s.doc(page)) {
            Some(d) if !self.locks.is_empty(page) => self.locks.locked_on(page, d),
            _ => HashSet::new(),
        };
        let set = Rc::new(set);
        *self.lock_cache.borrow_mut() = Some((page, self.gen, set.clone()));
        set
    }
}

/// Locks (`on`) or unlocks the selection; without a selection it unlocks the last clicked locked object.
pub fn protect(w: &mut Workspace, on: bool) -> CommandOut {
    let page = w.view.sel_page();
    let mut v: Vec<ElementId> = w.sel_ids();
    if v.is_empty() && !on {
        if let Some((p, g, i)) = w.tool.locked_click {
            if g == w.doc.gen {
                let _ = p;
                v = vec![i];
            }
        }
    }
    if v.is_empty() {
        return out(w, false, if on { "Erst die Objekte auswählen, die gesperrt werden sollen." } else { "Erst auf ein gesperrtes Objekt klicken, dann entsperren." }, vec![]);
    }
    // without a selection the page last clicked on applies
    let page = if w.view.selection().is_empty() { w.tool.locked_click.map(|c| c.0).unwrap_or(page) } else { page };
    let Some(doc) = w.doc.session.as_ref().and_then(|s| s.doc(page)) else { return out(w, false, "Kein Blatt gewählt.", vec![]) };
    let n = w.doc.locks.set(page, doc, &v, on);
    // drawing parts EWF locks itself (`_lck`, e.g. the form) become free on unlocking too
    let native: Vec<ElementId> = if on { Vec::new() } else { v.iter().copied().filter(|i| doc.obj(*i).is_some_and(|o| o.is_locked())).collect() };
    if !native.is_empty() {
        w.doc.checkpoint();
        if let Some(s) = w.doc.session.as_mut() {
            s.set_protected(page, &native, false);
        }
    }
    if let Err(e) = w.doc.save_locks() {
        // state and file must not drift apart: take the change back
        w.doc.locks.set(page, w.doc.session.as_ref().and_then(|s| s.doc(page)).expect("Blatt vorhanden: weiter oben gelesen"), &v, !on);
        *w.doc.lock_cache.borrow_mut() = None;
        return out(w, false, format!("Sperren konnten nicht gespeichert werden: {e}"), vec![]);
    }
    w.tool.locked_click = None;
    if on {
        w.view.clear_selection();
    }
    w.doc.touch(page);
    let m = if on {
        format!("Gesperrt ({}): nicht mehr wähl-, verschieb- oder löschbar, Entsperren: anklicken, dann Strg+Umschalt+L.", if n == 1 { "1 Objekt".to_string() } else { format!("{n} Objekte") })
    } else if n + native.len() == 0 {
        "Die Auswahl war nicht gesperrt.".to_string()
    } else {
        format!("Entsperrt ({} Objekte).", n + native.len())
    };
    out(w, n + native.len() > 0 || on, m, vec![page])
}

/// Alle Sperren des Blatts aufheben.
pub fn unlock_page(w: &mut Workspace) -> CommandOut {
    let page = if w.view.selection().is_empty() { w.tool.locked_click.map(|c| c.0).unwrap_or(w.view.sel_page()) } else { w.view.sel_page() };
    let n = w.doc.locks.clear(page);
    if let Err(e) = w.doc.save_locks() {
        return out(w, false, format!("Sperren konnten nicht gespeichert werden: {e}"), vec![]);
    }
    if n == 0 {
        return out(w, false, "Auf diesem Blatt ist nichts gesperrt.", vec![]);
    }
    w.doc.touch(page);
    out(w, true, format!("Alle Sperren auf Blatt {page} aufgehoben ({n})."), vec![page])
}

/// Ctrl+Shift+L: lock the selection, without a selection release the last clicked locked object.
pub fn toggle(w: &mut Workspace) -> CommandOut {
    let on = !w.view.selection().is_empty();
    protect(w, on)
}

impl Document {
    /// Frames of the locked objects of a page (a device with all its parts is one frame), for marking them in the picture.
    pub fn locked_frames(&mut self, page: i64) -> Vec<[f64; 4]> {
        let locked = self.locked_set(page);
        if locked.is_empty() {
            return vec![];
        }
        let items = self.page_items(page);
        let Some(model) = self.session.as_ref().and_then(|s| s.model(page)) else { return vec![] };
        let mut boxes: Vec<GroupBox> = Vec::new();
        for it in items.iter() {
            let Some(o) = it.obj else { continue };
            if !locked.contains(&o) {
                continue;
            }
            let b = kxsdk::geom::prim_bbox(&it.prim);
            if !(b[0].is_finite() && b[1].is_finite() && b[2].is_finite() && b[3].is_finite()) {
                continue;
            }
            let g = model.device_of(o).map(|d| d.id);
            // for devices only the symbol counts, not its texts and cross references
            if g.is_some() && !matches!(model.what(o), kxmodel::What::Device { part: kxmodel::DevPart::Symbol, .. }) {
                continue;
            }
            // single objects (no group) keep their own frame
            match boxes.iter_mut().find(|(k, _)| g.is_some() && *k == g) {
                Some((_, bb)) => *bb = [bb[0].min(b[0]), bb[1].min(b[1]), bb[2].max(b[2]), bb[3].max(b[3])],
                None => boxes.push((g, b)),
            }
        }
        boxes.into_iter().map(|(_, b)| b).collect()
    }
}
