//! What the project keeps about its forms besides their drawing (the list areas a company set), and the path grid of a
//! sheet laid out anew.

use super::Project;
use crate::file::{self, Item, SheetFile};
use kxmodel::edit::EditError;
use kxmodel::form::layout::ListArea;
use kxmodel::SheetId;
use std::collections::HashSet;

impl Project {
    /// The name of the form `sheet` is drawn on.
    pub fn form_name(&self, sheet: SheetId) -> Option<String> {
        let id = sheet.as_u32();
        match self.folder.loaded(id) {
            Some(f) => f.head.form.clone(),
            None => self.folder.stored(id)?.head.form,
        }
    }

    /// The list areas set for the form `name`; empty while the form has none (lists use the area made from its drawing).
    pub fn form_list_areas(&self, name: &str) -> &[ListArea] {
        self.folder.data.forms.iter().find(|f| f.name == name).map(|f| f.list_areas.as_slice()).unwrap_or_default()
    }

    /// Sets the list areas of the form `name`; returns whether that changed anything. A form the project does not have
    /// changes nothing.
    pub fn set_form_list_areas(&mut self, name: &str, areas: Vec<ListArea>) -> bool {
        match self.folder.data.forms.iter_mut().find(|f| f.name == name) {
            Some(f) if f.list_areas != areas => {
                f.list_areas = areas;
                true
            }
            _ => false,
        }
    }
}

/// The box of a text or field item (x0, y0, x1, y1).
fn extent(i: &Item) -> Option<file::Rect> {
    match i {
        Item::Line { a, b, .. } => Some([a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]),
        Item::Text { area: Some(r), .. } | Item::Form { outline: Some(r), .. } => Some(*r),
        Item::Text { at, look, .. } => Some([at[0], at[1], at[0], at[1] + look.size_pt]),
        _ => None,
    }
}

/// Moves a text or field item into the column from `x0` to `x1`, keeping its height; a number takes `text`.
fn into_column(i: &Item, x0: f64, x1: f64, text: Option<String>) -> Item {
    let mut i = i.clone();
    let r = extent(&i).unwrap_or_default();
    let area = [x0, r[1], x1, r[3]];
    match &mut i {
        Item::Text { at, area: a, text: t, .. } => {
            at[0] = x0 + (at[0] - r[0]);
            *a = Some(area);
            if let Some(text) = text {
                *t = text;
            }
        }
        Item::Form { outline, .. } => *outline = Some(area),
        _ => {}
    }
    i
}

/// [`kxmodel::edit::Edit::SetPathGrid`] on a sheet of the store.
pub(super) fn set_path_grid(f: &mut SheetFile, first: i64, count: i64) -> Result<(), EditError> {
    if !(1..=40).contains(&count) || !(0..=1).contains(&first) {
        return Err(EditError::Refused("Pfade: 1 bis 40, gezählt ab 0 oder 1.".into()));
    }
    let h = crate::map::header(&f.head.header);
    let (fx, fw) = (h.frame[0], h.frame[2]);
    let (old_first, old_dx) = (h.first_path(), h.path_width());
    let old_count = ((fw / old_dx).round() as i64).max(1);
    let old_bounds: Vec<f64> = (1..old_count).map(|k| fx + k as f64 * old_dx).collect();
    let numbers: Vec<String> = (0..old_count).map(|k| (old_first + k).to_string()).collect();
    let field_of = |i: &Item| matches!(i, Item::Form { form: file::FormKind::Field(k), .. } if k.trim() == "Pge_path");
    let number_of = |i: &Item| matches!(i, Item::Text { text, .. } if numbers.contains(&text.trim().to_string()));
    // the rows of the strip: where the fields stand, where the numbers stand
    let row = |pick: &dyn Fn(&Item) -> bool| f.items.iter().filter(|i| pick(i)).filter_map(extent).map(|r| (r[1], r[3])).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
    let (top, bottom) = (row(&field_of), row(&number_of));
    let frame_top = h.frame[1] + h.frame[3];
    let strips: Vec<(f64, f64)> = [top.map(|(y0, _)| (y0 - 6.0, frame_top + 1.0)), bottom.map(|(_, y1)| (h.frame[1] - 1.0, y1 + 6.0))].into_iter().flatten().collect();
    let in_strip = |r: file::Rect| strips.iter().any(|(a, b)| r[1] >= *a && r[3] <= *b);
    let divider = |i: &Item| matches!(i, Item::Line { .. }) && extent(i).is_some_and(|r| (r[2] - r[0]).abs() < 0.5 && in_strip(r) && old_bounds.iter().any(|x| (x - r[0]).abs() < 0.5));
    let gone: HashSet<u32> = f.items.iter().filter(|i| field_of(i) || number_of(i) || divider(i)).map(Item::id).collect();
    let sample = |pick: &dyn Fn(&Item) -> bool| f.items.iter().find(|i| pick(i)).cloned();
    let (field, number, line) = (sample(&field_of), sample(&number_of), sample(&divider));
    let mut spans: Vec<(f64, f64)> = f.items.iter().filter(|i| divider(i)).filter_map(extent).map(|r| (r[1], r[3])).collect();
    spans.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    spans.dedup_by(|a, b| (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5);
    let dx = fw / count as f64;
    f.head.header.paths = [h.zero[0] - first as f64 * dx, h.paths[1], dx, dx];
    f.items.retain(|i| !gone.contains(&i.id()));
    f.head.order.retain(|id| !gone.contains(id));
    let mut new = Vec::new();
    for k in 0..count {
        let x0 = fx + k as f64 * dx;
        if k > 0 {
            if let Some(Item::Line { .. }) = &line {
                for (y0, y1) in &spans {
                    let mut l = line.clone().expect("a divider");
                    if let Item::Line { a, b, .. } = &mut l {
                        (*a, *b) = ([x0, *y0], [x0, *y1]);
                    }
                    new.push(l);
                }
            }
        }
        if let Some(i) = &field {
            new.push(into_column(i, x0 + 4.0, x0 + dx - 4.0, None));
        }
        if let Some(i) = &number {
            new.push(into_column(i, x0 + 4.0, x0 + dx - 4.0, Some((first + k).to_string())));
        }
    }
    for mut i in new {
        let id = f.head.next_id;
        f.head.next_id += 1;
        super::clip::set_id(&mut i, id);
        f.items.push(i);
        f.head.order.push(id);
    }
    Ok(())
}
