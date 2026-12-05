//! Sperren: gesperrte Objekte lassen sich nicht mehr wählen, verschieben oder löschen, bis sie wieder frei sind.
//! Die Sperren liegen in `<Name>.schemagpt/sperren.json` neben dem Schema (Plan: `msproject::locks`), das Schema
//! selbst bleibt unverändert. Sperren gehören nicht zum Rückgängig-Verlauf; Formularteile (`_lck`) bleiben wie sie sind.

use crate::base::geometry::GroupBox;
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxmodel::ElementId;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

impl Workspace {
    /// Wo die Sperren des offenen Schemas liegen.
    pub(crate) fn locks_file(&self) -> Option<PathBuf> {
        self.session.as_ref().and_then(msproject::kproject::schema_path).map(|p| msproject::locks::locks_path(&p))
    }

    pub(crate) fn load_locks(&mut self) {
        self.locks = self.locks_file().map(|p| msproject::locks::Locks::load(&p)).unwrap_or_default();
        *self.lock_cache.borrow_mut() = None;
        self.tool.locked_click = None;
    }

    /// Objekte des Blatts, die der Nutzer gesperrt hat (alle Teile eines gesperrten Geräts).
    pub fn locked_set(&self, page: i64) -> Rc<HashSet<ElementId>> {
        if let Some((p, g, s)) = self.lock_cache.borrow().as_ref() {
            if *p == page && *g == self.gen {
                return s.clone();
            }
        }
        let set = match self.session.as_ref().and_then(|s| s.doc(page).zip(s.model(page))) {
            Some((d, m)) if !self.locks.is_empty(page) => self.locks.locked_on(page, d).into_iter().filter_map(|i| m.at_pos(i)).collect(),
            _ => HashSet::new(),
        };
        let set = Rc::new(set);
        *self.lock_cache.borrow_mut() = Some((page, self.gen, set.clone()));
        set
    }

    /// Sperren in die Datei schreiben (Fehler werden nicht verschluckt, sondern gemeldet).
    pub(crate) fn save_locks(&mut self) -> Result<(), String> {
        *self.lock_cache.borrow_mut() = None;
        match self.locks_file() {
            Some(p) => self.locks.save(&p).map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    /// Alle Sperren des Blatts finden ihr Objekt noch (der Schlüssel eines Objekts hängt von seiner Lage ab:
    /// wird ein gesperrtes Objekt verändert, fiele seine Sperre sonst stillschweigend weg).
    pub(crate) fn locks_intact(&self, page: i64) -> bool {
        let Some(keys) = self.locks.pages.get(&page).filter(|k| !k.is_empty()) else { return true };
        let Some(doc) = self.session.as_ref().and_then(|s| s.doc(page)) else { return true };
        let groups = doc.groups();
        let have: HashSet<String> = (0..doc.objects.len()).filter_map(|i| msproject::locks::key(doc, i, &groups)).collect();
        keys.iter().all(|k| have.contains(k))
    }

    pub fn has_locks(&self, page: i64) -> bool {
        !self.locks.is_empty(page)
    }
}

/// Sperren (`on`) oder Entsperren der Auswahl; ohne Auswahl entsperrt es das zuletzt angeklickte gesperrte Objekt.
pub fn protect(w: &mut Workspace, on: bool) -> CommandOut {
    let page = w.sel_page;
    let mut v: Vec<ElementId> = w.sel_ids();
    if v.is_empty() && !on {
        if let Some((p, g, i)) = w.tool.locked_click {
            if g == w.gen {
                let _ = p;
                v = vec![i];
            }
        }
    }
    if v.is_empty() {
        return out(w, false, if on { "Erst die Objekte auswählen, die gesperrt werden sollen." } else { "Erst auf ein gesperrtes Objekt klicken, dann entsperren." }, vec![]);
    }
    // ohne Auswahl gilt das Blatt, auf dem zuletzt geklickt wurde
    let page = if w.selection.is_empty() { w.tool.locked_click.map(|c| c.0).unwrap_or(page) } else { page };
    let (Some(doc), Some(m)) = (w.session.as_ref().and_then(|s| s.doc(page)), w.session.as_ref().and_then(|s| s.model(page))) else { return out(w, false, "Kein Blatt gewählt.", vec![]) };
    // die Sperrdatei schlüsselt nach Lage und Platz (Etappe E2.3)
    let slots: Vec<usize> = v.iter().filter_map(|i| m.pos_of(*i)).collect();
    let n = w.locks.set(page, doc, &slots, on);
    // Zeichnungsteile, die EWF selbst sperrt (`_lck`, etwa das Formular), werden beim Entsperren ebenfalls frei
    let native: Vec<ElementId> = if on { Vec::new() } else { v.iter().copied().filter(|i| doc.obj(*i).is_some_and(|o| o.is_locked())).collect() };
    if !native.is_empty() {
        w.checkpoint();
        if let Some(s) = w.session.as_mut() {
            s.set_protected(page, &native, false);
        }
    }
    if let Err(e) = w.save_locks() {
        // Zustand und Datei sollen nicht auseinanderlaufen: die Änderung zurücknehmen
        w.locks.set(page, w.session.as_ref().and_then(|s| s.doc(page)).expect("Blatt vorhanden: weiter oben gelesen"), &slots, !on);
        *w.lock_cache.borrow_mut() = None;
        return out(w, false, format!("Sperren konnten nicht gespeichert werden: {e}"), vec![]);
    }
    w.tool.locked_click = None;
    if on {
        w.selection.clear();
    }
    w.touch(page);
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
    let page = if w.selection.is_empty() { w.tool.locked_click.map(|c| c.0).unwrap_or(w.sel_page) } else { w.sel_page };
    let n = w.locks.clear(page);
    if let Err(e) = w.save_locks() {
        return out(w, false, format!("Sperren konnten nicht gespeichert werden: {e}"), vec![]);
    }
    if n == 0 {
        return out(w, false, "Auf diesem Blatt ist nichts gesperrt.", vec![]);
    }
    w.touch(page);
    out(w, true, format!("Alle Sperren auf Blatt {page} aufgehoben ({n})."), vec![page])
}

/// Strg+Umschalt+L: Auswahl sperren, ohne Auswahl das zuletzt angeklickte gesperrte Objekt freigeben.
pub fn toggle(w: &mut Workspace) -> CommandOut {
    let on = !w.selection.is_empty();
    protect(w, on)
}

impl Workspace {
    /// Rahmen der gesperrten Objekte eines Blatts (ein Gerät mit allen Teilen ein Rahmen), für die Kennzeichnung im Bild.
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
            let b = msproject::geom::prim_bbox(&it.prim);
            if !(b[0].is_finite() && b[1].is_finite() && b[2].is_finite() && b[3].is_finite()) {
                continue;
            }
            let g = model.device_of(o).map(|d| d.id);
            // bei Geräten zählt nur das Symbol selbst, nicht seine Texte und Querverweise
            if g.is_some() && !matches!(model.what(o), kxmodel::What::Device { part: kxmodel::DevPart::Symbol, .. }) {
                continue;
            }
            // Einzelobjekte (ohne Gruppe) behalten je ihren eigenen Rahmen
            match boxes.iter_mut().find(|(k, _)| g.is_some() && *k == g) {
                Some((_, bb)) => *bb = [bb[0].min(b[0]), bb[1].min(b[1]), bb[2].max(b[2]), bb[3].max(b[3])],
                None => boxes.push((g, b)),
            }
        }
        boxes.into_iter().map(|(_, b)| b).collect()
    }
}
