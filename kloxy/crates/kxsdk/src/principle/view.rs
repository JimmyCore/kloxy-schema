//! Reads of a sheet by its number for the principle code, the same on either store: the model, the frame of a symbol
//! and the box of a text.

use crate::sync::SyncStore;
use kxmodel::edit::{Book, Looks, Store};
use kxmodel::{ElementId, PlacementId, Sheet};
use std::sync::Arc;

/// The model of sheet `page`; `None` when the sheet does not exist or was not read yet.
pub fn model<S: Book + Store + ?Sized>(s: &S, page: i64) -> Option<Arc<Sheet>> {
    s.sheet(s.sheet_of(page)?)
}

/// The insertion point and the frame `[x y w h]` of the symbol `sym` on `page`; a symbol without a frame gets a square
/// of 20 pt around its insertion point.
pub fn symbol_frame<S: Book + Store + ?Sized>(s: &S, page: i64, sym: PlacementId) -> Option<([f64; 2], [f64; 4])> {
    let m = model(s, page)?;
    let d = m.placement(sym)?;
    let p = d.at;
    let r = d.frame.map(|f| [f[0], f[1], f[2] - f[0], f[3] - f[1]]).unwrap_or([p[0] - 10.0, p[1] - 10.0, 20.0, 20.0]);
    Some((p, r))
}

/// The box `[x y w h]` of the text `id` on `page`.
pub fn text_rect<S: SyncStore + ?Sized>(s: &S, page: i64, id: ElementId) -> Option<[f64; 4]> {
    let sheet = s.sheet_of(page)?;
    let b = s.appearances(sheet).get(&id)?.text_box?;
    Some([b[0], b[1], b[2] - b[0], b[3] - b[1]])
}

/// The boxes `[x y w h]` of all texts of `page` that have one.
pub fn text_rects<S: Looks + Book + ?Sized>(s: &S, page: i64) -> std::collections::HashMap<ElementId, [f64; 4]> {
    let Some(sheet) = s.sheet_of(page) else { return Default::default() };
    s.appearances(sheet).into_iter().filter_map(|(id, a)| a.text_box.map(|b| (id, [b[0], b[1], b[2] - b[0], b[3] - b[1]]))).collect()
}

/// The ids of the elements of `page`, to tell later what came new ([`added_since`]).
pub fn ids<S: Book + Store + ?Sized>(s: &S, page: i64) -> std::collections::HashSet<ElementId> {
    model(s, page).map(|m| m.order.iter().copied().collect()).unwrap_or_default()
}

/// The elements of `page` that are not in `before`, in drawing order.
pub fn added_since<S: Book + Store + ?Sized>(s: &S, page: i64, before: &std::collections::HashSet<ElementId>) -> Vec<ElementId> {
    model(s, page).map(|m| m.order.iter().copied().filter(|i| !before.contains(i)).collect()).unwrap_or_default()
}

/// The placement an element belongs to (the symbol of a device, one of its parts).
pub fn placement_of<S: Book + Store + ?Sized>(s: &S, page: i64, id: ElementId) -> Option<PlacementId> {
    model(s, page)?.device_of(id)?.placement
}
