//! Model operations for callers that address a sheet by its number: the sheet id lookup, placing a symbol file the
//! caller holds, and the few writes where a caller holds something no operation names yet (a second text of a field, a
//! wire style that a stroke cannot carry).

use kxewf::library::SymbolFile;
use kxewf::session::store::{definition, stroke_of_style, style_of_stroke};
use kxewf::session::Session;
use kxewf::style::Style;
use kxmodel::edit::{Applied, Edit, EditError, Store, Symbol};
use kxmodel::{DevPart, ElementId, Field, SheetId, What, P};
use std::sync::Arc;

/// Applies the operation that `make` builds for sheet `page`.
pub fn apply(s: &mut Session, page: i64, make: impl FnOnce(SheetId) -> Edit) -> Result<Applied, EditError> {
    let sheet = s.sheet_id(page).ok_or_else(|| EditError::Refused(format!("Das Blatt {page} gibt es nicht oder es ist nicht geladen.")))?;
    s.apply(&make(sheet))
}

/// Sets the text of one text element with the operation that fits what it is: a free text, a pin name, the tag, the
/// article or another field of a device. A tag renames the device when the view carries it and it has more views
/// ([`crate::devices::tag_renames_device`]); otherwise it gives the view to the device of that name. A text no operation names (a second text of the same field, a text outside a
/// device group) is set as it is.
pub fn set_text(s: &mut Session, page: i64, id: ElementId, text: &str) -> Result<(), EditError> {
    let sheet = s.sheet_id(page).ok_or_else(|| EditError::Refused(format!("Das Blatt {page} gibt es nicht oder es ist nicht geladen.")))?;
    let m = s.model(page).ok_or(EditError::NoSheet(sheet))?;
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
    match edit {
        Some(e) => s.apply(&e).map(|_| ()),
        None => {
            s.set_object_text(page, id, &text);
            Ok(())
        }
    }
}

/// Draws a wire with its junctions; `style` `None` is the wire style of the project. A style that is no wire in EWF or
/// that a stroke cannot carry (other caps or joins) is drawn by the session as it is.
pub fn add_wire(s: &mut Session, page: i64, a: P, b: P, style: Option<&Style>) -> Option<ElementId> {
    add_wires(s, page, &[(a, b)], style, true).first().copied()
}

/// Draws wire pieces in order and, with `junctions`, the dots for all of them after the last. Returns what is new (the
/// pieces, then the dots). A style that is no wire in EWF (a thin pipe of a principle diagram) or that a stroke cannot
/// carry is drawn by the session as it is.
pub fn add_wires(s: &mut Session, page: i64, pieces: &[(P, P)], style: Option<&Style>, junctions: bool) -> Vec<ElementId> {
    let stroke = style.filter(|st| style_of_stroke(&stroke_of_style(st)) == **st).map(stroke_of_style);
    if style.is_none() || stroke.is_some() {
        match apply(s, page, |sheet| Edit::AddWires { sheet, pieces: pieces.to_vec(), stroke, junctions }) {
            Ok(done) => return done.new,
            Err(EditError::Refused(_)) => {}
            Err(_) => return Vec::new(),
        }
    }
    let st = style.cloned().unwrap_or_else(kxewf::session::default_line_style);
    let from = s.next_id(page);
    let lines: Vec<ElementId> = pieces.iter().filter_map(|(a, b)| s.add_line(page, *a, *b, &st)).collect();
    if junctions {
        s.auto_junctions(page, &lines);
    }
    s.added_since(page, from)
}

/// Places a device from the symbol file the caller holds. Its definition goes along with the operation, so the project
/// keeps the symbol without the library. Returns the parts of the new device.
pub fn place(s: &mut Session, page: i64, file: &SymbolFile, at: P, tag: Option<&str>) -> Result<Vec<ElementId>, EditError> {
    // a sheet nobody opened yet has no id
    let _ = s.ensure_loaded(page);
    let symbol = Symbol::Defined(Arc::new(definition(file, None)));
    apply(s, page, |sheet| Edit::Place { sheet, symbol, at, tag: tag.map(str::to_string) }).map(|done| done.new)
}

/// Deletes the elements that are still there (a device with all its parts); one that is gone is skipped.
pub fn delete(s: &mut Session, page: i64, ids: &[ElementId]) -> Result<Applied, EditError> {
    let here: Vec<ElementId> = match s.doc(page) {
        Some(d) => ids.iter().copied().filter(|i| d.obj(*i).is_some()).collect(),
        None => Vec::new(),
    };
    apply(s, page, |sheet| Edit::Delete { sheet, ids: here })
}
