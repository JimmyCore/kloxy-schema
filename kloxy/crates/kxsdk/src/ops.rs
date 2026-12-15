//! Model operations for callers that address a sheet by its number: the sheet id lookup, placing a symbol file the
//! caller holds, and wires drawn in a style the caller holds.

use kxewf::library::SymbolFile;
use kxewf::session::store::{definition, reads_as_wire, stroke_of_style, style_of_stroke};
use kxewf::style::Style;
use kxmodel::edit::{Applied, Edit, EditError, Schematic, Splice, Symbol, SymbolBody, SymbolDef};
use kxmodel::symbol::SymbolDefinition;
use kxmodel::{DevPart, DeviceId, ElementId, Field, SheetId, What, P};
use std::sync::Arc;

/// Applies the operation that `make` builds for sheet `page`, on either store.
pub fn apply<S: Schematic + ?Sized>(s: &mut S, page: i64, make: impl FnOnce(SheetId) -> Edit) -> Result<Applied, EditError> {
    let sheet = s.open_sheet(page).ok_or_else(|| no_sheet(page))?;
    s.apply(&make(sheet))
}

fn no_sheet(page: i64) -> EditError {
    EditError::Refused(format!("Das Blatt {page} gibt es nicht oder es ist nicht geladen."))
}

/// Sets the text of one text element with the operation that fits what it is: a free text, a pin name, the tag, the
/// article or another field of a device. A tag renames the device when the view carries it and it has more views
/// ([`crate::devices::tag_renames_device`]); otherwise it gives the view to the device of that name. Any other text
/// (a second text of the same field, a text outside a device group) is set as it is.
pub fn set_text<S: Schematic + ?Sized>(s: &mut S, page: i64, id: ElementId, text: &str) -> Result<(), EditError> {
    let sheet = s.open_sheet(page).ok_or_else(|| no_sheet(page))?;
    let m = s.sheet(sheet).ok_or(EditError::NoSheet(sheet))?;
    let text = text.to_string();
    let first_of_field = |field: &Field| m.device_of(id).and_then(|d| d.text(field)).is_some_and(|t| t.id == id);
    let edit = match m.what(id) {
        What::Text(_) => Some(Edit::SetFreeText { sheet, text: id, to: text.clone() }),
        What::Device { part: DevPart::Text(Field::Pin), .. } => Some(Edit::SetPinName { sheet, pin: id, name: text.clone() }),
        What::Device { part: DevPart::Text(field), .. } if first_of_field(field) => Some(match field {
            Field::Tag if m.device_of(id).and_then(|d| d.placement).is_some_and(|p| crate::devices::tag_renames_device(&s.devices(), p)) => Edit::RenameDevice { sheet, device: id, tag: text.clone() },
            Field::Tag => Edit::SetTag { sheet, device: id, tag: text.clone() },
            Field::Type => Edit::SetArticle { sheet, device: id, article: text.clone() },
            f => Edit::SetDeviceText { sheet, device: id, field: f.clone(), text: text.clone() },
        }),
        _ => None,
    };
    s.apply(&edit.unwrap_or(Edit::SetText { sheet, text: id, to: text })).map(|_| ())
}

/// The placement whose tag the text `id` on `page` shows; `None` when it is no tag text.
fn tag_view<S: Schematic + ?Sized>(s: &mut S, page: i64, id: ElementId) -> Option<kxmodel::PlacementId> {
    let sheet = s.open_sheet(page)?;
    let m = s.sheet(sheet)?;
    let d = m.device_of(id)?;
    d.text(&Field::Tag).filter(|t| t.id == id)?;
    d.placement
}

/// [`set_text`] for a person or an agent typing the text: also says whose tag it set, so the path rule leaves that tag as
/// it was typed. The device is the one the view shows after the change (a tag of another device gives the view to it);
/// a cable counts by its number, which devices share. `None` when the text is no tag.
pub fn set_text_by_hand<S: Schematic + ?Sized>(s: &mut S, page: i64, id: ElementId, text: &str) -> Result<Option<DeviceId>, EditError> {
    let placement = tag_view(s, page, id);
    set_text(s, page, id, text)?;
    let devs = s.devices();
    let info = placement.and_then(|p| devs.placement(p));
    Ok(info.and_then(|i| i.device.or_else(|| i.cable.map(|c| DeviceId::from_i64(c.as_i64())))))
}

/// Draws wire pieces in order and, with `junctions`, the dots for all of them after the last. Returns what is new (the
/// pieces, then the dots). The style counts as its stroke (width, colour, dash). A style EWF would not read as a wire
/// (thinner than 1 pt, or dashed `5_3`: the thin pipe of a principle diagram) draws plain lines, which have no dots.
pub fn add_wires<S: Schematic + ?Sized>(s: &mut S, page: i64, pieces: &[(P, P)], style: Option<&Style>, junctions: bool) -> Vec<ElementId> {
    match style.map(stroke_of_style) {
        Some(stroke) if !reads_as_wire(&style_of_stroke(&stroke)) => {
            let mut new = Vec::new();
            for (a, b) in pieces {
                match apply(s, page, |sheet| Edit::AddLine { sheet, from: *a, to: *b, stroke: stroke.clone() }) {
                    Ok(done) => new.extend(done.new),
                    Err(_) => break,
                }
            }
            new
        }
        stroke => apply(s, page, |sheet| Edit::AddWires { sheet, pieces: pieces.to_vec(), stroke, junctions }).map(|done| done.new).unwrap_or_default(),
    }
}

/// Draws wire pieces like the wire `like` (a continuation takes every trait of its line); without it, or when it is
/// gone, like the wires of the project.
pub fn add_wires_like<S: Schematic + ?Sized>(s: &mut S, page: i64, pieces: &[(P, P)], like: Option<ElementId>, junctions: bool) -> Vec<ElementId> {
    if let Some(like) = like {
        if let Ok(done) = apply(s, page, |sheet| Edit::AddWiresLike { sheet, pieces: pieces.to_vec(), like, junctions }) {
            return done.new;
        }
    }
    add_wires(s, page, pieces, None, junctions)
}

/// Places a device from the symbol file the caller holds. Its definition goes along with the operation, so the project
/// keeps the symbol without the library. Returns the parts of the new device.
pub fn place<S: Schematic + ?Sized>(s: &mut S, page: i64, file: &SymbolFile, at: P, tag: Option<&str>) -> Result<Vec<ElementId>, EditError> {
    let symbol = symbol(file);
    apply(s, page, |sheet| Edit::Place { sheet, symbol, at, tag: tag.map(str::to_string), turn: vec![], splice: Splice::default() }).map(|done| done.new)
}

/// The symbol file a caller holds as a symbol for [`Edit::Place`]: its definition goes along, so the project keeps the
/// symbol without the library.
pub fn symbol(file: &SymbolFile) -> Symbol {
    Symbol::Defined(Arc::new(definition(file, None)))
}

/// Places a device from the symbol definition the caller holds; see [`place`].
pub fn place_def<S: Schematic + ?Sized>(s: &mut S, page: i64, def: &SymbolDefinition, at: P, tag: Option<&str>) -> Result<Vec<ElementId>, EditError> {
    let symbol = symbol_def(def);
    apply(s, page, |sheet| Edit::Place { sheet, symbol, at, tag: tag.map(str::to_string), turn: vec![], splice: Splice::default() }).map(|done| done.new)
}

/// A symbol definition as a symbol for [`Edit::Place`]: the definition goes along, so the project keeps the symbol
/// without the library.
pub fn symbol_def(def: &SymbolDefinition) -> Symbol {
    Symbol::Defined(Arc::new(SymbolDef { name: def.id.clone(), library: None, body: SymbolBody::Own(Arc::new(def.clone())) }))
}

/// The id of sheet `page`, loading it first (a sheet nobody opened yet has no id).
pub fn sheet_id<S: Schematic + ?Sized>(s: &mut S, page: i64) -> Result<SheetId, EditError> {
    s.open_sheet(page).ok_or_else(|| no_sheet(page))
}

/// Deletes the elements that are still there (a device with all its parts); one that is gone is skipped.
pub fn delete<S: Schematic + ?Sized>(s: &mut S, page: i64, ids: &[ElementId]) -> Result<Applied, EditError> {
    let sheet = s.open_sheet(page).ok_or_else(|| no_sheet(page))?;
    let here: Vec<ElementId> = match s.sheet(sheet) {
        Some(m) => ids.iter().copied().filter(|i| m.pos_of(*i).is_some()).collect(),
        None => Vec::new(),
    };
    s.apply(&Edit::Delete { sheet, ids: here })
}
