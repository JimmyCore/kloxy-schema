//! Splitting a terminal strip, as [`Edit::SplitStrip`](kxmodel::edit::Edit::SplitStrip) asks: terminals that stand apart
//! become a strip of their own with a device of its own. The terminal is a further terminal of the strip, or one of
//! several main terminals of it; the terminals that follow it stay with it.

use super::text::{parse_tag, put_part_text, refresh_outline, shown_tag};
use super::{owner, set_owner, Index, Register};
use crate::file::{self, Class, Item, Part, Role, SheetFile};
use kxmodel::edit::EditError;
use kxmodel::ElementId;

/// The terminals `terminal` and `rest` leave their strip for a device named `tag`: `terminal` becomes its main symbol, the
/// others belong to it. A main terminal brings all terminals that belong to it. `from` is the main terminal the texts are
/// copied from when it stands on another sheet.
pub(super) fn split(f: &mut SheetFile, reg: &mut Register, from: Option<&file::Device>, terminal: ElementId, rest: &[ElementId], input: &str) -> Result<(), EditError> {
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
    let first = reg.placements[pos(reg, views[0].1)?].clone();
    if first.class != Class::Terminal {
        return Err(refuse("Das ist keine Klemme."));
    }
    // a further terminal leaves the main terminal it belongs to; a main terminal leaves the other main terminals of its strip
    let (main_pid, strip, own_main) = match (first.role, first.master) {
        (Role::Part, Some(main)) => (main, reg.placements.iter().find(|p| p.id == main).and_then(owner), false),
        (Role::Main, _) => {
            let strip = owner(&first);
            if !reg.placements.iter().any(|p| p.id != first.id && p.role == Role::Main && p.class == Class::Terminal && owner(p) == strip) {
                return Err(refuse("Das ist das einzige Hauptsymbol der Leiste."));
            }
            (first.id, strip, true)
        }
        _ => return Err(refuse("Das ist keine weitere Klemme einer Leiste.")),
    };
    let strip = strip.ok_or_else(|| refuse("Die Leiste hat kein Hauptsymbol."))?;
    for (_, pid) in views.iter().skip(own_main as usize) {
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
    let main = reg.placements.iter().find(|p| p.id == main_pid).cloned();
    let mut device = reg.devices.iter().find(|d| d.id == strip).cloned().ok_or_else(|| refuse("Die Leiste gibt es nicht."))?;
    device.id = reg.new_tag_id();
    device.tag = tag.clone();
    device.attrs = Default::default();
    let id = device.id;
    reg.devices.push(device);
    // the first terminal is the main symbol, the others follow it
    let new_main = views[0].1;
    if !own_main {
        copy_texts(f, from, main_pid, new_main);
    }
    for (n, (k, pid)) in views.iter().enumerate() {
        let at = pos(reg, *pid)?;
        let rec = &mut reg.placements[at];
        if n == 0 {
            set_owner(rec, Some(id));
            rec.master = None;
            rec.role = Role::Main;
            if let (false, Some(m)) = (own_main, &main) {
                // a further terminal drawn like the main terminal it leaves
                (rec.symbol, rec.title, rec.letter) = (m.symbol.clone(), m.title.clone(), m.letter.clone());
            }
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
            if let (false, Some(m)) = (own_main, &main) {
                d.symbol.clone_from(&m.symbol);
            }
            let shown = shown_tag(reg.rule, &tag, &plant, &place, &f.head.plant, &f.head.place);
            for p in d.parts.iter_mut().filter(|p| matches!(p, Part::Text { field, .. } if field == "tag")) {
                put_part_text(p, &shown);
            }
            refresh_outline(d);
        } else {
            d.master = Some(new_main);
        }
    }
    // what belongs to the new main terminal belongs to its device
    let others: Vec<i64> = reg.placements.iter().filter(|p| p.master == Some(new_main) && p.id != new_main && owner(p).is_some()).map(|p| p.id).collect();
    for rec in reg.placements.iter_mut().filter(|p| others.contains(&p.id)) {
        set_owner(rec, Some(id));
    }
    reg.renamed.push(id);
    Ok(())
}

/// Gives the placement `to` the tag and type texts of the main terminal `from` where it lacks them, at the same place
/// relative to its symbol. The main terminal is on this sheet or `other` is it.
fn copy_texts(f: &mut SheetFile, other: Option<&file::Device>, from: i64, to: i64) {
    let here = f.items.iter().find_map(|i| if let Item::Device(d) = i { d.placement.filter(|p| *p == from).map(|_| d.clone()) } else { None });
    let Some(src) = here.or_else(|| other.cloned()) else { return };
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
            next += 1;
        }
        let end = dst.parts.iter().rposition(|p| !matches!(p, Part::Frame { .. })).map_or(dst.parts.len(), |i| i + 1);
        // drawn before the end of the group
        let at = dst.parts.get(end).and_then(|p| f.head.order.iter().position(|i| *i == p.id())).unwrap_or(f.head.order.len());
        f.head.order.insert(at, text.id());
        dst.parts.insert(end, text);
    }
    f.head.next_id = next;
}
