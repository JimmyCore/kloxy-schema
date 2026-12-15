//! The selection by ids.

use super::{Document, Workspace};

impl Workspace {
    /// Ids of the selection that still exist on `sel_page` (in selection order).
    pub fn sel_ids(&self) -> Vec<kxmodel::ElementId> {
        let Some(m) = self.doc.model(self.view.sel_page()) else { return Vec::new() };
        self.view.selection().iter().copied().filter(|id| m.has(*id)).collect()
    }

    /// Sets the selection on page `page` from ids; what does not exist there is dropped.
    pub fn select_ids(&mut self, page: i64, ids: impl IntoIterator<Item = kxmodel::ElementId>) {
        let m = self.doc.model(page);
        let mut seen = std::collections::HashSet::new();
        let ids = ids.into_iter().filter(|id| m.as_ref().is_some_and(|m| m.has(*id)) && seen.insert(*id)).collect();
        self.view.set_selection(page, ids);
    }

    pub(crate) fn sel_units(&self) -> usize {
        let Some(m) = self.doc.model(self.view.sel_page()) else { return self.view.selection().len() };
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
        self.model(page).and_then(|m| m.at_pos(slot)).expect("Objekt auf dem Blatt")
    }
}
