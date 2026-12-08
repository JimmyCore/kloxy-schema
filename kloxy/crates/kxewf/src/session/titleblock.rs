//! Change rows of the title block ("Änderung / Datum / Visum").
//!
//! Forms have a few free fields above the labels "Änderung", "Datum" and
//! "Visum" (in `A3-Formular_1`: three rows). They hold ordinary field
//! text, so EWF shows them like text typed by hand.
//!
//! The cells are found from the form itself: the header texts give the
//! columns, free fields (`Feld… kind 0`) above them are the rows.

use super::tables::clip;
use super::Session;
use crate::doc::Doc;

/// One row of the change table (rectangles of the three free fields).
#[derive(Clone, Debug, PartialEq)]
pub struct RowCells {
    pub text: [f64; 4],
    pub date: [f64; 4],
    pub visa: [f64; 4],
}

/// Content of one row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChangeRow {
    pub text: String,
    pub date: String,
    pub visa: String,
}

fn rect_of(o: &crate::doc::Obj) -> Option<[f64; 4]> {
    let r = o.raw_nums("rect").filter(|v| v.len() >= 4)?;
    Some([r[0], r[1], r[2], r[3]])
}

/// The rows of the change table of a page/form, top to bottom (empty if
/// the form has no such table).
pub fn change_row_cells(doc: &Doc) -> Vec<RowCells> {
    let texts: Vec<([f64; 4], String)> = doc.objects.iter().filter(|o| o.raw_kind() == "Text_lck").filter_map(|o| Some((rect_of(o)?, o.text()?.trim().to_string()))).collect();
    let Some(head) = texts.iter().find(|(_, t)| t.starts_with("Änder") || t.starts_with("Aender")) else { return vec![] };
    let hy = head.0[1];
    let in_row = |t: &&([f64; 4], String)| (t.0[1] - hy).abs() < 4.0;
    let datum = texts.iter().filter(in_row).filter(|(r, t)| t == "Datum" && r[0] > head.0[0]).min_by(|a, b| a.0[0].partial_cmp(&b.0[0]).unwrap());
    let visum = texts.iter().filter(in_row).filter(|(r, t)| t == "Visum" && r[0] > head.0[0]).min_by(|a, b| a.0[0].partial_cmp(&b.0[0]).unwrap());
    let (Some(datum), Some(visum)) = (datum, visum) else { return vec![] };
    let fields: Vec<[f64; 4]> = doc
        .objects
        .iter()
        .filter(|o| o.raw_kind().starts_with("Feld") && o.raw_get("kind").map(|k| k.trim() == "0").unwrap_or(false))
        .filter_map(rect_of)
        .filter(|r| r[1] > hy + 8.0 && r[1] < hy + 140.0)
        .collect();
    let near = |r: &[f64; 4], x: f64| (r[0] - x).abs() <= 6.0;
    let mut rows: Vec<RowCells> = Vec::new();
    for t in fields.iter().filter(|r| r[0] >= head.0[0] - 5.0 && r[0] < datum.0[0] - 3.0 && r[2] > 80.0) {
        let same = |r: &&[f64; 4]| (r[1] - t[1]).abs() < 3.0;
        let d = fields.iter().filter(same).find(|r| near(r, datum.0[0]));
        let v = fields.iter().filter(same).find(|r| near(r, visum.0[0]));
        if let (Some(d), Some(v)) = (d, v) {
            rows.push(RowCells { text: *t, date: *d, visa: *v });
        }
    }
    rows.sort_by(|a, b| b.text[1].partial_cmp(&a.text[1]).unwrap());
    rows
}

impl Session {
    /// Number of rows the change table of a page has.
    pub fn change_row_capacity(&mut self, num: i64) -> usize {
        if self.ensure_loaded(num).is_err() {
            return 0;
        }
        self.doc(num).map(|d| change_row_cells(d).len()).unwrap_or(0)
    }

    /// Writes the rows into the change table of a page, oldest row first. If
    /// there are more rows than the form holds, the newest ones are kept.
    /// Unused rows are emptied. Returns the number of rows written (0 if
    /// the form has no change table).
    pub fn write_change_rows(&mut self, num: i64, rows: &[ChangeRow]) -> std::io::Result<usize> {
        self.ensure_loaded(num)?;
        let cells = match self.doc(num) {
            Some(d) => change_row_cells(d),
            None => return Ok(0),
        };
        if cells.is_empty() {
            return Ok(0);
        }
        let shown: &[ChangeRow] = &rows[rows.len().saturating_sub(cells.len())..];
        let mut todo: Vec<([f64; 4], String)> = Vec::new();
        for (k, c) in cells.iter().enumerate() {
            let row = shown.get(k).cloned().unwrap_or_default();
            todo.push((c.text, clip(&row.text, 12.0, c.text[2] - 6.0)));
            todo.push((c.date, clip(&row.date, 12.0, c.date[2] - 4.0)));
            todo.push((c.visa, clip(&row.visa, 12.0, c.visa[2] - 4.0)));
        }
        let doc = self.doc_mut(num).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
        let enc = doc.enc;
        for (r, v) in todo {
            let idx = doc
                .objects
                .iter()
                .position(|o| o.raw_kind().starts_with("Feld") && o.raw_get("kind").map(|k| k.trim() == "0").unwrap_or(false) && rect_of(o).map(|x| super::attrs::same_rect(&x, &r)).unwrap_or(false));
            if let Some(i) = idx {
                if doc.objects[i].text().unwrap_or_default() != v {
                    doc.objects[i].set_text(&v, enc);
                }
            }
        }
        Ok(shown.len())
    }
}
