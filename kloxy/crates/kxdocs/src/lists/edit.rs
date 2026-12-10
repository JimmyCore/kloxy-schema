//! Setting a value from list rows into the devices they point at.

use super::data::sym_page;
use super::kinds::NOT_A_PROJECT;
use crate::articles::{apply_type, ArtPaths};
use kxewf::session::Session;
use kxmodel::edit::{Edit, Store};
use kxmodel::{ElementId, Field, PlacementId};
use serde::{Deserialize, Serialize};

/// What can be edited in a column.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ListField {
    /// article type (`sTyp`, bill of materials)
    Typ,
    /// description (`sBez`)
    Bezeichnung,
    /// terminal number (connection of the terminal)
    Klemme,
}

impl ListField {
    pub fn label(self) -> &'static str {
        match self {
            ListField::Typ => "Artikel",
            ListField::Bezeichnung => "Bezeichnung",
            ListField::Klemme => "Klemmennummer",
        }
    }
}

/// What setting a value in list rows will touch: per device its sheet, the first object of its group and the object
/// carrying the field.
#[derive(Clone, Debug)]
pub struct SetPlan {
    pub field: ListField,
    pub todo: Vec<(PlacementId, i64, ElementId, Option<ElementId>)>,
    /// devices without this field
    pub missing: usize,
}

/// Plans setting `value` in the rows of the devices `syms`; changes nothing.
pub fn plan_set(s: &Session, field: ListField, syms: &[PlacementId], value: &str) -> Result<SetPlan, String> {
    if s.project().is_none() {
        return Err(NOT_A_PROJECT.into());
    }
    if field == ListField::Klemme && value.trim().is_empty() {
        return Err("Eine Klemmennummer darf nicht leer sein.".into());
    }
    let devs = s.devices();
    let mut todo = Vec::new();
    let mut missing = 0usize;
    for &id in syms {
        let page = sym_page(&devs, id);
        let Some(d) = s.model(page).and_then(|m| m.devices.iter().find(|d| d.placement == Some(id)).cloned()) else {
            missing += 1;
            continue;
        };
        let target = match field {
            ListField::Typ => d.text(&Field::Type).map(|t| t.id),
            ListField::Bezeichnung => d.text(&Field::Desc).map(|t| t.id),
            ListField::Klemme => d.pins.first().map(|p| p.id),
        };
        // without a terminal number there is nothing to set; a missing description gets its field (below)
        if target.is_none() && field == ListField::Klemme {
            missing += 1;
            continue;
        }
        todo.push((id, page, d.id, target));
    }
    if todo.is_empty() {
        return Err(format!("{}: kein Gerät mit diesem Feld gefunden.", field.label()));
    }
    Ok(SetPlan { field, todo, missing })
}

/// Sets the value as the properties on the sheet would, then the list sheets follow. Returns the message.
pub fn apply_set(s: &mut Session, plan: &SetPlan, value: &str, src: &ArtPaths) -> String {
    let value = value.trim();
    let mut failed = 0usize;
    for (id, page, first, target) in &plan.todo {
        match (plan.field, target) {
            // the type as in the field „Artikel“ of the properties (also without a visible type field)
            (ListField::Typ, _) => {
                apply_type(s, *page, *id, *first, value, src);
            }
            // description and terminal number as a text on the sheet (the terminal number goes into the project data)
            (field, Some(obj)) => {
                let set = s.sheet_id(*page).map(|sheet| match field {
                    ListField::Klemme => Edit::SetPinName { sheet, pin: *obj, name: value.to_string() },
                    _ => Edit::SetDeviceText { sheet, device: *obj, field: Field::Desc, text: value.to_string() },
                });
                if set.is_none_or(|e| s.apply(&e).is_err()) {
                    failed += 1;
                }
            }
            // the symbol has no field „Bezeichnung“: add one below the tag
            (ListField::Bezeichnung, None) if !value.is_empty() => {
                s.add_device_field(*id, &Field::Desc, value);
            }
            (_, None) => {}
        }
    }
    let _ = s.refresh_lists();
    let skipped = if plan.missing > 0 { format!(" {} ohne dieses Feld übersprungen.", plan.missing) } else { String::new() };
    let failed = if failed > 0 { format!(" {failed} liessen sich nicht setzen.") } else { String::new() };
    format!("{} bei {} Geräten auf „{value}“ gesetzt.{skipped}{failed}", plan.field.label(), plan.todo.len())
}
