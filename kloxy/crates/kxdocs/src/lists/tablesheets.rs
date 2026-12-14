//! Lists as table sheets: texts and lines on sheets of the book, laid out by the model's table. It works through the
//! operations of the model, so the same code serves an EWF project and a kloxy project.

use kxmodel::edit::{Book, Edit, EditError, FormDef, Look, Schematic, SheetEdit, Stroke};
use kxmodel::form::layout::ListArea;
use kxmodel::table::{layout, TablePage, TableSpec};
use kxmodel::SheetId;
use std::sync::Arc;

/// The numbers of the sheets `ids`; a sheet the book does not have is left out.
pub fn numbers_of<S: Book + ?Sized>(s: &S, ids: &[SheetId]) -> Vec<i64> {
    let all = s.sheets();
    ids.iter().filter_map(|id| all.iter().find(|i| s.sheet_of(i.number) == Some(*id)).map(|i| i.number)).collect()
}

/// A thin line of a table sheet: a drawn line, not a wire.
fn thin() -> Stroke {
    Stroke { width: 0.5, ..Stroke::default() }
}

/// The first number from `first` up that no sheet has.
fn free_number<S: Schematic + ?Sized>(s: &S, first: i64) -> i64 {
    let used: Vec<i64> = s.sheets().iter().map(|i| i.number).collect();
    (first..).find(|n| !used.contains(n)).expect("a free number")
}

/// A new sheet for the table, at the next free number from `first`.
fn add_sheet<S: Schematic + ?Sized>(s: &mut S, first: i64, title: &str, form: &Arc<FormDef>) -> Result<SheetId, EditError> {
    let number = free_number(s, first);
    s.apply_sheet(&SheetEdit::Add { number, title: title.to_string(), form: form.clone() })?.ok_or_else(|| EditError::Refused("Das Listenblatt liess sich nicht anlegen.".into()))
}

/// Writes one sheet of the table: what stood there before goes, the texts and lines of the page come.
fn write_page<S: Schematic + ?Sized>(s: &mut S, sheet: SheetId, page: &TablePage) -> Result<(), EditError> {
    let m = s.sheet(sheet).ok_or(EditError::NoSheet(sheet))?;
    let stale: Vec<_> = m.order.iter().copied().filter(|id| !m.form.contains(id)).collect();
    if !stale.is_empty() {
        s.apply(&Edit::Delete { sheet, ids: stale })?;
    }
    for t in &page.texts {
        let new = s.apply(&Edit::AddText { sheet, at: t.at, text: t.text.clone(), size: t.size })?.new;
        if t.bold && !new.is_empty() {
            s.apply(&Edit::Restyle { sheet, ids: new, look: Look::Bold(true) })?;
        }
    }
    for [from, to] in &page.rules {
        s.apply(&Edit::AddLine { sheet, from: *from, to: *to, stroke: thin() })?;
    }
    let mut head = s.head(sheet).ok_or(EditError::NoSheet(sheet))?;
    head.title = page.title.clone();
    s.apply_sheet(&SheetEdit::SetHead { sheet, head }).map(|_| ())
}

/// Writes the table onto sheets of the book. `existing`: the sheets of the last run, reused in order while their title
/// still starts with the title of the table (a sheet somebody else took over is left alone), surplus ones are removed;
/// `first`: the first number for new sheets, taken at the next free one; `form`: the form of new sheets, whose first list
/// area holds the rows unless `area` names another. Gives the sheets used, in order.
pub fn write_table_sheets<S: Schematic + ?Sized>(s: &mut S, first: i64, existing: &[SheetId], spec: &TableSpec, form: &Arc<FormDef>, area: Option<ListArea>) -> Result<Vec<SheetId>, EditError> {
    let ours = |s: &S, id: SheetId| s.head(id).is_some_and(|h| h.title.starts_with(spec.title.as_str()));
    let keep: Vec<SheetId> = existing.iter().copied().filter(|id| ours(s, *id)).collect();
    let head = match keep.first() {
        Some(id) => *id,
        None => add_sheet(s, first, &spec.title, form)?,
    };
    let area = match area {
        Some(a) => a,
        None => s.form(head).and_then(|f| f.list_areas.first().copied()).ok_or(EditError::NoSheet(head))?,
    };
    let pages = layout(spec, &area);
    let mut used: Vec<SheetId> = vec![head];
    for k in 1..pages.len() {
        let id = match keep.get(k) {
            Some(id) => *id,
            None => add_sheet(s, first, &spec.title, form)?,
        };
        used.push(id);
    }
    for (sheet, page) in used.iter().zip(&pages) {
        write_page(s, *sheet, page)?;
    }
    for id in keep.iter().filter(|id| !used.contains(id)).rev() {
        s.apply_sheet(&SheetEdit::Delete { sheet: *id })?;
    }
    Ok(used)
}
