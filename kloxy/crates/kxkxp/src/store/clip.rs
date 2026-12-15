//! Copying elements of a sheet and pasting them on a sheet of the same project, as EWF does: a device comes whole with
//! its placement in the register, links stay only between what was copied together, the copy of a device keeps its tag
//! (or gets the next free one) and pasted terminals count on after the last of their strip.

use super::text::{put_part_text, refresh_outline, shown_tag};
use super::{ids_of, location, locked, place, shift_item, EditError, Index, Project, Register};
use crate::file::{self, Item, Part, PlacementRec};
use kxmodel::placing::{next_tag_number, split_tag};
use kxmodel::{ElementId, SheetId, P};
use std::collections::{BTreeSet, HashMap, HashSet};

/// What was copied: the elements whole in drawing order, the register records of their placements, the definitions of
/// their symbols, and the box around all of them.
#[derive(Clone, Debug)]
pub struct Clip {
    items: Vec<Item>,
    placements: Vec<PlacementRec>,
    symbols: Vec<file::SymbolRec>,
    /// x0, y0, x1, y1
    pub bbox: [f64; 4],
}

impl Clip {
    /// How many elements it holds.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// What pasting did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pasted {
    /// the new elements in drawing order
    pub new: Vec<ElementId>,
    /// devices that got a new tag
    pub retagged: usize,
    /// terminals that got the next number of their strip
    pub numbered: usize,
}

impl Project {
    /// The elements `ids` of sheet `sheet`, a device whole; `None` when the sheet is not read or nothing is left to copy
    /// (the form stays).
    pub fn copy(&self, sheet: SheetId, ids: &[ElementId]) -> Option<Clip> {
        let f = self.folder.loaded(sheet.as_u32())?;
        let model = super::Store::sheet(self, sheet)?;
        let index = Index::of(f);
        let at: HashMap<u32, usize> = f.head.order.iter().enumerate().map(|(k, id)| (*id, k)).collect();
        let first = |i: &Item| ids_of(i).iter().filter_map(|id| at.get(id)).min().copied().unwrap_or(usize::MAX);
        let picked: BTreeSet<usize> = ids.iter().filter_map(|i| index.at.get(&i.as_u32()).map(|x| x.0)).collect();
        let mut items: Vec<&Item> = picked.into_iter().map(|k| &f.items[k]).filter(|i| !locked(i) && !matches!(i, Item::Form { .. } | Item::Table { .. } | Item::Other { .. })).collect();
        items.sort_by_key(|i| first(i));
        if items.is_empty() {
            return None;
        }
        let mut bbox = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for r in items.iter().flat_map(|i| ids_of(i)).filter_map(|id| model.extent(ElementId::from_u32(id))) {
            bbox = [bbox[0].min(r[0]), bbox[1].min(r[1]), bbox[2].max(r[2]), bbox[3].max(r[3])];
        }
        let data = &self.folder.data;
        let devices_of: Vec<&file::Device> = items.iter().filter_map(|i| if let Item::Device(d) = i { Some(d) } else { None }).collect();
        let drawn: Vec<&str> = items.iter().filter_map(|i| i.symbol_name()).collect();
        let pids: HashSet<i64> = devices_of.iter().filter_map(|d| d.placement).collect();
        let placements: Vec<PlacementRec> = data.placements.iter().filter(|p| pids.contains(&p.id)).cloned().collect();
        let names: HashSet<&str> = drawn.into_iter().collect();
        Some(Clip { items: items.into_iter().cloned().collect(), placements, symbols: data.symbols.iter().filter(|s| names.contains(s.name.as_str())).cloned().collect(), bbox })
    }

    /// Pastes `clip` on sheet `sheet`, shifted by `by`. With `fresh_tags` a copied device that is still drawn elsewhere
    /// gets the next tag of its letters. One change: a refused paste leaves the project as it was.
    pub fn paste(&mut self, sheet: SheetId, clip: &Clip, by: P, fresh_tags: bool) -> Result<Pasted, EditError> {
        let id = sheet.as_u32();
        let (f, data) = self.folder.sheet_and_data(id).map_err(|_| EditError::NoSheet(sheet))?;
        let mut work = f.clone();
        let mut reg = Register::of(data);
        let from = work.head.next_id;
        let pmap = placement_ids(&reg, clip);
        for item in &clip.items {
            put_item(&mut work, item, by, &pmap);
        }
        let pasted: Vec<i64> = clip.placements.iter().filter_map(|p| pmap.get(&p.id).copied()).collect();
        let devices = devices_of(&work, &mut reg, clip, &pmap);
        for p in &clip.placements {
            let rec = placement(&work, p, &pmap, devices.get(&p.id).copied());
            reg.placements.push(rec);
        }
        reg.placements.sort_by_key(|p| p.id);
        reg.next_placement = reg.next_placement.max(pasted.iter().max().map_or(0, |m| m + 1));
        for s in &clip.symbols {
            if !reg.symbols.iter().any(|k| k.name == s.name) {
                reg.symbols.push(s.clone());
            }
        }
        reg.symbols.sort_by(|a, b| a.name.cmp(&b.name));
        let retagged = if fresh_tags { retag(&mut work, &mut reg, &pasted) } else { 0 };
        let numbered = number_terminals(&mut work, &mut reg, &pasted);
        let new = work.head.order.iter().filter(|i| **i >= from).map(|i| ElementId::from_u32(*i)).collect();
        let (f, data) = self.folder.sheet_and_data(id).map_err(|_| EditError::NoSheet(sheet))?;
        *f = work;
        reg.write(data);
        place::refresh_mirrors(&mut self.folder);
        self.forget_all();
        Ok(Pasted { new, retagged, numbered })
    }
}

/// New ids for the copied placements, counted on from the highest of the project, as EWF does.
fn placement_ids(reg: &Register, clip: &Clip) -> HashMap<i64, i64> {
    let mut next = reg.placements.iter().map(|p| p.id).max().unwrap_or(0) + 1;
    let mut olds: Vec<i64> = clip.placements.iter().map(|p| p.id).collect();
    olds.sort();
    olds.into_iter()
        .map(|o| {
            next += 1;
            (o, next - 1)
        })
        .collect()
}

/// Puts a copy of `item` on the sheet with new ids, shifted by `by`; links to placements only to those copied along.
fn put_item(f: &mut file::SheetFile, item: &Item, by: P, pmap: &HashMap<i64, i64>) {
    let remap = |p: &mut Option<i64>| *p = p.and_then(|x| pmap.get(&x).copied());
    let mut item = item.clone();
    shift_item(&mut item, by);
    match &mut item {
        Item::Device(d) => {
            let next = f.head.next_id;
            let mut moved = place::renumbered(d.clone(), next);
            remap(&mut moved.placement);
            remap(&mut moved.master);
            let parts: Vec<u32> = moved.parts.iter().map(Part::id).collect();
            f.head.next_id = parts.iter().chain([&moved.id]).max().map_or(next, |m| m + 1);
            f.head.order.extend(&parts);
            f.items.push(Item::Device(moved));
            return;
        }
        Item::Text { placement, .. } | Item::DeviceText { placement, .. } => remap(placement),
        _ => {}
    }
    let id = f.head.next_id;
    f.head.next_id += 1;
    set_id(&mut item, id);
    f.items.push(item);
    f.head.order.push(id);
}

pub(super) fn set_id(i: &mut Item, to: u32) {
    match i {
        Item::Wire { id, .. }
        | Item::Line { id, .. }
        | Item::Junction { id, .. }
        | Item::Text { id, .. }
        | Item::Shape { id, .. }
        | Item::Graphic { id, .. }
        | Item::DeviceText { id, .. }
        | Item::Form { id, .. }
        | Item::Table { id, .. }
        | Item::Other { id } => *id = to,
        Item::Device(d) => d.id = to,
    }
}

/// The device of every copied placement: that of the tag its copy shows, resolved in the project as when it is typed; a
/// part without its own tag follows its main symbol copied along, else it keeps its device.
fn devices_of(f: &file::SheetFile, reg: &mut Register, clip: &Clip, pmap: &HashMap<i64, i64>) -> HashMap<i64, i64> {
    let shown: HashMap<i64, String> = f
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Device(d) => Some((d.placement?, d.parts.iter().find_map(|p| if let Part::Text { field, text, .. } = p { (field == "tag").then(|| text.clone()) } else { None })?)),
            _ => None,
        })
        .filter(|(_, t)| !t.trim().is_empty())
        .collect();
    let (plant, place) = (f.head.plant.clone(), f.head.place.clone());
    let mut out = HashMap::new();
    for p in &clip.placements {
        if let Some(t) = pmap.get(&p.id).and_then(|n| shown.get(n)) {
            out.insert(p.id, super::text::device_for(reg, t.trim_start_matches(['-', '=', '+']), &plant, &place, p.class));
        }
    }
    for p in &clip.placements {
        if out.contains_key(&p.id) {
            continue;
        }
        let device = p.master.and_then(|m| out.get(&m).copied()).or_else(|| super::owner(p).filter(|d| reg.has_tag_rec(*d)));
        if let Some(d) = device {
            out.insert(p.id, d);
        }
    }
    out
}

/// The register record of a pasted placement: on this sheet at its new place, of `device` (a device or a cable), links
/// only to what was copied along.
fn placement(f: &file::SheetFile, p: &PlacementRec, pmap: &HashMap<i64, i64>, device: Option<i64>) -> PlacementRec {
    let new = pmap[&p.id];
    let keep = |x: Option<i64>| x.and_then(|x| pmap.get(&x).copied());
    let mut rec = p.clone();
    rec.id = new;
    rec.sheet = f.head.id;
    super::set_owner(&mut rec, device);
    rec.master = keep(p.master);
    rec.card = keep(p.card);
    rec.partner = None;
    for s in rec.slots.iter_mut() {
        s.placement = keep(s.placement);
    }
    if let Some(d) = f.items.iter().find_map(|i| if let Item::Device(d) = i { (d.placement == Some(new)).then_some(d) } else { None }) {
        rec.location = location(f, d.at[0]);
    }
    rec
}

/// Devices still drawn elsewhere get the next tag of their letters: every pasted placement of such a device moves to
/// the new one and shows its tag. Terminal strips, cables and PLC boxes keep theirs.
fn retag(f: &mut file::SheetFile, reg: &mut Register, pasted: &[i64]) -> usize {
    let families: HashMap<i64, String> = f.items.iter().filter_map(|i| if let Item::Device(d) = i { Some((d.placement?, d.family.clone())) } else { None }).collect();
    let mut by_device: std::collections::BTreeMap<i64, Vec<i64>> = std::collections::BTreeMap::new();
    for p in reg.placements.iter().filter(|p| pasted.contains(&p.id)) {
        if let Some(d) = p.device {
            by_device.entry(d).or_default().push(p.id);
        }
    }
    let keeps_tag = |fam: &str| ["Kle", "Kab", "Abb", "Com"].iter().any(|k| fam.contains(k));
    let mut count = 0;
    let (page_plant, page_place) = (f.head.plant.clone(), f.head.place.clone());
    for (old, views) in by_device {
        let main = views.iter().any(|v| reg.placements.iter().any(|p| p.id == *v && p.role == file::Role::Main) && families.get(v).is_some_and(|fam| !keeps_tag(fam)));
        let elsewhere = reg.placements.iter().any(|p| p.device == Some(old) && !pasted.contains(&p.id));
        let Some(rec) = reg.devices.iter().find(|d| d.id == old).cloned() else { continue };
        if !main || !elsewhere {
            continue;
        }
        let letters = split_tag(&rec.tag).0;
        let tag = format!("{letters}{}", next_tag_number(reg.tags(), &letters));
        let new = super::text::device_for(reg, &tag, &rec.plant, &rec.place, rec.class);
        let shown = shown_tag(reg.rule, &tag, &rec.plant, &rec.place, &page_plant, &page_place);
        for p in reg.placements.iter_mut().filter(|p| views.contains(&p.id)) {
            p.device = Some(new);
        }
        for d in f.items.iter_mut().filter_map(|i| if let Item::Device(d) = i { Some(d) } else { None }).filter(|d| d.placement.is_some_and(|p| views.contains(&p))) {
            for p in d.parts.iter_mut().filter(|p| matches!(p, Part::Text { field, text, .. } if field == "tag" && !text.trim().is_empty())) {
                put_part_text(p, &shown);
            }
            refresh_outline(d);
        }
        count += 1;
    }
    count
}

/// Pasted terminals, left to right and top to bottom, keep a number still free on their strip and else take the next
/// after the highest of the strip.
fn number_terminals(f: &mut file::SheetFile, reg: &mut Register, pasted: &[i64]) -> usize {
    let is_terminal = |p: &PlacementRec| p.class == file::Class::Terminal;
    let first_number = |p: &PlacementRec| p.pins.first().and_then(|n| n.trim().parse::<i64>().ok());
    let mut max: HashMap<i64, i64> = HashMap::new();
    for p in reg.placements.iter().filter(|p| is_terminal(p) && !pasted.contains(&p.id)) {
        if let Some(d) = p.device {
            let n = p.pins.iter().filter_map(|n| n.trim().parse::<i64>().ok()).max().unwrap_or(0);
            let m = max.entry(d).or_insert(0);
            *m = (*m).max(n);
        }
    }
    let at: HashMap<i64, P> = f.items.iter().filter_map(|i| if let Item::Device(d) = i { Some((d.placement?, d.at)) } else { None }).collect();
    let mut order: Vec<(i64, P)> = reg.placements.iter().filter(|p| is_terminal(p) && pasted.contains(&p.id)).filter_map(|p| Some((p.id, *at.get(&p.id)?))).collect();
    order.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]).then(b.1[1].total_cmp(&a.1[1])));
    let mut renamed: HashMap<i64, String> = HashMap::new();
    for (pid, _) in order {
        let Some(p) = reg.placements.iter_mut().find(|p| p.id == pid) else { continue };
        let (Some(d), Some(n)) = (p.device, first_number(p)) else { continue };
        let m = max.entry(d).or_insert(0);
        if n > *m {
            *m = n;
            continue;
        }
        *m += 1;
        p.pins[0] = m.to_string();
        renamed.insert(pid, m.to_string());
    }
    for d in f.items.iter_mut().filter_map(|i| if let Item::Device(d) = i { Some(d) } else { None }) {
        let Some(name) = d.placement.and_then(|p| renamed.get(&p)) else { continue };
        if let Some(p) = d.parts.iter_mut().find(|p| matches!(p, Part::Pin { label: Some(_), .. }) || matches!(p, Part::Text { field, .. } if field == "pin")) {
            put_part_text(p, name);
        }
        refresh_outline(d);
    }
    renamed.len()
}
