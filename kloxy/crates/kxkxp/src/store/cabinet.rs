//! The cabinet views of the project: read against the register and changed by [`CabinetEdit`]. A view whose housing is
//! no longer placed is kept but not shown; it comes back when the housing does (an undo).

use super::Project;
use kxmodel::edit::EditError;
use kxmodel::{CabinetEdit, Cabinets};

fn refused(s: impl Into<String>) -> EditError {
    EditError::Refused(s.into())
}

impl Project {
    /// The views whose housing is placed, with the sizes of the device types.
    pub fn cabinets_now(&self) -> Cabinets {
        let Some(c) = self.cabinets() else { return Cabinets::default() };
        let devs = kxmodel::edit::Book::devices(self);
        Cabinets { views: c.views.iter().filter(|v| devs.placement(v.housing).is_some()).cloned().collect(), types: c.types.clone() }
    }

    pub(super) fn apply_cabinet_edit(&mut self, edit: &CabinetEdit) -> Result<(), EditError> {
        let mut all = self.cabinets().cloned().unwrap_or_default();
        match edit {
            CabinetEdit::Add { rec } => {
                let devs = kxmodel::edit::Book::devices(self);
                if devs.placement(rec.housing).is_none() {
                    return Err(refused("Das Gehäuse steht auf keinem Blatt."));
                }
                // a stale record may carry the id a new placement took over from the deleted sheet
                if all.view(&rec.place).is_some_and(|v| v.housing != rec.housing && devs.placement(v.housing).is_some()) {
                    return Err(refused(format!("Für +{} gibt es schon eine Schaltschrank-Ansicht.", rec.place)));
                }
                all.views.retain(|v| v.place != rec.place);
                all.views.push(rec.clone());
                // the work field the housing stands for names the place
                let sheet = self.folder.data.placements.iter().find(|p| p.id == rec.housing.as_i64()).map(|p| p.sheet);
                if let Some(file) = sheet.and_then(|id| self.folder.sheet(id).ok()) {
                    for item in &mut file.items {
                        if let crate::file::Item::Table { table: crate::file::TableKind::Work, place, .. } = item {
                            if place.is_empty() {
                                *place = rec.place.clone();
                            }
                        }
                    }
                }
            }
            CabinetEdit::SetList { place, list, counts } => {
                let view = all.views.iter_mut().find(|v| v.place == *place).ok_or_else(|| refused(format!("Keine Schaltschrank-Liste für +{place}.")))?;
                *view = view.with_list(list, counts).map_err(refused)?;
            }
            CabinetEdit::SetType { typ } => match all.types.iter_mut().find(|t| t.typ == typ.typ) {
                Some(t) => *t = typ.clone(),
                None => all.types.push(typ.clone()),
            },
        }
        self.set_cabinets(all);
        Ok(())
    }
}
