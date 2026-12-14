//! Making a symbol a view of a device or cable, as [`Edit::Link`](kxmodel::edit::Edit::Link) asks: a further terminal
//! joins the strip of the device, a contact goes to a coil of it, a core to its cable, another view shows its tag.

use super::place::{assign_contact, link_view, show_main, Before, SymbolReader};
use super::text::{put_part_text, refresh_outline, shown_tag};
use super::{owner, set_owner, Index, Register};
use crate::file::{self, Class, Item, Part, PlacementRec, Role, SheetFile};
use kxmodel::edit::{EditError, NewField};
use kxmodel::placing;
use kxmodel::{ElementId, Family, Field, PlacementId, TagId};

/// Makes the symbol `view` (any of its parts) a view of the device or cable `to`.
pub(super) fn link(f: &mut SheetFile, reg: &mut Register, before: &Before, reader: Option<&dyn SymbolReader>, view: ElementId, to: TagId) -> Result<(), EditError> {
    let &(k, _) = Index::of(f).at.get(&view.as_u32()).ok_or(EditError::NoElement(view))?;
    let Item::Device(d) = &mut f.items[k] else { return Err(EditError::WrongElement(view, "kein Teil eines Geräts")) };
    let pid = d.placement.ok_or(EditError::WrongElement(view, "kein Teil eines Geräts"))?;
    let refuse = |m: &str| EditError::Refused(m.into());
    let at = reg.placements.iter().position(|p| p.id == pid).ok_or_else(|| refuse("Symbol nicht gefunden."))?;
    let device = match to {
        TagId::Device(d) if reg.devices.iter().any(|x| x.id == d.as_i64()) => d.as_i64(),
        TagId::Cable(c) if reg.cables.iter().any(|x| x.id == c.as_i64()) => c.as_i64(),
        _ => return Err(refuse("Gerät oder Kabel nicht gefunden.")),
    };
    match (d.class == Class::Cable, to) {
        (true, TagId::Device(_)) => return Err(refuse("Ein Kabelsymbol zeigt ein Kabel, kein Gerät.")),
        (false, TagId::Cable(_)) => return Err(refuse("Nur ein Kabelsymbol zeigt ein Kabel.")),
        _ => {}
    }
    let (tag, plant, place, _) = reg.tag_rec(device).expect("found above");
    let shown = shown_tag(reg.rule, tag, plant, place, &f.head.plant, &f.head.place);
    match d.role {
        Role::Main => return Err(refuse("Das Symbol ist selbst ein Hauptsymbol: zum Umbenennen das Kennzeichen ändern.")),
        Role::Part | Role::Linked => {}
        _ => return Err(refuse("Dieses Symbol gehört zu keinem Gerät (Prinzip- oder Zeichensymbol).")),
    }
    let part = d.role == Role::Part;
    let main = main_of(reg, reader, device, part.then_some(&reg.placements[at]));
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
    set_owner(&mut rec, Some(device));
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

/// Makes the principle symbol `view` a part symbol of the device of the main symbol `master`: it becomes a linked
/// symbol of the family `Ger`, shares the device and shows the main symbol.
pub(super) fn link_principle(f: &mut SheetFile, reg: &mut Register, before: &Before, view: ElementId, master: PlacementId) -> Result<(), EditError> {
    let refuse = |m: &str| EditError::Refused(m.into());
    let &(k, _) = Index::of(f).at.get(&view.as_u32()).ok_or(EditError::NoElement(view))?;
    let (plant, place) = (f.head.plant.clone(), f.head.place.clone());
    let Item::Device(d) = &mut f.items[k] else { return Err(EditError::WrongElement(view, "kein Teil eines Geräts")) };
    let pid = d.placement.ok_or(EditError::WrongElement(view, "kein Teil eines Geräts"))?;
    let at = reg.placements.iter().position(|p| p.id == pid).ok_or_else(|| refuse("Symbol nicht gefunden."))?;
    let main = before.devices.placement(master).filter(|p| p.role == kxmodel::Role::Main).ok_or_else(|| refuse("Verknüpfen geht nur mit einem Hauptsymbol (Gerät, Fühler, Antrieb)."))?;
    let device = main.device.ok_or_else(|| refuse("Das Gerät hat kein Kennzeichen."))?;
    match d.role {
        Role::Main => return Err(refuse("Das Symbol ist selbst ein Hauptsymbol.")),
        Role::Other => {
            d.role = Role::Linked;
            d.class = Class::Equipment;
            d.family = "Ger".into();
        }
        Role::Linked if d.family == "Ger" => {}
        _ => return Err(refuse("Verknüpfen geht nur mit einem Prinzip-Symbol (ohne Geräteart).")),
    }
    let mut rec = reg.placements.remove(at);
    (rec.role, rec.class) = (d.role, d.class);
    set_owner(&mut rec, Some(device.as_i64()));
    show_main(d, &mut rec, reg, main, (&plant, &place));
    refresh_outline(d);
    reg.placements.insert(at, rec);
    Ok(())
}

/// Takes the link of a principle symbol away: no device, no main symbol, no texts of the device, empty fields.
pub(super) fn unlink_principle(f: &mut SheetFile, reg: &mut Register, view: ElementId) -> Result<(), EditError> {
    let &(k, _) = Index::of(f).at.get(&view.as_u32()).ok_or(EditError::NoElement(view))?;
    let Item::Device(d) = &mut f.items[k] else { return Err(EditError::WrongElement(view, "kein Teil eines Geräts")) };
    let pid = d.placement.ok_or(EditError::WrongElement(view, "kein Teil eines Geräts"))?;
    let rec = reg.placements.iter_mut().find(|p| p.id == pid).ok_or_else(|| EditError::Refused("Symbol nicht gefunden.".into()))?;
    if rec.master.is_none() {
        return Err(EditError::Refused("Das Symbol gehört zu keinem Gerät.".into()));
    }
    (rec.device, rec.cable, rec.master, d.master) = (None, None, None, None);
    rec.texts.retain(|t| t.number > 3);
    for p in d.parts.iter_mut() {
        if let Part::Text { field, text, .. } = p {
            if matches!(field.as_str(), "tag" | "location" | "type" | "text1" | "text2" | "text3") {
                text.clear();
            }
        }
    }
    refresh_outline(d);
    Ok(())
}

/// The name of a field in the file, for the fields a linked symbol can be given.
fn field_name(field: &Field) -> Option<String> {
    Some(match field {
        Field::Tag => "tag".into(),
        Field::Location => "location".into(),
        Field::Type => "type".into(),
        Field::Desc => "desc".into(),
        Field::Text(n @ 1..=3) => format!("text{n}"),
        _ => return None,
    })
}

/// Adds text fields to the symbol `view`, each showing what the field shows for that symbol; a field it has is left.
pub(super) fn add_fields(f: &mut SheetFile, reg: &Register, before: &Before, view: ElementId, fields: &[NewField]) -> Result<(), EditError> {
    let refuse = |m: &str| EditError::Refused(m.into());
    let &(k, _) = Index::of(f).at.get(&view.as_u32()).ok_or(EditError::NoElement(view))?;
    let (page_plant, page_place) = (f.head.plant.clone(), f.head.place.clone());
    let mut next = f.head.next_id;
    let mut order = std::mem::take(&mut f.head.order);
    let Item::Device(d) = &mut f.items[k] else {
        f.head.order = order;
        return Err(EditError::WrongElement(view, "kein Teil eines Geräts"));
    };
    let result = (|| {
        let rec = d.placement.and_then(|pid| reg.placements.iter().find(|p| p.id == pid)).ok_or_else(|| refuse("Symbol nicht gefunden."))?;
        let master = rec.master.and_then(|m| before.devices.placement(PlacementId::from_i64(m)));
        for n in fields {
            let name = field_name(&n.field).ok_or_else(|| refuse("Dieses Feld lässt sich nicht hinzufügen (Kennzeichen, Lage, Typ, Bezeichnung oder Text 1 bis 3)."))?;
            if d.parts.iter().any(|p| matches!(p, Part::Text { field, .. } if *field == name)) {
                continue;
            }
            let text = match &n.field {
                Field::Tag => {
                    rec.device.and_then(|dv| reg.tag_rec(dv)).map(|(tag, plant, place, _)| shown_tag(reg.rule, tag, plant, place, &page_plant, &page_place).replace('\n', "")).unwrap_or_default()
                }
                Field::Location => master.map(|m| m.location.trim().to_string()).filter(|l| !l.is_empty()).map(|l| format!("/{l}")).unwrap_or_default(),
                Field::Type => master.map(|m| m.article.trim().to_string()).unwrap_or_default(),
                Field::Text(num) => rec.texts.iter().find(|t| t.number == *num).map(|t| t.text.trim().to_string()).unwrap_or_default(),
                _ => String::new(),
            };
            let id = next;
            next += 1;
            let mut part = Part::Text {
                id,
                field: name,
                text: String::new(),
                at: Some(n.at),
                look: file::TextLook { align: Some(file::Align::Left), ..super::text_look(n.size) },
                outline: Some([n.at[0], n.at[1], n.at[0] + 10.0, n.at[1] + n.size.ceil()]),
            };
            // an empty field keeps its default box
            if !text.is_empty() {
                put_part_text(&mut part, &text);
            }
            // before the closing frame of the group
            let end = d.parts.iter().rposition(|p| matches!(p, Part::Frame { .. })).filter(|e| *e > 0).unwrap_or(d.parts.len());
            let behind = d.parts.get(end).map(Part::id);
            d.parts.insert(end, part);
            let at = behind.and_then(|b| order.iter().position(|o| *o == b)).unwrap_or(order.len());
            order.insert(at, id);
        }
        refresh_outline(d);
        Ok(())
    })();
    f.head.order = order;
    f.head.next_id = next;
    result
}

/// The main symbol of the device or cable `device`; for a part symbol `of` one of its own kind.
fn main_of(reg: &Register, reader: Option<&dyn SymbolReader>, device: i64, of: Option<&PlacementRec>) -> Option<i64> {
    let family = |r: &PlacementRec| {
        let def = reg.symbols.iter().find(|s| s.name == r.symbol)?.definition()?;
        reader?.kind(&def).ok().map(|k| k.family)
    };
    reg.placements.iter().filter(|m| owner(m) == Some(device) && m.role == Role::Main).find(|m| of.is_none_or(|v| m.class == v.class && family(m) == family(v))).map(|m| m.id)
}

/// The contact `pid` leaves the slots of its coil.
pub(super) fn free_slots(placements: &mut [PlacementRec], pid: i64) {
    for s in placements.iter_mut().flat_map(|p| p.slots.iter_mut()) {
        if s.placement == Some(pid) {
            s.placement = None;
        }
    }
}
