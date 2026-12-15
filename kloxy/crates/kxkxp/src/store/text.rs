//! Operations on the texts of devices: tag, article, pin names and the other fields. A text change refits the box of
//! the text to its new width, keeping its justified edge, and the outline of the device follows its parts.

use super::{bbox_union, refused, Index, Register};
use crate::file::{self, Device, Item, Part, PlacementRec, Rect, SheetFile, TagRule};
use kxmodel::edit::EditError;
use kxmodel::{ElementId, Field, Sheet, What, P};

/// The box of a text of `size` after its text changed to `text`: as wide as the text, the edge it is justified on stays.
fn refit(old: Rect, size: f64, align: Option<file::Align>, text: &str) -> Rect {
    let w = kxmodel::fitted_width(text, size);
    let width = old[2] - old[0];
    let x = match align {
        Some(file::Align::Center) => old[0] + width / 2.0 - w / 2.0,
        Some(file::Align::Right) => old[0] + width - w,
        _ => old[0],
    };
    [x, old[1], x + w, old[3]]
}

/// Sets the text of a text part and refits its box; `at` is the corner of the box unless the part has a point of its own.
pub(super) fn put_part_text(p: &mut Part, text: &str) {
    match p {
        Part::Text { text: t, at, look, outline, .. } => {
            *t = text.to_string();
            if let Some(o) = outline {
                *o = refit(*o, look.size_pt, look.align, text);
                if let Some(a) = at {
                    *a = [o[0], o[1]];
                }
            }
        }
        Part::Pin { name, at, label: Some(l), outline, .. } => {
            *name = text.trim().to_string();
            refit_label(l, at, outline, text);
        }
        Part::Port { at, label: Some(l), outline, .. } => refit_label(l, at, outline, text),
        _ => {}
    }
}

/// Sets the text of a free text or a text of a device outside its group; a box it has follows the new width, and the
/// corner of the box with it. Without a box the text is as wide as it is set and the corner follows the same way.
pub(super) fn put_free_text(i: &mut Item, text: &str) {
    let (t, at, look, area) = match i {
        Item::Text { text, at, look, area, .. } => (text, Some(at), look, area),
        Item::DeviceText { text, at, look, area, .. } => (text, at.as_mut(), look, area),
        _ => return,
    };
    let was = std::mem::replace(t, text.to_string());
    if let Some(a) = area {
        let old = *a;
        *a = refit(old, look.size_pt, look.align, text);
        // a point of its own (a pin name) stays where it is
        if let Some(at) = at.filter(|p| **p == [old[0], old[1]]) {
            *at = [a[0], a[1]];
        }
    } else if let Some(at) = at {
        let gap = kxmodel::fitted_width(&was, look.size_pt) - kxmodel::fitted_width(text, look.size_pt);
        match look.align {
            Some(file::Align::Center) => at[0] += gap / 2.0,
            Some(file::Align::Right) => at[0] += gap,
            _ => {}
        }
    }
}

/// A pin or port label: its box follows the text, the outline of the part also covers its point.
fn refit_label(l: &mut file::PinLabel, at: &P, outline: &mut Option<Rect>, text: &str) {
    l.text = text.to_string();
    let Some(old) = l.area.or(*outline) else { return };
    let area = refit(old, l.look.size_pt, l.look.align, text);
    l.area = l.area.map(|_| area);
    *outline = Some(bbox_union(area, *at));
}

/// The outline of a device is the box of all its parts but the frame.
pub(super) fn refresh_outline(d: &mut Device) {
    d.outline = d.parts.iter().filter(|p| !matches!(p, Part::Frame { .. })).filter_map(Part::outline).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
}

/// Reads a typed tag: `=plant`, `+place` and the tag itself (`-K1`, `K1`), blanks dropped, upper case by the rule.
pub(super) fn parse_tag(input: &str, rule: TagRule) -> (Option<String>, Option<String>, String) {
    let s: String = input.split_whitespace().collect::<Vec<_>>().join("");
    let s = if rule.upper { s.to_uppercase() } else { s };
    let (mut plant, mut place, mut tag) = (None, None, String::new());
    let mut cur = String::new();
    let mut kind = '-';
    let mut flush = |k: char, v: &mut String| {
        if v.is_empty() {
            return;
        }
        match k {
            '=' => plant = Some(std::mem::take(v)),
            '+' => place = Some(std::mem::take(v)),
            _ => tag = std::mem::take(v),
        }
    };
    for c in s.chars() {
        if c == '=' || c == '+' || c == '-' {
            flush(kind, &mut cur);
            kind = c;
        } else {
            cur.push(c);
        }
    }
    flush(kind, &mut cur);
    (plant, place, tag)
}

/// What a device shows for its tag on a sheet of plant `page_plant` and place `page_place`: plant and place only where
/// they differ from the sheet's, one per line.
pub(super) fn shown_tag(rule: TagRule, tag: &str, plant: &str, place: &str, page_plant: &str, page_place: &str) -> String {
    let mut lines = Vec::new();
    if !plant.is_empty() && plant != page_plant {
        lines.push(format!("={plant}"));
    }
    if !place.is_empty() && (place != page_place || tag.is_empty()) {
        lines.push(format!("+{place}"));
    }
    if !tag.is_empty() {
        lines.push(if rule.prefix { format!("-{tag}") } else { tag.to_string() });
    }
    lines.join("\n")
}

/// A linked contact of a coil: its tag decides the coil it belongs to.
fn is_contact(p: &PlacementRec) -> bool {
    matches!(p.role, file::Role::Linked | file::Role::LinkedPart) && matches!(p.class, file::Class::Coil | file::Class::Switch | file::Class::Protection)
}

fn is_channel(p: &PlacementRec) -> bool {
    p.channel.is_some() || p.class == file::Class::PlcChannel
}

/// The device a part belongs to.
fn device_mut(f: &mut SheetFile, k: usize) -> &mut Device {
    match &mut f.items[k] {
        Item::Device(d) => d,
        _ => unreachable!("the index says this item is a device"),
    }
}

/// The tag a device gets by the text the user typed: the device record of that tag (made when there is none), the text
/// the sheet shows for it. Returns that text.
fn retag(f: &mut SheetFile, reg: &mut Register, k: usize, input: &str) -> Option<String> {
    let pid = device_mut(f, k).placement?;
    let (page_plant, page_place) = (f.head.plant.clone(), f.head.place.clone());
    let at = reg.placements.iter().position(|p| p.id == pid)?;
    let (plant, place, tag) = parse_tag(input, reg.rule);
    if tag.is_empty() && place.is_none() {
        super::set_owner(&mut reg.placements[at], None);
        return Some(String::new());
    }
    let (plant, place) = (plant.unwrap_or(page_plant.clone()), place.unwrap_or(page_place.clone()));
    let class = reg.placements[at].class;
    let shown = shown_tag(reg.rule, &tag, &plant, &place, &page_plant, &page_place);
    // a device only this placement shows keeps its record, and so its id, under the new tag, as in EWF
    if let Some(old) = reg.placements[at].device.filter(|_| !tag.is_empty() && class != file::Class::Cable) {
        let alone = reg.placements.iter().filter(|p| p.device == Some(old)).count() == 1;
        let taken = reg.devices.iter().any(|d| d.id != old && d.tag == tag && d.plant == plant && d.place == place);
        if let Some(d) = reg.devices.iter_mut().find(|d| d.id == old && !d.tag.is_empty() && d.plant == plant && d.place == place).filter(|_| alone && !taken) {
            d.tag = tag.to_string();
            return Some(shown);
        }
    }
    let id = device_for(reg, &tag, &plant, &place, class);
    super::set_owner(&mut reg.placements[at], Some(id));
    Some(shown)
}

/// The device of `tag` at `plant` and `place`, or the cable when `class` is the cable class; made when there is none.
/// Devices without a tag are told apart by their class. A new one takes, as in EWF, the id one above the highest.
pub(super) fn device_for(reg: &mut Register, tag: &str, plant: &str, place: &str, class: file::Class) -> i64 {
    if class == file::Class::Cable {
        if let Some(c) = reg.cables.iter().find(|c| c.tag == tag && c.plant == plant && c.place == place) {
            return c.id;
        }
        let id = reg.new_tag_id();
        reg.cables.push(file::CableRec { id, tag: tag.to_string(), plant: plant.to_string(), place: place.to_string(), ..Default::default() });
        return id;
    }
    if let Some(d) = reg.devices.iter().find(|d| d.tag == tag && d.plant == plant && d.place == place && (!tag.is_empty() || d.class == class)) {
        return d.id;
    }
    let id = reg.new_tag_id();
    reg.devices.push(file::DeviceRec { id, tag: tag.to_string(), class, plant: plant.to_string(), place: place.to_string(), attrs: Default::default() });
    id
}

/// Sets the text of element `id` as the sheet does for a text object: the tag, the article and the names of the pins
/// keep up what the register keeps of them.
fn put_text(f: &mut SheetFile, reg: &mut Register, id: ElementId, text: &str) -> Result<(), EditError> {
    let index = Index::of(f);
    let Some(&(k, in_device)) = index.at.get(&id.as_u32()) else { return Err(EditError::NoElement(id)) };
    if !in_device {
        return match &mut f.items[k] {
            Item::Text { .. } => {
                put_free_text(&mut f.items[k], text);
                Ok(())
            }
            Item::DeviceText { .. } => {
                put_free_text(&mut f.items[k], text);
                Ok(())
            }
            // a data field of the form keeps its frame; an empty field has no text, as in EWF
            Item::Form { form: file::FormKind::Field(_), text: t, .. } => {
                *t = (!text.is_empty()).then(|| text.to_string());
                Ok(())
            }
            // a fixed text of the form: this sheet shows its own text for it
            Item::Form { text: t @ Some(_), .. } => {
                *t = Some(text.to_string());
                Ok(())
            }
            _ => Err(refused("Diesen Text ändern")),
        };
    }
    let Item::Device(d) = &f.items[k] else { return Err(refused("Diesen Text ändern")) };
    let Some(pi) = d.parts.iter().position(|p| p.id() == id.as_u32()) else { return Err(refused("Diesen Text ändern")) };
    enum Kind {
        Tag,
        Article,
        Pin,
        Other,
    }
    let (kind, field) = match &d.parts[pi] {
        Part::Text { field, .. } if field == "tag" => (Kind::Tag, field.clone()),
        // the first type text is the article; a further one shows something else (a maker) and changes alone
        Part::Text { field, .. } if field == "type" && d.parts.iter().position(|p| matches!(p, Part::Text { field, .. } if field == "type")) == Some(pi) => (Kind::Article, field.clone()),
        Part::Text { field, .. } => (Kind::Other, field.clone()),
        Part::Pin { label: Some(_), .. } => (Kind::Pin, "pin".to_string()),
        Part::Port { label: Some(_), .. } => (Kind::Other, "point".to_string()),
        _ => return Err(refused("Diesen Text ändern")),
    };
    let placement = d.placement.and_then(|pid| reg.placements.iter().position(|p| p.id == pid));
    match kind {
        Kind::Tag => {
            // a contact leaves its coil and goes to one of its new tag afterwards
            if let Some(i) = placement.filter(|i| is_contact(&reg.placements[*i])) {
                let pid = reg.placements[i].id;
                super::link::free_slots(&mut reg.placements, pid);
                reg.placements[i].master = None;
                reg.reassign.push(pid);
            }
            put_part_text(&mut device_mut(f, k).parts[pi], text);
            if let Some(shown) = retag(f, reg, k, text) {
                if shown != text {
                    put_part_text(&mut device_mut(f, k).parts[pi], &shown);
                }
            }
        }
        Kind::Article => put_article(f, reg, k, text),
        Kind::Pin => {
            let d = device_mut(f, k);
            // the pin names of the register run in the order of the pins on the sheet
            let n = d.parts[..pi].iter().filter(|p| matches!(p, Part::Pin { label: Some(_), .. })).count();
            put_part_text(&mut d.parts[pi], text);
            if let Some(i) = placement {
                let pins = &mut reg.placements[i].pins;
                match n.cmp(&pins.len()) {
                    std::cmp::Ordering::Less => pins[n] = text.trim().to_string(),
                    std::cmp::Ordering::Equal => pins.push(text.trim().to_string()),
                    std::cmp::Ordering::Greater => {}
                }
            }
        }
        Kind::Other => {
            // the texts of a PLC channel are kept in the register and on the partner as well
            if let Some(i) = placement.filter(|i| is_channel(&reg.placements[*i])) {
                let pid = reg.placements[i].id;
                if super::channel::set_text(reg, pid, &field, text) {
                    return Ok(());
                }
            }
            put_part_text(&mut device_mut(f, k).parts[pi], text);
        }
    }
    refresh_outline(device_mut(f, k));
    Ok(())
}

/// The text part of `field` of the device `device` is a part of.
fn device_text(m: &Sheet, device: ElementId, field: &Field) -> Result<ElementId, EditError> {
    let dev = m.group_of(device).ok_or(EditError::WrongElement(device, "kein Teil eines Geräts"))?;
    dev.text(field).map(|t| t.id).ok_or(EditError::WrongElement(device, "ein Gerät ohne dieses Textfeld"))
}

pub(super) fn set_tag(f: &mut SheetFile, reg: &mut Register, m: &Sheet, device: ElementId, tag: &str) -> Result<(), EditError> {
    let t = device_text(m, device, &Field::Tag)?;
    put_text(f, reg, t, tag)
}

/// Sets the article of the device at item `k`: the type texts show it, the register keeps it.
fn put_article(f: &mut SheetFile, reg: &mut Register, k: usize, article: &str) {
    let typ = article.trim();
    let d = device_mut(f, k);
    for p in d.parts.iter_mut().filter(|p| matches!(p, Part::Text { field, .. } if field == "type")) {
        put_part_text(p, typ);
    }
    d.article = typ.to_string();
    let pid = d.placement;
    if let Some(i) = pid.and_then(|pid| reg.placements.iter().position(|p| p.id == pid)) {
        reg.placements[i].article = typ.to_string();
        // the article of a cable symbol is the article of its cable
        if let Some(c) = reg.placements[i].cable.and_then(|id| reg.cables.iter_mut().find(|c| c.id == id)) {
            c.article = (!typ.is_empty()).then(|| file::Known { value: typ.to_string(), origin: file::Origin::Set });
        }
    }
    refresh_outline(device_mut(f, k));
}

/// The article of the device `device` is part of; a device without a type text keeps it all the same.
pub(super) fn set_article(f: &mut SheetFile, reg: &mut Register, m: &Sheet, device: ElementId, article: &str) -> Result<(), EditError> {
    let dev = m.device_of(device).ok_or(EditError::WrongElement(device, "kein Teil eines Geräts"))?;
    match dev.text(&Field::Type) {
        Some(t) => put_text(f, reg, t.id, article),
        None => {
            let &(k, _) = Index::of(f).at.get(&dev.symbol.as_u32()).ok_or(EditError::NoElement(dev.symbol))?;
            put_article(f, reg, k, article);
            Ok(())
        }
    }
}

pub(super) fn set_device_text(f: &mut SheetFile, reg: &mut Register, m: &Sheet, device: ElementId, field: &Field, text: &str) -> Result<(), EditError> {
    if matches!(field, Field::Tag | Field::Type | Field::Pin) {
        return Err(EditError::Refused("Kennzeichen, Artikel und Anschlussnamen haben eigene Operationen.".into()));
    }
    let t = device_text(m, device, field)?;
    put_text(f, reg, t, text)
}

/// The numbered text `number` the register keeps for the device `device` is part of; the text part of that number on the
/// device shows it too. Unchanged when the register has it already.
pub(super) fn set_numbered_text(f: &mut SheetFile, reg: &mut Register, m: &Sheet, device: ElementId, number: u8, text: &str) -> Result<(), EditError> {
    if !(1..=9).contains(&number) {
        return Err(EditError::Refused("Die Textnummer geht von 1 bis 9.".into()));
    }
    let pid = m.device_of(device).and_then(|d| d.placement).ok_or(EditError::WrongElement(device, "kein Teil eines Geräts"))?.as_i64();
    let value = text.trim();
    let Some(rec) = reg.placements.iter_mut().find(|p| p.id == pid) else { return Ok(()) };
    let at = rec.texts.iter().position(|t| t.number == number);
    if at.map(|i| rec.texts[i].text.trim()).unwrap_or_default() == value {
        return Ok(());
    }
    match (at, value.is_empty()) {
        (Some(i), true) => {
            rec.texts.remove(i);
        }
        (Some(i), false) => rec.texts[i].text = value.to_string(),
        (None, true) => {}
        (None, false) => {
            let i = rec.texts.iter().position(|t| t.number > number).unwrap_or(rec.texts.len());
            rec.texts.insert(i, file::NumberedText { number, text: value.to_string() });
        }
    }
    let field = format!("text{number}");
    for k in 0..f.items.len() {
        let Item::Device(d) = &mut f.items[k] else { continue };
        if d.placement != Some(pid) {
            continue;
        }
        for p in d.parts.iter_mut().filter(|p| matches!(p, Part::Text { field: x, .. } if *x == field)) {
            match p {
                // an emptied text keeps its box, as the sheet does
                Part::Text { text: t, .. } if value.is_empty() => t.clear(),
                p => put_part_text(p, value),
            }
        }
        refresh_outline(d);
    }
    Ok(())
}

pub(super) fn set_pin_name(f: &mut SheetFile, reg: &mut Register, m: &Sheet, pin: ElementId, name: &str) -> Result<(), EditError> {
    if !Index::of(f).at.contains_key(&pin.as_u32()) {
        return Err(EditError::NoElement(pin));
    }
    if !matches!(m.what(pin), What::Device { part: kxmodel::DevPart::Text(Field::Pin), .. }) {
        return Err(EditError::WrongElement(pin, "kein Anschluss"));
    }
    put_text(f, reg, pin, name)
}

pub(super) fn set_text(f: &mut SheetFile, reg: &mut Register, m: &Sheet, text: ElementId, to: &str) -> Result<(), EditError> {
    if !Index::of(f).at.contains_key(&text.as_u32()) {
        return Err(EditError::NoElement(text));
    }
    if matches!(m.what(text), What::Wire(_) | What::Line(_) | What::Junction(_) | What::Shape(_)) {
        return Err(EditError::WrongElement(text, "kein Text"));
    }
    put_text(f, reg, text, to)
}

/// Renames the device `device` (any of its parts) shows: the device record takes the new tag, every view of it on every
/// sheet shows it afterwards ([`show_tags`]). Plant and place come from the sheet; a tag another device has is refused,
/// a break may carry the tag of its source.
pub(super) fn rename_device(reg: &mut Register, m: &Sheet, device: ElementId, input: &str) -> Result<(), EditError> {
    let pid = m.tagged_placement_of(device).ok_or(EditError::WrongElement(device, "kein Teil eines Geräts"))?.as_i64();
    let (plant, place, tag) = parse_tag(input, reg.rule);
    if plant.is_some() || place.is_some() {
        return Err(EditError::Refused("Anlage und Ort kommen vom Blatt; umbenennen ändert nur das Kennzeichen.".into()));
    }
    if tag.is_empty() {
        return Err(EditError::Refused("Kennzeichen darf nicht leer sein.".into()));
    }
    let none = || EditError::Refused("Das Symbol gehört zu keinem Gerät und keinem Kabel.".into());
    let id = device_of_placement(&reg.placements, pid).ok_or_else(none)?;
    let (_, plant, place, class) = reg.tag_rec(id).ok_or_else(none)?;
    let (plant, place) = (plant.to_string(), place.to_string());
    // a break carries the tag of its source and occupies nothing; devices and cables share the tags
    let devices = reg.devices.iter().filter(|d| d.class != file::Class::Break).map(|d| (d.id, &d.tag, &d.plant, &d.place));
    let mut others = devices.chain(reg.cables.iter().map(|c| (c.id, &c.tag, &c.plant, &c.place)));
    if class != file::Class::Break && others.any(|(i, t, pl, pc)| i != id && t.eq_ignore_ascii_case(&tag) && *pl == plant && *pc == place) {
        return Err(EditError::Refused(format!("-{tag} gibt es schon. Um diese Ansicht jenem Gerät zuzuordnen, das Kennzeichen am Symbol ändern.")));
    }
    match reg.devices.iter_mut().find(|d| d.id == id) {
        Some(d) => d.tag = tag,
        None => reg.cables.iter_mut().filter(|c| c.id == id).for_each(|c| c.tag = tag.clone()),
    }
    reg.renamed.push(id);
    Ok(())
}

/// The device or cable a placement shows: its own, else that of its main symbol.
pub(super) fn device_of_placement(placements: &[PlacementRec], pid: i64) -> Option<i64> {
    let p = placements.iter().find(|p| p.id == pid)?;
    super::owner(p).or_else(|| placements.iter().find(|m| Some(m.id) == p.master).and_then(super::owner))
}

/// Every view of the devices and cables `ids` on every sheet shows the tag it has now.
pub(super) fn show_tags(folder: &mut crate::Folder, ids: &[i64]) {
    let rule = folder.data.project.tag_rule;
    let named = |id: i64, tag: &str, plant: &str, place: &str| ids.contains(&id).then(|| (id, (tag.to_string(), plant.to_string(), place.to_string())));
    let devices: std::collections::HashMap<i64, (String, String, String)> =
        folder.data.devices.iter().filter_map(|d| named(d.id, &d.tag, &d.plant, &d.place)).chain(folder.data.cables.iter().filter_map(|c| named(c.id, &c.tag, &c.plant, &c.place))).collect();
    let shows: std::collections::HashMap<i64, i64> =
        folder.data.placements.iter().filter_map(|p| device_of_placement(&folder.data.placements, p.id).filter(|d| devices.contains_key(d)).map(|d| (p.id, d))).collect();
    let sheets: Vec<u32> = folder.data.project.sheets.iter().map(|s| s.id).collect();
    for id in sheets {
        let Ok(f) = folder.sheet(id) else { continue };
        let (page_plant, page_place) = (f.head.plant.clone(), f.head.place.clone());
        for item in f.items.iter_mut() {
            // the tag text of a device outside a device group (a cabinet housing)
            let loose = match &*item {
                Item::DeviceText { field, placement: Some(p), text, .. } if field == "tag" && !text.trim().is_empty() => {
                    shows.get(p).and_then(|id| devices.get(id)).map(|(tag, plant, place)| shown_tag(rule, tag, plant, place, &page_plant, &page_place)).filter(|shown| shown != text)
                }
                _ => None,
            };
            if let Some(shown) = loose {
                put_free_text(item, &shown);
                continue;
            }
            let Item::Device(d) = item else { continue };
            let Some((tag, plant, place)) = d.placement.and_then(|p| shows.get(&p)).and_then(|id| devices.get(id)) else { continue };
            let shown = shown_tag(rule, tag, plant, place, &page_plant, &page_place);
            let mut changed = false;
            for p in d.parts.iter_mut() {
                if matches!(p, Part::Text { field, text, .. } if field == "tag" && !text.trim().is_empty() && *text != shown) {
                    put_part_text(p, &shown);
                    changed = true;
                }
            }
            if changed {
                refresh_outline(d);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULE: TagRule = TagRule { prefix: true, upper: true };

    #[test]
    fn a_typed_tag_splits_into_plant_place_and_tag() {
        assert_eq!(parse_tag(" =l01 +tz05 -k1 ", RULE), (Some("L01".into()), Some("TZ05".into()), "K1".into()));
        assert_eq!(parse_tag("K3", RULE), (None, None, "K3".into()));
        assert_eq!(parse_tag("+Dach", TagRule { prefix: true, upper: false }), (None, Some("Dach".into()), String::new()));
        assert_eq!(parse_tag("", RULE), (None, None, String::new()));
    }

    #[test]
    fn a_tag_shows_plant_and_place_only_where_the_sheet_has_others() {
        assert_eq!(shown_tag(RULE, "K1", "L01", "TZ01", "L01", "TZ01"), "-K1");
        assert_eq!(shown_tag(RULE, "K1", "L02", "TZ01", "L01", "TZ01"), "=L02\n-K1");
        assert_eq!(shown_tag(RULE, "K1", "L01", "SCHR", "L01", "TZ01"), "+SCHR\n-K1");
        // a device without tag shows its place whatever the sheet's is
        assert_eq!(shown_tag(RULE, "", "L01", "TZ01", "L01", "TZ01"), "+TZ01");
        assert_eq!(shown_tag(TagRule { prefix: false, upper: true }, "K1", "", "", "L01", "TZ01"), "K1");
    }

    #[test]
    fn a_justified_text_without_a_box_keeps_the_edge_it_is_justified_on() {
        let item = |align, text: &str| Item::DeviceText {
            id: 1,
            field: "text".into(),
            text: text.into(),
            at: Some([100.0, 10.0]),
            look: file::TextLook { align: Some(align), ..super::super::text_look(10.0) },
            area: None,
            placement: None,
            user_lock: false,
        };
        let corner = |i: &Item| match i {
            Item::DeviceText { at, area, .. } => (at.unwrap(), *area),
            _ => unreachable!(),
        };
        let gap = kxmodel::fitted_width("abcdef", 10.0) - kxmodel::fitted_width("ab", 10.0);
        let mut left = item(file::Align::Left, "abcdef");
        put_free_text(&mut left, "ab");
        assert_eq!(corner(&left), ([100.0, 10.0], None));
        let mut right = item(file::Align::Right, "abcdef");
        put_free_text(&mut right, "ab");
        assert_eq!(corner(&right), ([100.0 + gap, 10.0], None));
        let mut centre = item(file::Align::Center, "abcdef");
        put_free_text(&mut centre, "ab");
        assert_eq!(corner(&centre), ([100.0 + gap / 2.0, 10.0], None));
    }

    #[test]
    fn a_text_box_keeps_the_edge_it_is_justified_on() {
        let old = [100.0, 10.0, 160.0, 22.0];
        let w = kxmodel::fitted_width("ab", 12.0);
        assert_eq!(refit(old, 12.0, None, "ab"), [100.0, 10.0, 100.0 + w, 22.0]);
        assert_eq!(refit(old, 12.0, Some(file::Align::Right), "ab"), [160.0 - w, 10.0, 160.0, 22.0]);
        let c = refit(old, 12.0, Some(file::Align::Center), "ab");
        assert_eq!((c[0] + c[2]) / 2.0, 130.0);
    }
}
