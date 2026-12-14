//! The lock of the user: an element carries it as an attribute, so undo, copy and the files keep it.

use crate::file::{Item, SheetFile};
use kxmodel::edit::EditError;
use kxmodel::ElementId;

/// Locks (`on`) or unlocks the elements `ids`; a device as a whole when one of its parts is named. The form is locked
/// by its nature and stays as it is.
pub(super) fn set_lock(f: &mut SheetFile, ids: &[ElementId], on: bool) -> Result<(), EditError> {
    let items = super::Index::of(f).items(ids)?;
    for k in items {
        match &mut f.items[k] {
            Item::Device(d) if !d.locked => d.user_lock = on,
            Item::Wire { user_lock, .. }
            | Item::Line { user_lock, .. }
            | Item::Junction { user_lock, .. }
            | Item::Text { user_lock, .. }
            | Item::Shape { user_lock, .. }
            | Item::Graphic { user_lock, .. }
            | Item::DeviceText { user_lock, .. } => *user_lock = on,
            _ => {}
        }
    }
    Ok(())
}
