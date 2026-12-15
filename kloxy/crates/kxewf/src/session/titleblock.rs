//! Change rows of the title block ("Änderung / Datum / Visum").
//!
//! Forms have a few free fields above the labels "Änderung", "Datum" and
//! "Visum" (in `A3-Formular_1`: three rows). They hold ordinary field
//! text, so EWF shows them like text typed by hand.
//!
//! The cells are found from the form itself: the header texts give the
//! columns, free fields (`Feld… kind 0`) above them are the rows.

use super::Session;
use crate::doc::Doc;

pub use kxmodel::form::titleblock::{plan_change_rows, rows_of, ChangeRow, RowCells};

/// The rows of the change table of a page/form, top to bottom (empty if the form has no such table).
pub fn change_row_cells(doc: &Doc) -> Vec<RowCells> {
    rows_of(&crate::model::sheet(doc))
}

impl Session {
    /// Number of rows the change table of a page has.
    pub fn change_row_capacity(&mut self, num: i64) -> usize {
        if self.ensure_loaded(num).is_err() {
            return 0;
        }
        self.model(num).map(|m| rows_of(&m).len()).unwrap_or(0)
    }

    /// Writes the rows into the change table of a page, oldest row first. If
    /// there are more rows than the form holds, the newest ones are kept.
    /// Unused rows are emptied. Returns the number of rows written (0 if
    /// the form has no change table).
    pub fn write_change_rows(&mut self, num: i64, rows: &[ChangeRow]) -> std::io::Result<usize> {
        self.ensure_loaded(num)?;
        let Some(m) = self.model(num) else { return Ok(0) };
        let (edits, shown) = plan_change_rows(&m, rows);
        for (id, text) in edits {
            self.set_form_text(num, id, &text);
        }
        Ok(shown)
    }
}
