//! Change rows of the title block ("Änderung / Datum / Visum"): the cells of the form and what is written into them.

use super::{same_rect, xywh, FREE_FIELD};
use crate::table::clip;
use crate::{ElementId, FormItem, FormKind, Sheet};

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

/// The rows of the change table of a sheet of the model, top to bottom.
pub fn rows_of(m: &Sheet) -> Vec<RowCells> {
    let rect_of = |f: &FormItem| f.bbox.map(xywh);
    let texts: Vec<([f64; 4], String)> = m.form_items.iter().filter(|f| f.kind == FormKind::Other).filter_map(|f| Some((rect_of(f)?, f.text.as_deref()?.trim().to_string()))).collect();
    let Some(head) = texts.iter().find(|(_, t)| t.starts_with("Änder") || t.starts_with("Aender")) else { return vec![] };
    let hy = head.0[1];
    let in_row = |t: &&([f64; 4], String)| (t.0[1] - hy).abs() < 4.0;
    let datum = texts.iter().filter(in_row).filter(|(r, t)| t == "Datum" && r[0] > head.0[0]).min_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    let visum = texts.iter().filter(in_row).filter(|(r, t)| t == "Visum" && r[0] > head.0[0]).min_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    let (Some(datum), Some(visum)) = (datum, visum) else { return vec![] };
    let fields: Vec<[f64; 4]> = m.form_items.iter().filter(|f| f.kind == FormKind::Field(FREE_FIELD.into())).filter_map(rect_of).filter(|r| r[1] > hy + 8.0 && r[1] < hy + 140.0).collect();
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
    rows.sort_by(|a, b| b.text[1].total_cmp(&a.text[1]));
    rows
}

/// What the change table of a sheet shows after `rows` (oldest first) are written: the field and its text. If there are
/// more rows than the form holds, the newest ones are kept; unused rows are emptied. Also the number of rows shown
/// (0 if the form has no change table).
pub fn plan_change_rows(m: &Sheet, rows: &[ChangeRow]) -> (Vec<(ElementId, String)>, usize) {
    let cells = rows_of(m);
    if cells.is_empty() {
        return (Vec::new(), 0);
    }
    let shown: &[ChangeRow] = &rows[rows.len().saturating_sub(cells.len())..];
    let mut todo: Vec<([f64; 4], String)> = Vec::new();
    for (k, c) in cells.iter().enumerate() {
        let row = shown.get(k).cloned().unwrap_or_default();
        todo.push((c.text, clip(&row.text, 12.0, c.text[2] - 6.0)));
        todo.push((c.date, clip(&row.date, 12.0, c.date[2] - 4.0)));
        todo.push((c.visa, clip(&row.visa, 12.0, c.visa[2] - 4.0)));
    }
    let edits = todo
        .into_iter()
        .filter_map(|(r, v)| {
            let f = m.form_items.iter().find(|f| f.kind == FormKind::Field(FREE_FIELD.into()) && f.bbox.is_some_and(|b| same_rect(&xywh(b), &r)))?;
            (f.text.clone().unwrap_or_default() != v).then_some((f.id, v))
        })
        .collect();
    (edits, shown.len())
}
