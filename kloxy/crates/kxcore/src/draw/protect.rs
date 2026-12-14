//! Locks: locked objects can no longer be selected, moved or deleted until they are free again.
//! A lock is an attribute of the element (`Edit::SetLock`) on either store, so undo, copy and the files keep it;
//! on an EWF project the file beside the schematic holds it (see `kxsdk::editing::locks`, written when saving).
//! Form parts (`_lck`) stay as they are.

use crate::base::geometry::GroupBox;
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxmodel::edit::Edit;
use kxmodel::ElementId;
use std::collections::HashSet;
use std::rc::Rc;

impl Workspace {
    /// Locks of an opened EWF project: the objects the companion file names are locked.
    pub(crate) fn load_locks(&mut self) {
        if let Some(s) = self.doc.session.as_mut() {
            s.apply_lock_keys(&kxsdk::editing::locks::load_from(s).pages);
        }
        *self.doc.lock_cache.borrow_mut() = None;
        self.tool.locked_click = None;
    }
}

impl Document {
    /// Writes the locks of an EWF project to its companion file (errors are reported, not swallowed).
    pub(crate) fn save_locks(&mut self) -> Result<(), String> {
        *self.lock_cache.borrow_mut() = None;
        match self.session.as_ref() {
            Some(s) => kxsdk::editing::locks::save_from(s).map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    pub fn has_locks(&self, page: i64) -> bool {
        self.model(page).is_some_and(|m| !m.user_locked.is_empty())
    }

    /// Objects of the page the user has locked (all parts of a locked device), on either store.
    pub fn locked_set(&self, page: i64) -> Rc<HashSet<ElementId>> {
        if let Some((p, g, s)) = self.lock_cache.borrow().as_ref() {
            if *p == page && *g == self.gen {
                return s.clone();
            }
        }
        let set = Rc::new(self.model(page).map(|m| m.user_locked.clone()).unwrap_or_default());
        *self.lock_cache.borrow_mut() = Some((page, self.gen, set.clone()));
        set
    }

    /// Locks (`on`) or unlocks `ids` of `page` as one step; gives how many units (a device counts once) changed.
    pub(crate) fn set_lock(&mut self, page: i64, ids: &[ElementId], on: bool) -> Result<usize, String> {
        let sheet = self.sheet_id(page).ok_or("Kein Blatt gewählt.")?;
        let before = self.model(page).map(|m| m.user_locked.clone()).unwrap_or_default();
        let ids = ids.to_vec();
        self.edit(page, |s| s.apply(&Edit::SetLock { sheet, ids, on }))?;
        let Some(now) = self.model(page) else { return Ok(0) };
        let units = |set: &HashSet<ElementId>| -> HashSet<ElementId> { set.iter().map(|i| now.device_of(*i).map(|d| d.id).unwrap_or(*i)).collect() };
        let (a, b) = (units(&before), units(&now.user_locked));
        Ok(if on { b.difference(&a).count() } else { a.difference(&b).count() })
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
    let n = match w.doc.set_lock(page, &v, on) {
        Ok(n) => n,
        Err(e) => return out(w, false, e, vec![]),
    };
    w.tool.locked_click = None;
    if on {
        w.view.clear_selection();
    }
    w.doc.touch(page);
    let m = if on {
        format!("Gesperrt ({}): nicht mehr wähl-, verschieb- oder löschbar, Entsperren: anklicken, dann Strg+Umschalt+L.", if n == 1 { "1 Objekt".to_string() } else { format!("{n} Objekte") })
    } else if n == 0 {
        "Die Auswahl war nicht gesperrt.".to_string()
    } else {
        format!("Entsperrt ({n} Objekte).")
    };
    out(w, n > 0 || on, m, vec![page])
}

/// Alle Sperren des Blatts aufheben.
pub fn unlock_page(w: &mut Workspace) -> CommandOut {
    let page = if w.view.selection().is_empty() { w.tool.locked_click.map(|c| c.0).unwrap_or(w.view.sel_page()) } else { w.view.sel_page() };
    let all: Vec<ElementId> = w.doc.locked_set(page).iter().copied().collect();
    if all.is_empty() {
        return out(w, false, "Auf diesem Blatt ist nichts gesperrt.", vec![]);
    }
    let n = match w.doc.set_lock(page, &all, false) {
        Ok(n) => n,
        Err(e) => return out(w, false, e, vec![]),
    };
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
        let Some(model) = self.model(page) else { return vec![] };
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
