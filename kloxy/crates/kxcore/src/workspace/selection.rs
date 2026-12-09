//! The selection by ids and, for tests, by positions in the object list.

use super::{Document, Workspace};

impl Workspace {
    /// Positions of the selection in the object list of `sel_page`, in selection order; what no longer exists is dropped.
    /// Only for tests that find objects through the object list; domain logic uses `sel_ids` (ratchet `raw_access.rs`).
    #[doc(hidden)]
    pub fn sel(&self) -> Vec<usize> {
        use kxewf::model::Slot;
        let Some(m) = self.doc.session.as_ref().and_then(|s| s.model(self.view.sel_page())) else { return Vec::new() };
        self.view.selection().iter().filter(|id| m.has(**id)).map(|id| id.slot_in(&m)).collect()
    }

    /// Sets the selection on `sel_page` from positions of the object list (first `sel_page`, then this). Only for tests.
    #[doc(hidden)]
    pub fn set_sel(&mut self, slots: impl IntoIterator<Item = usize>) {
        use kxewf::model::Slot;
        let page = self.view.sel_page();
        let Some(m) = self.doc.session.as_ref().and_then(|s| s.model(page)) else {
            self.view.clear_selection();
            return;
        };
        let ids = slots.into_iter().filter(|i| m.at_pos(*i).is_some()).map(|i| i.eid(&m)).collect();
        self.view.set_selection(page, ids);
    }

    /// Sets the selection on page `page` from positions. Only for tests; domain logic uses `select_ids`.
    #[doc(hidden)]
    pub fn select(&mut self, page: i64, slots: impl IntoIterator<Item = usize>) {
        self.view.set_sel_page(page);
        self.set_sel(slots);
    }

    /// Ids of the selection that still exist on `sel_page` (in selection order).
    pub fn sel_ids(&self) -> Vec<kxmodel::ElementId> {
        let Some(m) = self.doc.session.as_ref().and_then(|s| s.model(self.view.sel_page())) else { return Vec::new() };
        self.view.selection().iter().copied().filter(|id| m.has(*id)).collect()
    }

    /// Sets the selection on page `page` from ids; what does not exist there is dropped.
    pub fn select_ids(&mut self, page: i64, ids: impl IntoIterator<Item = kxmodel::ElementId>) {
        let m = self.doc.session.as_ref().and_then(|s| s.model(page));
        let mut seen = std::collections::HashSet::new();
        let ids = ids.into_iter().filter(|id| m.as_ref().is_some_and(|m| m.has(*id)) && seen.insert(*id)).collect();
        self.view.set_selection(page, ids);
    }

    pub(crate) fn sel_units(&self) -> usize {
        let Some(m) = self.doc.session.as_ref().and_then(|s| s.model(self.view.sel_page())) else { return self.view.selection().len() };
        let mut keys = std::collections::BTreeSet::new();
        for i in self.sel_ids() {
            keys.insert(m.group_of(i).map(|g| g.id).unwrap_or(i));
        }
        keys.len()
    }
}

impl Document {
    /// Id of the object at position `slot` (tests that find objects through the object list).
    #[cfg(test)]
    pub(crate) fn id_at(&self, page: i64, slot: usize) -> kxmodel::ElementId {
        self.session.as_ref().and_then(|s| s.model(page)).and_then(|m| m.at_pos(slot)).expect("Objekt auf dem Blatt")
    }
}
