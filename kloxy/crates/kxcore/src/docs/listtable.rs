//! Lists as tables to edit in the workspace: a change in a table is one undo step through the same session functions as
//! the properties on the sheet, then the list sheets follow. Also: add missing list sheets, Excel output, order of the
//! terminal plan.

use crate::docs::articles::default_paths;
use crate::docs::lists::SheetOut;
use crate::out::all_pages;
use crate::workspace::{Document, Workspace};
use kxdocs::lists::{self as li, ListField};
use kxewf::session::listrows::TerminalOrder;
use kxmodel::PlacementId;
use std::path::Path;

impl Workspace {
    /// Sets a value in rows of a list: per device the same function as in the properties, all in one undo step; then the
    /// list sheets follow. Returns the message.
    pub fn list_set(&mut self, field: ListField, syms: &[PlacementId], value: &str) -> Result<String, String> {
        let s = self.doc.session.as_ref().ok_or_else(|| li::NOT_A_PROJECT.to_string())?;
        if s.project().is_none() {
            return Err(li::NOT_A_PROJECT.into());
        }
        // the AI changes lists inside its proposal, the user only after accepting it
        if self.project_work_waits() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let plan = li::plan_set(s, field, syms, value)?;
        self.doc.checkpoint();
        let paths = default_paths();
        let msg = li::apply_set(self.doc.session.as_mut().expect("project open: checked above"), &plan, value, &paths);
        self.doc.touch_all();
        Ok(msg)
    }

    /// Adds list sheets until the rows suffice for all entries (bill of materials, terminal plan, cable list); `kind`
    /// empty: all kinds that have a sheet already. One undo step per new sheet.
    pub fn list_fill(&mut self, kind: Option<&str>) -> Result<SheetOut, String> {
        let mut added: Vec<i64> = Vec::new();
        for _ in 0..50 {
            let ov = self.doc.list_overview();
            let Some(st) = ov.stats.iter().find(|s| !s.fits && s.kind != "inhalt" && kind.map(|k| k == s.kind).unwrap_or_else(|| ov.sheets.iter().any(|x| x.kind == s.kind))) else { break };
            let k = st.kind.clone();
            let before = st.capacity;
            // the same look as the last sheet of this kind: it serves as the template when the project is saved
            let r = self.list_add_sheet(&k, None, None, None)?;
            added.push(r.page);
            let after = self.doc.list_overview().stats.iter().find(|s| s.kind == k).map(|s| s.capacity).unwrap_or(0);
            if after <= before {
                break;
            }
        }
        if added.is_empty() {
            return Ok(SheetOut { message: "Die Listenblätter reichen schon.".into(), page: 0, changed: vec![], info: self.info() });
        }
        let pages = added.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
        Ok(SheetOut { message: format!("Listenblatt {pages} ergänzt."), page: added[0], changed: all_pages(self), info: self.info() })
    }

    /// Order of the terminal plan: by strip and number, or as inserted (EWF). Kept in the project file; the list sheets
    /// follow (one undo step if rows change).
    pub fn list_set_terminal_order(&mut self, ewf: bool) -> Result<String, String> {
        if self.doc.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err(li::NOT_A_PROJECT.into());
        }
        crate::docs::projdata::ensure_kp(self);
        if let Some(kp) = self.doc.kp.as_mut() {
            kp.terminals_ewf_order = ewf;
        }
        if let Some(s) = self.doc.session.as_mut() {
            s.terminal_order = if ewf { TerminalOrder::Ewf } else { TerminalOrder::Strip };
        }
        crate::docs::projdata::sidecar_save(self)?;
        let (n, _) = self.list_rebuild()?;
        let how = if ewf { "wie eingefügt" } else { "nach Leiste und Nummer" };
        Ok(if n > 0 { format!("Klemmenplan {how}; {n} Listen neu aufgebaut.") } else { format!("Klemmenplan {how}.") })
    }
}

impl Document {
    /// Lists as one Excel file, each kind a worksheet. Returns the number of data rows.
    pub fn list_export_xlsx(&mut self, kinds: &[String], to: &Path) -> Result<usize, String> {
        let lists = kinds.iter().map(|k| self.table_data(k)).collect::<Result<Vec<_>, String>>()?;
        li::write_xlsx(lists, to)
    }

    /// Terminal plan by strip and number (else as inserted)?
    pub fn list_terminals_sorted(&self) -> bool {
        self.session.as_ref().map(|s| s.terminal_order == TerminalOrder::Strip).unwrap_or(true)
    }
}
