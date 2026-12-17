//! Transaction: the state before a series of changes. What happened since, `Tx::changes` gives as operations of the
//! model (`kxmodel::op`); `Tx::rollback` takes everything back (all or nothing).
//!
//! The AI proposal is an open transaction: new, deleted and changed follow from the operations, not from counters of
//! the single tools or from places in the object list.
//!
//! `Before` is the light part of it: only the pointers to the loaded sheets and their models as far as they were
//! built, without the project file. It costs hardly anything and may therefore be taken before every mouse input; the
//! rules (`kxsdk::api::rules`) read from it what a step changed and how it was before.

use super::*;
use kxmodel::op::{self, Change};
use kxmodel::{ElementId, Sheet};
use std::sync::{Arc, Mutex};

/// The loaded sheets at the start of a step, only as shared pointers (no copying).
#[derive(Clone, Default)]
pub struct Before {
    pages: Vec<(i64, Arc<Doc>, bool)>,
    /// models of these sheets that were already built at the start
    models: Vec<(i64, Arc<Sheet>)>,
}

impl Before {
    /// Sheet `page` at the start: loaded from the state, else as saved; `None` for a sheet that did not exist.
    pub fn doc(&self, s: &Session, page: i64) -> Option<Arc<Doc>> {
        if let Some((_, d, _)) = self.pages.iter().find(|p| p.0 == page) {
            return Some(d.clone());
        }
        s.project().and_then(|p| p.load_page(page).ok()).map(Arc::new)
    }

    /// Model of sheet `page` at the start: the one built then, else read from the sheet as it was.
    pub fn model(&self, s: &Session, page: i64) -> Option<Arc<Sheet>> {
        if let Some((_, m)) = self.models.iter().find(|m| m.0 == page) {
            return Some(m.clone());
        }
        self.doc(s, page).map(|d| Arc::new(crate::model::sheet(&d)))
    }

    /// Did sheet `page` change since the start?
    pub fn changed(&self, s: &Session, page: i64) -> bool {
        let Some(cur) = s.pages.get(&page) else { return false };
        match self.pages.iter().find(|p| p.0 == page) {
            Some((_, d, _)) => !Arc::ptr_eq(d, &cur.doc) && d.gen() != cur.doc.gen(),
            // not loaded at the start: changed if it was edited since
            None => cur.dirty,
        }
    }

    /// Loaded sheets that changed since the start, ascending.
    pub fn changed_pages(&self, s: &Session) -> Vec<i64> {
        s.pages.keys().copied().filter(|p| self.changed(s, *p)).collect()
    }

    /// The changed sheets back to the start (only the sheets, not the project file): for steps without an undo point. A
    /// sheet that was not loaded at the start comes from disk again.
    pub fn restore_pages(&self, s: &mut Session) {
        for page in self.changed_pages(s) {
            match self.pages.iter().find(|p| p.0 == page) {
                Some((_, d, dirty)) => {
                    if let Some(p) = s.pages.get_mut(&page) {
                        p.doc = d.clone();
                        p.dirty = *dirty;
                    }
                }
                None => {
                    s.pages.remove(&page);
                }
            }
        }
    }
}

impl Session {
    /// The loaded sheets now, as pointers, with the models already built for them (see [`Before`]).
    pub fn before(&self) -> Before {
        let cache = self.model_cache.lock().unwrap_or_else(|e| e.into_inner());
        let models = self.pages.iter().filter_map(|(n, p)| cache.get(n).filter(|c| c.0 == p.doc.gen()).map(|c| (*n, c.1.clone()))).collect();
        Before { pages: self.pages.iter().map(|(n, p)| (*n, p.doc.clone(), p.dirty)).collect(), models }
    }
}

/// An open transaction.
pub struct Tx {
    base: Snapshot,
    /// the loaded sheets at the start (the same pointers as in `base`)
    before: Before,
    /// sheets (number, title) at the start
    pages: Vec<(i64, String)>,
    /// models of the sheets at the start, built once (that state does not change any more)
    models: Mutex<HashMap<i64, Option<Arc<Sheet>>>>,
}

impl Session {
    /// Starts a transaction: keeps the state now (pointers to the shared sheets, hardly any cost).
    pub fn begin(&self) -> Tx {
        Tx { base: self.snapshot(), before: self.before(), pages: self.page_list(), models: Mutex::new(HashMap::new()) }
    }
}

impl Tx {
    /// Did the sheet exist at the start?
    pub fn had_page(&self, page: i64) -> bool {
        self.pages.iter().any(|p| p.0 == page)
    }

    /// The sheets (number, title) at the start.
    pub fn sheets(&self) -> Vec<(i64, String)> {
        self.pages.clone()
    }

    /// The model of sheet `page` at the start; `None` for a sheet that did not exist then.
    pub fn model(&self, s: &Session, page: i64) -> Option<Arc<Sheet>> {
        self.base_model(s, page)
    }

    /// The state at the start.
    pub fn start(&self) -> &Snapshot {
        &self.base
    }

    /// Numbers of the sheets at the start.
    pub fn base_pages(&self) -> impl Iterator<Item = i64> + '_ {
        self.pages.iter().map(|p| p.0)
    }

    /// The loaded sheets at the start.
    pub fn before(&self) -> &Before {
        &self.before
    }

    /// The sheet at the start: from the state, else from disk (a sheet not loaded at the start is the saved one).
    fn base_doc(&self, s: &Session, page: i64) -> Option<Arc<Doc>> {
        if !self.had_page(page) {
            return None;
        }
        self.before.doc(s, page)
    }

    fn base_model(&self, s: &Session, page: i64) -> Option<Arc<Sheet>> {
        let mut m = self.models.lock().unwrap_or_else(|e| e.into_inner());
        m.entry(page).or_insert_with(|| if self.had_page(page) { self.before.model(s, page) } else { None }).clone()
    }

    /// From this id on everything on `page` is new: ids are never given again, new ones are larger than all at the
    /// start. On a new sheet everything is new.
    pub fn new_from(&self, s: &Session, page: i64) -> ElementId {
        ElementId::from_u32(self.base_doc(s, page).map(|d| d.next_free_id()).unwrap_or(0))
    }

    /// Operations on sheet `page` since the start (empty if the sheet is gone).
    pub fn page_ops(&self, s: &Session, page: i64) -> Vec<op::Op> {
        if !self.before.changed(s, page) {
            return Vec::new();
        }
        let Some(after) = s.model(page) else { return Vec::new() };
        match self.base_model(s, page) {
            Some(before) => op::diff(&before, &after),
            None => op::diff(&Sheet::default(), &after),
        }
    }

    /// Everything that happened since the start: sheets new, deleted, renamed, and the operations per changed sheet.
    pub fn changes(&self, s: &Session) -> Vec<Change> {
        let now = s.page_list();
        let mut out = Vec::new();
        for (n, t) in &self.pages {
            match now.iter().find(|p| p.0 == *n) {
                None => out.push(Change::RemovePage { page: *n, title: t.clone() }),
                Some((_, nt)) if nt != t => out.push(Change::RenamePage { page: *n, from: t.clone(), to: nt.clone() }),
                _ => {}
            }
        }
        for (n, t) in &now {
            if !self.had_page(*n) {
                out.push(Change::AddPage { page: *n, title: t.clone() });
            }
            let ops = self.page_ops(s, *n);
            if !ops.is_empty() {
                out.push(Change::Page { page: *n, ops });
            }
        }
        out
    }

    /// Takes everything since the start back; the sheets are exactly as at the start afterwards (not marked changed
    /// either).
    pub fn rollback(self, s: &mut Session) {
        s.restore_exact(self.base);
    }

    /// What happened since the start, as a reversible change (for the AI proposal: one per tool).
    pub fn delta(&self, s: &Session) -> Delta {
        Delta::between(&self.base, &s.snapshot())
    }

    /// Sheets and project file that are exactly as at the start again no longer count as changed (after discarding a
    /// proposal; while it is open nothing is saved, so the state on disk is still the one of the start).
    pub fn settle(&self, s: &mut Session) {
        for (n, d, dirty) in &self.base.pages {
            if let Some(p) = s.pages.get_mut(n) {
                if !*dirty && p.dirty && (Arc::ptr_eq(&p.doc, d) || (p.doc.ids() == d.ids() && p.doc.to_bytes() == d.to_bytes())) {
                    p.dirty = false;
                }
            }
        }
        if let (Some(m), false) = (&self.base.main, self.base.main_modified) {
            if let Some(p) = s.project_mut().filter(|p| p.main == *m) {
                p.clear_modified();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxmodel::op::{Act, Elem};

    /// Sample project Mehrzweckhalle Nord (changed in memory only, never saved).
    fn demo() -> Session {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
        Session::open(&p).expect("sample project Mehrzweckhalle Nord")
    }

    #[test]
    fn a_transaction_names_what_changed_and_rolls_back() {
        let mut s = demo();
        let page = 102;
        s.ensure_loaded(page).unwrap();
        let m = s.model(page).unwrap();
        let dev = m.devices.iter().find(|d| !d.tag().is_empty() && d.role == kxmodel::Role::Main).unwrap().clone();
        let wire = m.wires[0].id;
        let tx = s.begin();
        assert!(tx.changes(&s).is_empty(), "nothing changed yet");
        s.move_objects(page, &dev.members, 20.0, 0.0);
        s.delete_objects(page, &[wire]);
        s.add_point(page, [33.0, 44.0]);
        let ops = tx.page_ops(&s, page);
        let acts: Vec<(&Elem, &Act)> = ops.iter().map(|o| (&o.elem, &o.act)).collect();
        assert!(acts.iter().any(|(e, a)| matches!(e, Elem::Device { tag, .. } if *tag == dev.tag()) && **a == Act::Move { by: [20.0, 0.0] }), "{ops:?}");
        assert!(ops.iter().any(|o| o.id == wire && o.act == Act::Remove), "{ops:?}");
        let new = ops.iter().find(|o| o.act == Act::Add).expect("new junction");
        assert_eq!(new.elem, Elem::Junction { at: [33.0, 44.0] });
        assert!(new.id >= tx.new_from(&s, page), "new ids lie above all old ones");
        let c = op::count(&tx.changes(&s));
        // the device and the wires whose ends go along at its pins
        let stretched = ops.iter().filter(|o| matches!(o.elem, Elem::Wire { .. }) && o.act == Act::Change).count();
        assert!(stretched > 0, "{ops:?}");
        assert_eq!((c.added, c.removed, c.changed, c.pages), (1, 1, 1 + stretched, 0));
        tx.rollback(&mut s);
        assert!(!s.pages[&page].dirty, "taken back there is nothing to save");
        assert_eq!(*s.model(page).unwrap(), *m, "all back");
    }

    #[test]
    fn before_keeps_the_models_built_so_far() {
        let mut s = demo();
        s.ensure_loaded(102).unwrap();
        s.ensure_loaded(103).unwrap();
        let built = s.model(102).unwrap();
        let before = s.before();
        s.add_point(102, [33.0, 44.0]);
        assert!(Arc::ptr_eq(&before.model(&s, 102).unwrap(), &built), "the model built before the step, not read again");
        assert_eq!(*before.model(&s, 103).unwrap(), *s.model(103).unwrap(), "not built yet: read from the sheet as it was");
    }

    #[test]
    fn a_new_page_is_one_change_with_its_content() {
        let mut s = demo();
        let like = 102;
        s.ensure_loaded(like).unwrap();
        let tx = s.begin();
        let mut doc = s.doc(like).unwrap().clone();
        doc.objects.retain(|o| o.is_locked());
        let num = s.page_list().iter().map(|p| p.0).max().unwrap() + 1;
        s.add_page_doc(num, doc, "Neu").unwrap();
        s.add_point(num, [100.0, 100.0]);
        let ch = tx.changes(&s);
        assert!(ch.contains(&Change::AddPage { page: num, title: "Neu".into() }), "{ch:?}");
        assert_eq!(tx.new_from(&s, num), ElementId::from_u32(0), "on a new sheet everything is new");
        assert_eq!(op::count(&ch).added, 1, "the form does not count, the point does: {ch:?}");
        tx.rollback(&mut s);
        assert!(!s.page_list().iter().any(|p| p.0 == num));
    }
}
