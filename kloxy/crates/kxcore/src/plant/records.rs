//! What the project keeps besides its sheets: its project records.

use crate::workspace::Document;
use kxsdk::api::project::sheetkind::SheetKind;
use kxsdk::api::project::sidecar::KProject;
use std::collections::BTreeMap;

impl Document {
    /// The plant record as the lists and rules read it, made from the records of the project (names of plants and places,
    /// devices supplied by others, the PLC, the list sheets).
    pub(crate) fn plant_view(&self) -> Option<KProject> {
        let k = self.kloxy.as_ref()?;
        let mut kp = super::structure::names_of(k.levels());
        kp.foreign = k.folder.data.devices.iter().filter(|d| d.attrs.foreign).map(|d| kxmodel::DeviceId::from_i64(d.id)).collect();
        let plc = k.plc().cloned().unwrap_or_default();
        kp.controllers = plc.controllers.clone();
        kp.plc = kxmodel::PlcRecord { controllers: vec![], ..plc };
        kp.table_pages = self.all_table_pages();
        kp.plant = self.plant_model().map(std::borrow::Cow::into_owned).unwrap_or_default();
        Some(kp)
    }

    /// Every list that was written on sheets, by its key, with the page numbers.
    pub(crate) fn all_table_pages(&self) -> BTreeMap<String, Vec<i64>> {
        match &self.kloxy {
            Some(k) => k.folder.data.project.tables.keys().map(|key| (key.clone(), kxdocs::lists::numbers_of(k, &k.table_sheets(key)))).collect(),
            None => BTreeMap::new(),
        }
    }

    /// The sheets a list was written on (`devices`, `io`, `parts` …), by page number; empty when it was not.
    pub fn table_pages(&self, key: &str) -> Vec<i64> {
        match &self.kloxy {
            Some(k) => kxdocs::lists::numbers_of(k, &k.table_sheets(key)),
            None => Vec::new(),
        }
    }

    /// The sheet kinds the person chose, by page number; a page whose kind is estimated is not in it.
    pub fn sheet_kinds(&self) -> BTreeMap<i64, SheetKind> {
        self.page_nums().into_iter().map(|n| (n, self.sheet_choice(n))).filter(|(_, k)| *k != SheetKind::Auto).collect()
    }

    /// The controllers of the I/O list: the names or tags the person chose; empty while the defaults apply.
    pub fn controllers(&self) -> Vec<String> {
        self.plc_record().controllers
    }
}
