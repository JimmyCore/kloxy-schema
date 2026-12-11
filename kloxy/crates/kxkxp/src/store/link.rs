//! Making a symbol a view of a device, as [`Edit::Link`](kxmodel::edit::Edit::Link) asks: a further terminal joins the
//! strip of the device, a contact goes to a coil of it, another view shows its tag.

use super::place::{assign_contact, link_view, Before, SymbolReader};
use super::text::{put_part_text, refresh_outline, shown_tag};
use super::{Index, Register};
use crate::file::{Item, Part, PlacementRec, Role, SheetFile};
use kxmodel::edit::EditError;
use kxmodel::placing;
use kxmodel::{DeviceId, ElementId, Family};

/// Makes the symbol `view` (any of its parts) a view of `device`.
pub(super) fn link(f: &mut SheetFile, reg: &mut Register, before: &Before, reader: Option<&dyn SymbolReader>, view: ElementId, device: DeviceId) -> Result<(), EditError> {
    let &(k, _) = Index::of(f).at.get(&view.as_u32()).ok_or(EditError::NoElement(view))?;
    let Item::Device(d) = &mut f.items[k] else { return Err(EditError::WrongElement(view, "kein Teil eines Geräts")) };
    let pid = d.placement.ok_or(EditError::WrongElement(view, "kein Teil eines Geräts"))?;
    let refuse = |m: &str| EditError::Refused(m.into());
    let at = reg.placements.iter().position(|p| p.id == pid).ok_or_else(|| refuse("Symbol nicht gefunden."))?;
    let tag = reg.devices.iter().find(|x| x.id == device.as_i64()).ok_or_else(|| refuse("Gerät nicht gefunden."))?;
    let shown = shown_tag(reg.rule, &tag.tag, &tag.plant, &tag.place, &f.head.plant, &f.head.place);
    match d.role {
        Role::Main => return Err(refuse("Das Symbol ist selbst ein Hauptsymbol: zum Umbenennen das Kennzeichen ändern.")),
        Role::Part | Role::Linked => {}
        _ => return Err(refuse("Dieses Symbol gehört zu keinem Gerät (Prinzip- oder Zeichensymbol).")),
    }
    let part = d.role == Role::Part;
    let main = main_of(reg, reader, device.as_i64(), part.then_some(&reg.placements[at]));
    if part && main.is_none() {
        return Err(refuse("Das Gerät hat kein Hauptsymbol dieser Art (eine weitere Klemme braucht die erste der Leiste)."));
    }
    let family = Family::new(d.family.clone());
    let ctype = placing::contact_type(&family).filter(|_| d.role == Role::Linked);
    let mut rec = reg.placements.remove(at);
    if ctype.is_some() {
        free_slots(&mut reg.placements, pid);
        rec.master = None;
    }
    rec.device = Some(device.as_i64());
    if part {
        rec.master = main;
    }
    let (plant, place) = (f.head.plant.clone(), f.head.place.clone());
    if let Some(ctype) = ctype {
        // the mirror of the coil it left changes even when no coil of the device takes it
        reg.mirror = true;
        if let Some(reader) = reader {
            let devices = reg.devices();
            assign_contact(d, &mut rec, reg, &devices, reader, ctype);
        }
    } else if d.role == Role::Linked && d.family.contains("Ger") {
        link_view(d, &mut rec, reg, before, (&plant, &place));
    }
    // the tag field of the symbol; a further terminal of a strip keeps an empty one
    for p in d.parts.iter_mut() {
        if matches!(p, Part::Text { field, text, .. } if field == "tag" && *text != shown && !(part && text.trim().is_empty())) {
            put_part_text(p, &shown);
        }
    }
    refresh_outline(d);
    reg.placements.insert(at, rec);
    Ok(())
}

/// The main symbol of `device`; for a part symbol `of` one of its own kind.
fn main_of(reg: &Register, reader: Option<&dyn SymbolReader>, device: i64, of: Option<&PlacementRec>) -> Option<i64> {
    let family = |r: &PlacementRec| {
        let def = reg.symbols.iter().find(|s| s.name == r.symbol)?.definition()?;
        reader?.kind(&def).ok().map(|k| k.family)
    };
    reg.placements.iter().filter(|m| m.device == Some(device) && m.role == Role::Main).find(|m| of.is_none_or(|v| m.class == v.class && family(m) == family(v))).map(|m| m.id)
}

/// The contact `pid` leaves the slots of its coil.
pub(super) fn free_slots(placements: &mut [PlacementRec], pid: i64) {
    for s in placements.iter_mut().flat_map(|p| p.slots.iter_mut()) {
        if s.placement == Some(pid) {
            s.placement = None;
        }
    }
}
