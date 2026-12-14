//! What the plant model reads from the sheets of either store: pages grouped by plant, the column titles of a page
//! (functions, aggregates) and writing a new title.

use crate::principle::view;
use crate::sync::SyncStore;
use kxewf::session::structure::{PageFunction, PageGroup};
use kxmodel::edit::{Edit, Look};
use kxmodel::{Align, ElementId};

/// Height of the band below the frame top that holds column titles.
const TITLE_BAND: f64 = 90.0;

/// Plant and place of a page as the head says them; a `-` stands for none.
pub fn plant_and_place<S: SyncStore + ?Sized>(s: &S, page: i64) -> Option<(String, String)> {
    let h = s.head(s.sheet_of(page)?)?;
    Some((clean(&h.plant), clean(&h.place)))
}

fn clean(s: &str) -> String {
    let t = s.trim();
    if t == "-" {
        String::new()
    } else {
        t.to_string()
    }
}

/// Column geometry of a page: (x of column 1, column width, number of columns).
pub fn columns<S: SyncStore + ?Sized>(s: &S, page: i64) -> Option<(f64, f64, i64)> {
    Some(view::model(s, page)?.header.columns())
}

/// Pages grouped by plant and place, in page order.
pub fn page_groups<S: SyncStore + ?Sized>(s: &S) -> Vec<PageGroup> {
    let mut out: Vec<PageGroup> = Vec::new();
    for info in s.sheets() {
        let (anl, ort) = plant_and_place(s, info.number).unwrap_or_default();
        match out.iter_mut().find(|g| g.anl == anl && g.ort == ort) {
            Some(g) => g.pages.push((info.number, info.title)),
            None => out.push(PageGroup { anl, ort, pages: vec![(info.number, info.title)] }),
        }
    }
    out
}

/// The column titles of a page (texts in the band below the top of the frame), left to right.
pub fn page_functions<S: SyncStore + ?Sized>(s: &S, page: i64) -> Vec<PageFunction> {
    let Some(m) = view::model(s, page) else { return vec![] };
    let rects = view::text_rects(s, page);
    let h = &m.header;
    let top = h.frame[1] + h.frame[3];
    let mut v: Vec<PageFunction> = m
        .texts
        .iter()
        .filter_map(|t| {
            let r = rects.get(&t.id)?;
            if r[1] + r[3] < top - TITLE_BAND || r[1] > top {
                return None;
            }
            let title = t.text.replace('\n', " ").trim().to_string();
            if title.is_empty() {
                return None;
            }
            let cx = r[0] + r[2] / 2.0;
            Some(PageFunction { title, column: h.path_at(cx), obj: t.id, at: [cx, r[1] + r[3] / 2.0] })
        })
        .collect();
    v.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    v
}

/// Writes a title at the top of `column`, bold and centred in the width of the column. Returns the text.
pub fn add_function_title<S: SyncStore + ?Sized>(s: &mut S, page: i64, column: i64, title: &str) -> Option<ElementId> {
    let m = view::model(s, page)?;
    let (x0, dx, _) = m.header.columns();
    let top = m.header.frame[1] + m.header.frame[3];
    let at = [x0 + (column - 1) as f64 * dx + 20.0, top - 66.0];
    let id = *crate::ops::apply(s, page, |sheet| Edit::AddText { sheet, at, text: title.to_string(), size: 12.0 }).ok()?.new.first()?;
    crate::ops::apply(s, page, |sheet| Edit::Restyle { sheet, ids: vec![id], look: Look::Bold(true) }).ok()?;
    crate::ops::apply(s, page, |sheet| Edit::Restyle { sheet, ids: vec![id], look: Look::Align(Align::Center) }).ok()?;
    crate::ops::apply(s, page, |sheet| Edit::Resize { sheet, id, size: [dx - 40.0, 12.0] }).ok()?;
    Some(id)
}
