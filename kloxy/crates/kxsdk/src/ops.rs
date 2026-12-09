//! Model operations for callers that address a sheet by its number: the sheet id lookup, and the few writes where a
//! caller holds something no operation names yet (a second text of a field, a wire style that a stroke cannot carry).

use kxewf::session::store::{stroke_of_style, style_of_stroke};
use kxewf::session::Session;
use kxewf::style::Style;
use kxmodel::edit::{Applied, Edit, EditError, Store};
use kxmodel::{DevPart, ElementId, Field, SheetId, What, P};

/// Applies the operation that `make` builds for sheet `page`.
pub fn apply(s: &mut Session, page: i64, make: impl FnOnce(SheetId) -> Edit) -> Result<Applied, EditError> {
    let sheet = s.sheet_id(page).ok_or_else(|| EditError::Refused(format!("Das Blatt {page} gibt es nicht oder es ist nicht geladen.")))?;
    s.apply(&make(sheet))
}

/// Sets the text of one text element with the operation that fits what it is: a free text, a pin name, the tag, the
/// article or another field of a device. A text no operation names (a second text of the same field, a text outside a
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
    let stroke = style.filter(|st| style_of_stroke(&stroke_of_style(st)) == **st).map(stroke_of_style);
    if style.is_none() || stroke.is_some() {
        match apply(s, page, |sheet| Edit::AddWire { sheet, from: a, to: b, stroke }) {
            Ok(done) => return done.new.first().copied(),
            Err(EditError::Refused(_)) => {}
            Err(_) => return None,
        }
    }
    s.add_wire(page, a, b, &style.cloned().unwrap_or_else(kxewf::session::default_line_style)).map(|w| w.0)
}

/// Deletes the elements that are still there (a device with all its parts); one that is gone is skipped.
pub fn delete(s: &mut Session, page: i64, ids: &[ElementId]) -> Result<Applied, EditError> {
    let here: Vec<ElementId> = match s.doc(page) {
        Some(d) => ids.iter().copied().filter(|i| d.obj(*i).is_some()).collect(),
        None => Vec::new(),
    };
    apply(s, page, |sheet| Edit::Delete { sheet, ids: here })
}
