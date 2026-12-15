//! A new sheet from a sheet template, through the operations of the model, so it lands the same on every store: the
//! sheet is added on the form of the template, then the drawing is placed on it.

use super::drawing::{place_drawing, DrawingPlaced};
use kxkxp::template::SheetTemplate;
use kxmodel::edit::{EditError, FormDef, Schematic, SheetEdit};
use kxmodel::SheetId;
use std::sync::Arc;

/// Adds sheet `number` named `title` (the template's title when empty) from `template`. `fallback` is the form of a
/// template that has none. Gives the new sheet and what was placed on it.
pub fn add_from_template(s: &mut dyn Schematic, template: &SheetTemplate, number: i64, title: &str, fallback: Option<&Arc<FormDef>>) -> Result<(SheetId, DrawingPlaced), EditError> {
    let form = match template.form.as_ref().and_then(|f| f.definition()) {
        Some(def) => Arc::new(def),
        None => fallback.cloned().ok_or_else(|| EditError::Refused("Die Schemavorlage hat kein Formular und es gibt kein Firmenformular.".into()))?,
    };
    let title = if title.trim().is_empty() { template.title.trim() } else { title.trim() };
    let sheet = s.apply_sheet(&SheetEdit::Add { number, title: title.to_string(), form })?.ok_or_else(|| EditError::Refused(format!("Blatt {number} wurde nicht angelegt.")))?;
    let placed = place_drawing(s, sheet, &template.drawing, [0.0, 0.0]);
    Ok((sheet, placed))
}
