//! The cable core a conductor runs in: an attribute of the conductor, kept at its first piece.

use super::{Index, Register};
use crate::file::{self, Item, SheetFile};
use kxmodel::edit::EditError;
use kxmodel::{CoreColor, CoreRef, ElementId, Sheet};

/// Assigns the core `core` to the conductor that `conductor` (any of its pieces) belongs to; `None` takes it off.
pub(super) fn set_core(f: &mut SheetFile, reg: &Register, m: &Sheet, conductor: ElementId, core: Option<&CoreRef>) -> Result<(), EditError> {
    let c = m.conductor_of(conductor).ok_or(EditError::WrongElement(conductor, "kein Leiter"))?;
    if let Some(r) = core {
        if !reg.cables.iter().any(|x| x.id == r.cable.as_i64()) {
            return Err(EditError::Refused("Dieses Kabel gibt es nicht (mehr).".into()));
        }
        if r.core.trim().is_empty() {
            return Err(EditError::Refused("Die Ader braucht einen Namen.".into()));
        }
    }
    let &(k, _) = Index::of(f).at.get(&c.id.as_u32()).ok_or(EditError::NoElement(c.id))?;
    let Item::Wire { conductor: rec, .. } = &mut f.items[k] else { return Err(EditError::WrongElement(c.id, "kein Leiter")) };
    let mut data = rec.take().unwrap_or_default();
    data.core = core.map(|r| file::Known { value: file::CoreRefRec { cable: r.cable.as_i64(), core: r.core.trim().to_string() }, origin: file::Origin::Set });
    *rec = (data != file::ConductorRec::default()).then_some(data);
    Ok(())
}

/// Sets the colour a person chose for the conductor that `conductor` (any of its pieces) belongs to; `None` takes it off.
pub(super) fn set_conductor_color(f: &mut SheetFile, m: &Sheet, conductor: ElementId, color: Option<CoreColor>) -> Result<(), EditError> {
    let c = m.conductor_of(conductor).ok_or(EditError::WrongElement(conductor, "kein Leiter"))?;
    let &(k, _) = Index::of(f).at.get(&c.id.as_u32()).ok_or(EditError::NoElement(c.id))?;
    let Item::Wire { conductor: rec, .. } = &mut f.items[k] else { return Err(EditError::WrongElement(c.id, "kein Leiter")) };
    let mut data = rec.take().unwrap_or_default();
    data.color = color.map(|c| file::Known { value: c.code().to_string(), origin: file::Origin::Set });
    *rec = (data != file::ConductorRec::default()).then_some(data);
    Ok(())
}
