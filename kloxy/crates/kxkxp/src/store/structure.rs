//! What the project structure keeps besides the sheets' contents: the names of plants and places, and the kind of a
//! sheet the user chose.

use super::Project;
use crate::file::Levels;
use crate::map;
use kxmodel::edit::EditError;
use kxmodel::{Known, SheetId, SheetKind};

impl Project {
    /// The names of the plants and places.
    pub fn levels(&self) -> &Levels {
        &self.folder.data.project.levels
    }

    /// Replaces the names of the plants and places; returns whether that changed anything.
    pub fn set_levels(&mut self, levels: Levels) -> bool {
        std::mem::replace(&mut self.folder.data.project.levels, levels.clone()) != levels
    }

    /// Sets the kind of `sheet` by choice (`Some`) or leaves it to be estimated from the drawing (`None`); returns
    /// whether that changed anything.
    pub fn set_sheet_kind(&mut self, sheet: SheetId, kind: Option<SheetKind>) -> Result<bool, EditError> {
        let id = sheet.as_u32();
        let value = match kind {
            Some(k) => Known::set(k),
            None => Known::estimated(kxmodel::edit::Store::sheet(self, sheet).ok_or(EditError::NoSheet(sheet))?.estimated_kind().value),
        };
        let head = &mut self.folder.sheet(id).map_err(super::book::read_error)?.head;
        let new = map::known_rec(&value, |k| map::sheet_kind_rec(*k));
        let changed = std::mem::replace(&mut head.kind, new.clone()) != new;
        self.forget(id);
        Ok(changed)
    }
}
