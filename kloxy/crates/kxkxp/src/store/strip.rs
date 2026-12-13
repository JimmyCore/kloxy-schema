//! Splitting a terminal strip, as [`Edit::SplitStrip`](kxmodel::edit::Edit::SplitStrip) asks: terminals that stand apart
//! become a strip of their own with a device of its own.

use super::text::{parse_tag, put_part_text, refresh_outline, shown_tag};
use super::{owner, set_owner, Index, Register};
use crate::file::{Class, Item, Part, Role, SheetFile};
use kxmodel::edit::EditError;
use kxmodel::ElementId;

/// The terminals `terminal` and `rest` leave their strip for a device named `tag`: `terminal` becomes its main symbol, the
/// others belong to it.
pub(super) fn split(f: &mut SheetFile, reg: &mut Register, terminal: ElementId, rest: &[ElementId], input: &str) -> Result<(), EditError> {
    let refuse = |m: &str| EditError::Refused(m.into());
    let index = Index::of(f);
    let mut views = Vec::new();
    for id in std::iter::once(&terminal).chain(rest) {
        let &(k, _) = index.at.get(&id.as_u32()).ok_or(EditError::NoElement(*id))?;
        let Item::Device(d) = &f.items[k] else { return Err(EditError::WrongElement(*id, "kein Teil eines Geräts")) };
        let pid = d.placement.ok_or(EditError::WrongElement(*id, "kein Teil eines Geräts"))?;
        views.push((k, pid));
    }
    fn pos(reg: &Register, pid: i64) -> Result<usize, EditError> {
        reg.placements.iter().position(|p| p.id == pid).ok_or_else(|| EditError::Refused("Symbol nicht gefunden.".into()))
    }
    let (main_pid, strip) = {
        let rec = &reg.placements[pos(reg, views[0].1)?];
        let main = rec.master.filter(|_| rec.role == Role::Part && rec.class == Class::Terminal).ok_or_else(|| refuse("Das ist keine weitere Klemme einer Leiste."))?;
        let strip = reg.placements.iter().find(|p| p.id == main).and_then(owner).ok_or_else(|| refuse("Die Leiste hat kein Hauptsymbol."))?;
        (main, strip)
    };
    for (_, pid) in &views {
        let rec = &reg.placements[pos(reg, *pid)?];
        if rec.class != Class::Terminal || rec.master != Some(main_pid) {
            return Err(refuse("Die Klemmen gehören nicht zur selben Leiste."));
        }
    }
    let (plant, place, tag) = parse_tag(input, reg.rule);
    if plant.is_some() || place.is_some() {
        return Err(refuse("Anlage und Ort kommen von der Leiste; die neue Leiste braucht nur ein Kennzeichen."));
    }
    if tag.is_empty() {
        return Err(refuse("Kennzeichen darf nicht leer sein."));
    }
    let (_, plant, place, _) = reg.tag_rec(strip).ok_or_else(|| refuse("Die Leiste gibt es nicht."))?;
    let (plant, place) = (plant.to_string(), place.to_string());
    if reg.devices.iter().any(|d| d.tag.eq_ignore_ascii_case(&tag) && d.plant == plant && d.place == place)
        || reg.cables.iter().any(|c| c.tag.eq_ignore_ascii_case(&tag) && c.plant == plant && c.place == place)
    {
        return Err(EditError::Refused(format!("-{tag} gibt es schon.")));
    }
    let mut device = reg.devices.iter().find(|d| d.id == strip).cloned().ok_or_else(|| refuse("Die Leiste gibt es nicht."))?;
    device.id = reg.new_tag_id();
    device.tag = tag.clone();
    device.attrs = Default::default();
    let id = device.id;
    reg.devices.push(device);
    // the first terminal is the main symbol, the others follow it
    let new_main = views[0].1;
    copy_texts(f, main_pid, new_main);
    for (n, (k, pid)) in views.iter().enumerate() {
        let at = pos(reg, *pid)?;
        let rec = &mut reg.placements[at];
        if n == 0 {
            set_owner(rec, Some(id));
            rec.master = None;
            rec.role = Role::Main;
        } else {
            rec.master = Some(new_main);
            if owner(rec).is_some() {
                set_owner(rec, Some(id));
            }
        }
        let Item::Device(d) = &mut f.items[*k] else { continue };
        if n == 0 {
            d.role = Role::Main;
            d.master = None;
            let shown = shown_tag(reg.rule, &tag, &plant, &place, &f.head.plant, &f.head.place);
            for p in d.parts.iter_mut().filter(|p| matches!(p, Part::Text { field, .. } if field == "tag")) {
                put_part_text(p, &shown);
            }
            refresh_outline(d);
        } else {
            d.master = Some(new_main);
        }
    }
    reg.renamed.push(id);
    Ok(())
}

/// Gives the placement `to` the tag and type texts of the main terminal `from` where it lacks them, at the same place
/// relative to its symbol. Nothing happens when the main terminal is on another sheet.
fn copy_texts(f: &mut SheetFile, from: i64, to: i64) {
    let Some(src) = f.items.iter().find_map(|i| if let Item::Device(d) = i { d.placement.filter(|p| *p == from).map(|_| d.clone()) } else { None }) else { return };
    let Some(k) = f.items.iter().position(|i| matches!(i, Item::Device(d) if d.placement == Some(to))) else { return };
    let Item::Device(dst) = &mut f.items[k] else { return };
    let by = [dst.at[0] - src.at[0], dst.at[1] - src.at[1]];
    let mut next = f.head.next_id;
    for part in &src.parts {
        let Part::Text { field, .. } = part else { continue };
        let has = |field: &str| dst.parts.iter().any(|p| matches!(p, Part::Text { field: g, .. } if g == field));
        if !matches!(field.as_str(), "tag" | "type") || has(field) {
            continue;
        }
        let mut text = part.clone();
        if let Part::Text { id, at, outline, .. } = &mut text {
            *id = next;
            *at = at.map(|a| [a[0] + by[0], a[1] + by[1]]);
            *outline = outline.map(|o| [o[0] + by[0], o[1] + by[1], o[2] + by[0], o[3] + by[1]]);
            f.head.order.push(next);
            next += 1;
        }
        let end = dst.parts.iter().rposition(|p| !matches!(p, Part::Frame { .. })).map_or(dst.parts.len(), |i| i + 1);
        dst.parts.insert(end, text);
    }
    f.head.next_id = next;
}
