//! Project attributes written into the schema with EWF's own means:
//!
//! * the project header texts `txt`/`tx1`/`tx2` of main.ewm, shown on every
//!   page by the form fields `Pro_0`/`Pro_1`/`Pro_2`;
//! * free form fields (`Feld… kind 0`, e.g. next to "Bearb.", "Gepr.").
//!   A field is identified by its rectangle; all pages that use the same
//!   form get the value. EWF sees ordinary field texts only.

use super::Session;

pub use kxmodel::form::{same_rect, FreeField};

const HEADER_KEYS: [&str; 3] = ["txt", "tx1", "tx2"];

impl Session {
    /// Free form fields of a page with a guessed label: a form text left of the field in the same row, otherwise the
    /// nearest one above.
    pub fn free_fields(&self, num: i64) -> Vec<FreeField> {
        self.model(num).map(|m| kxmodel::form::free_fields(&m)).unwrap_or_default()
    }

    /// Writes field values on all pages that have a free field at the given
    /// position. Returns the number of changed fields.
    pub fn apply_field_values(&mut self, values: &[([f64; 4], String)]) -> std::io::Result<usize> {
        if values.is_empty() {
            return Ok(0);
        }
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut changed = 0;
        for n in nums {
            self.ensure_loaded(n)?;
            let Some(m) = self.model(n) else { continue };
            for (id, text) in kxmodel::form::plan_fields([(n, &*m)], values).into_iter().map(|(_, id, t)| (id, t)) {
                if self.set_form_text(n, id, &text) {
                    changed += 1;
                }
            }
        }
        Ok(changed)
    }

    /// Sets the text of a part of the form. The field keeps its frame: it belongs to the form, only the text changes.
    pub fn set_form_text(&mut self, num: i64, id: kxmodel::ElementId, text: &str) -> bool {
        let Some(slot) = self.doc(num).and_then(|d| d.slot_of(id.as_u32())) else { return false };
        let Some(doc) = self.doc_mut(num) else { return false };
        let enc = doc.enc;
        match doc.objects.get_mut(slot) {
            Some(o) => {
                o.set_text(text, enc);
                true
            }
            None => false,
        }
    }

    /// Project header texts (`Pro_0`, `Pro_1`, `Pro_2`).
    pub fn project_header(&self) -> [String; 3] {
        let p = self.project();
        HEADER_KEYS.map(|k| p.and_then(|p| p.header(k)).unwrap_or_default())
    }

    /// Sets project header text `i` (0..2) and updates the fields on all pages.
    pub fn set_project_header(&mut self, i: usize, value: &str) -> std::io::Result<bool> {
        let Some(key) = HEADER_KEYS.get(i) else { return Ok(false) };
        let Some(p) = self.project_mut() else { return Ok(false) };
        if p.header(key).unwrap_or_default() == value {
            return Ok(false);
        }
        if let Some(h) = p.main_mut().section_mut("HEADER") {
            h.set(key, value);
        }
        p.mark_modified();
        self.update_fields()?;
        Ok(true)
    }
}
