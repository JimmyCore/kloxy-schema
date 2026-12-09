//! Model operations for the commands: what a command wants to change goes through `Store::apply`; this module adds
//! the lookups the operations need (sheet id of a page number) and the cases that fall back to the session.

use kxewf::session::store::{stroke_of_style, style_of_stroke};
use kxewf::session::Session;
use kxewf::style::Style;
use kxmodel::edit::{Applied, Edit, EditError, Store};
use kxmodel::{DevPart, ElementId, Field, SheetId, What, P};

/// Applies the operation that `make` builds for the sheet of page `page`.
pub(crate) fn apply(s: &mut Session, page: i64, make: impl FnOnce(SheetId) -> Edit) -> Result<Applied, EditError> {
    let sheet = s.sheet_id(page).ok_or_else(|| EditError::Refused(format!("Das Blatt {page} gibt es nicht.")))?;
    s.apply(&make(sheet))
}

/// Draws a wire with its junctions; `style` `None` is the wire style of the project. A style that is not a wire in EWF
/// or does not survive the way through a stroke is drawn by the session as it is.
pub(crate) fn add_wire(s: &mut Session, page: i64, a: P, b: P, style: Option<&Style>) -> Option<ElementId> {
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

/// Deletes the elements that are there (a device with all its parts); one that is gone is skipped.
pub(crate) fn delete(s: &mut Session, page: i64, ids: &[ElementId]) -> Result<Applied, EditError> {
    let here: Vec<ElementId> = match s.doc(page) {
        Some(d) => ids.iter().copied().filter(|i| d.obj(*i).is_some()).collect(),
        None => Vec::new(),
    };
    apply(s, page, |sheet| Edit::Delete { sheet, ids: here })
}

/// Sets the text of an element by what it is: a free text, the tag, the article, another field or a pin of a device.
/// A text that is none of these (outside a device group, in a locked group) is set as it is.
pub(crate) fn set_text(s: &mut Session, page: i64, obj: ElementId, text: &str) -> Result<(), EditError> {
    let Some(m) = s.model(page) else { return Ok(()) };
    let device_text = |dev: usize, field: &Field| m.devices.get(dev).and_then(|d| d.text(field)).is_some_and(|t| t.id == obj);
    let edit = |sheet: SheetId| match m.what(obj) {
        What::Text(_) => Some(Edit::SetFreeText { sheet, text: obj, to: text.to_string() }),
        What::Device { part: DevPart::Text(Field::Pin), .. } => Some(Edit::SetPinName { sheet, pin: obj, name: text.to_string() }),
        What::Device { dev, part: DevPart::Text(Field::Tag) } if device_text(*dev, &Field::Tag) => Some(Edit::SetTag { sheet, device: obj, tag: text.to_string() }),
        What::Device { dev, part: DevPart::Text(Field::Type) } if device_text(*dev, &Field::Type) => Some(Edit::SetArticle { sheet, device: obj, article: text.to_string() }),
        What::Device { dev, part: DevPart::Text(f) } if device_text(*dev, f) => Some(Edit::SetDeviceText { sheet, device: obj, field: f.clone(), text: text.to_string() }),
        _ => None,
    };
    let Some(sheet) = s.sheet_id(page) else { return Ok(()) };
    match edit(sheet) {
        Some(e) => s.apply(&e).map(|_| ()),
        None => {
            s.set_object_text(page, obj, text);
            Ok(())
        }
    }
}
