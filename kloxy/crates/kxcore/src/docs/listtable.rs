//! Lists as tables to edit in the workspace: a change in a table is one undo step through the same session functions as
//! the properties on the sheet, then the list sheets follow. Also: add missing list sheets, Excel output, order of the
//! terminal plan.

use crate::docs::articles::default_paths;
use crate::docs::lists::SheetOut;
use crate::workspace::{Document, Workspace};
use kxdocs::lists::{self as li, CellRefusal, CellSet, ListField, SetPlan};
use kxewf::session::listrows::TerminalOrder;
use kxewf::session::Session;
use kxmodel::PlacementId;
use serde::Serialize;
use std::path::Path;

/// What setting cells of a list did: the message, how many cells were set, the cells that could not be set.
#[derive(Serialize, Clone, Debug)]
pub struct CellsOut {
    pub message: String,
    pub set: usize,
    pub refused: Vec<CellRefusal>,
}

impl Workspace {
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
        Ok(SheetOut { message: format!("Listenblatt {pages} ergänzt."), page: added[0], changed: self.doc.page_nums(), info: self.info() })
    }

    /// Cells of a list set by the user ([`Document::list_set_cells`]), checked by the rules like an input on the sheet:
    /// a step that breaks one is taken back completely, and the cells whose devices it concerns are refused with the
    /// rule's message.
    pub fn list_set_cells(&mut self, cells: &[CellSet], valid_only: bool) -> Result<CellsOut, String> {
        let guard = self.doc.rule_guard();
        let out = self.doc.list_set_cells(cells, valid_only)?;
        let Some(breach) = self.breach(&guard) else { return Ok(out) };
        let refused = self.doc.session.as_ref().map(|s| cells_hit(s, cells, &breach)).unwrap_or_default();
        self.take_back(guard);
        Ok(CellsOut { message: format!("{} Nichts geändert.", breach.text), set: 0, refused })
    }
}

/// The cells whose devices hold an element the rule names; every cell when none does.
fn cells_hit(s: &Session, cells: &[CellSet], r: &kxsdk::rules::Refusal) -> Vec<CellRefusal> {
    let hit: Vec<PlacementId> = s
        .model(r.page)
        .map(|m| r.ids.iter().filter_map(|id| m.device_of(*id).and_then(|d| d.placement).or_else(|| m.loose_texts.iter().find(|t| t.id == *id).and_then(|t| t.placement))).collect())
        .unwrap_or_default();
    let blocked = |c: &CellSet| hit.is_empty() || c.syms.iter().any(|id| hit.contains(id));
    cells.iter().enumerate().filter(|(_, c)| blocked(c)).map(|(index, _)| CellRefusal { index, reason: r.text.clone() }).collect()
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

    /// Devices the open AI proposal changed by its own tools (not what the user did beside it): the grid shows their
    /// rows in the AI colour.
    pub fn proposal_placements(&self) -> Vec<PlacementId> {
        let Some(p) = self.proposal.current.as_ref() else { return vec![] };
        let mut out: Vec<PlacementId> = Vec::new();
        for (page, id) in self.proposal_touched(p) {
            let Some(m) = self.model(page) else { continue };
            let placement = m.device_of(id).and_then(|d| d.placement).or_else(|| m.loose_texts.iter().find(|t| t.id == id).and_then(|t| t.placement));
            if let Some(pl) = placement.filter(|pl| !out.contains(pl)) {
                out.push(pl);
            }
        }
        out.sort();
        out
    }

    /// Sets a value in rows of a list (one cell of the grid, or the AI); see [`Document::list_set_cells`].
    pub fn list_set(&mut self, field: ListField, syms: &[PlacementId], value: &str) -> Result<String, String> {
        let out = self.list_set_cells(&[CellSet { field, syms: syms.to_vec(), value: value.to_string(), tag: None, wires: vec![], objects: vec![], page: 0 }], false)?;
        match out.refused.into_iter().next() {
            Some(r) => Err(r.reason),
            None => Ok(out.message),
        }
    }

    /// Sets cells of a list in one undo step: per device the same function as in the properties, then the list sheets
    /// follow. When a cell cannot be set nothing changes and the result names the cells with the reason; with
    /// `valid_only` the others are set.
    pub fn list_set_cells(&mut self, cells: &[CellSet], valid_only: bool) -> Result<CellsOut, String> {
        // a list over objects of the project file writes them there, for either store
        if cells.iter().any(|c| !c.objects.is_empty() || (c.field.project_key().is_some() && c.field != ListField::Typ)) {
            return self.project_cells(cells, valid_only);
        }
        let Some(s) = self.session.as_ref() else { return self.list_set_cells_model(cells, valid_only) };
        if s.project().is_none() {
            return Err(li::NOT_A_PROJECT.into());
        }
        // the AI changes lists inside its proposal, the user only after accepting it
        self.proposal.project_guard()?;
        let (plans, refused) = li::plan_cells(s, cells);
        if plans.is_empty() || !(refused.is_empty() || valid_only) {
            let message = match refused.len() {
                0 => "Nichts zu setzen.".to_string(),
                1 => format!("{} Nichts geändert.", refused[0].reason),
                n => format!("{n} Zellen lassen sich nicht setzen. Nichts geändert."),
            };
            return Ok(CellsOut { message, set: 0, refused });
        }
        self.checkpoint();
        let paths = default_paths();
        let todo: Vec<(&SetPlan, &str)> = plans.iter().map(|(i, p)| (p, cells[*i].value.as_str())).collect();
        let msg = li::apply_cells(self.session.as_mut().expect("project open: checked above"), &todo, &paths);
        self.touch_all();
        let message = if refused.is_empty() { msg } else { format!("{msg} {} übersprungen.", refused.len()) };
        Ok(CellsOut { message, set: plans.len(), refused })
    }

    /// Order of the terminal plan: by strip and number, or as inserted (EWF). Kept in the project file; the list sheets
    /// follow (one undo step if rows change).
    pub fn list_set_terminal_order(&mut self, ewf: bool) -> Result<String, String> {
        // a kloxy schematic has no insertion order to follow: its terminal plan is by strip and number
        if self.kloxy.is_some() {
            return if ewf { Err("«Wie eingefügt» gibt es in KXS-Schemas nicht: der Klemmenplan folgt Leiste und Nummer.".into()) } else { Ok("Klemmenplan nach Leiste und Nummer.".into()) };
        }
        if self.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err(li::NOT_A_PROJECT.into());
        }
        self.ensure_kp();
        if let Some(kp) = self.kp.as_mut() {
            kp.terminals_ewf_order = ewf;
        }
        if let Some(s) = self.session.as_mut() {
            s.terminal_order = if ewf { TerminalOrder::Ewf } else { TerminalOrder::Strip };
        }
        crate::docs::projdata::sidecar_changed(self);
        let (n, _) = self.list_rebuild()?;
        let how = if ewf { "wie eingefügt" } else { "nach Leiste und Nummer" };
        Ok(if n > 0 { format!("Klemmenplan {how}; {n} Listen neu aufgebaut.") } else { format!("Klemmenplan {how}.") })
    }
}
