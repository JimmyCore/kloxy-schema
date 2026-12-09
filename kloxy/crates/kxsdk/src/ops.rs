//! Runs model operations on a sheet given by its number, for the callers that work with sheet numbers and text errors.

use kxewf::session::Session;
use kxmodel::edit::{Applied, Edit, Store};
use kxmodel::{DevPart, ElementId, Field, SheetId, What};

/// Applies the operation that `make` builds for sheet `page`; the error is the German sentence of the refusal.
pub(crate) fn apply(s: &mut Session, page: i64, make: impl FnOnce(SheetId) -> Edit) -> Result<Applied, String> {
    let sheet = s.sheet_id(page).ok_or_else(|| "Das Blatt ist nicht geladen.".to_string())?;
    s.apply(&make(sheet)).map_err(|e| e.to_string())
}

/// Sets the text of one text element: a free text, a pin name, or a text field of a device, with the operation that
/// fits what it is. A text the operations do not name (a second text of the same field, a loose text) is set directly.
pub(crate) fn set_text(s: &mut Session, page: i64, id: ElementId, text: &str) -> Result<(), String> {
    let m = s.model(page).ok_or_else(|| "Das Blatt ist nicht geladen.".to_string())?;
    let text = text.to_string();
    match m.what(id) {
        What::Text(_) => apply(s, page, |sheet| Edit::SetFreeText { sheet, text: id, to: text }).map(|_| ()),
        What::Device { part: DevPart::Text(Field::Pin), .. } => apply(s, page, |sheet| Edit::SetPinName { sheet, pin: id, name: text }).map(|_| ()),
        What::Device { part: DevPart::Text(field), .. } if m.device_of(id).and_then(|d| d.text(field)).is_some_and(|t| t.id == id) => {
            let field = field.clone();
            apply(s, page, |sheet| match field {
                Field::Tag => Edit::SetTag { sheet, device: id, tag: text },
                Field::Type => Edit::SetArticle { sheet, device: id, article: text },
                field => Edit::SetDeviceText { sheet, device: id, field, text },
            })
            .map(|_| ())
        }
        _ => {
            s.set_object_text(page, id, &text);
            Ok(())
        }
    }
}
