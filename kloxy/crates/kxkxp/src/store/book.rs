//! The book of a kloxy schematic: sheets added from a form, copied and deleted, and the data fields of the forms that
//! follow from the book. As in EWF a new sheet takes plant and place of the sheet before it, a copy places its devices
//! anew, and deleting a sheet takes its devices out of the register and the links to them with it.

use super::{
    location_at, refused,
    text::{device_for, device_of_placement},
    unlink, Project, Register,
};
use crate::file::{FormKind, FormRec, Item, Part, SheetEntry, SheetFile};
use crate::map;
use kxmodel::draw::Prim;
use kxmodel::edit::{Book, EditError, FormDef, HeadData, RegisterEdit, SheetEdit, SheetInfo, Store};
use kxmodel::form::{self, BookFacts, SheetFacts};
use kxmodel::words::{swap_page_prefix, swap_words};
use kxmodel::{Field, SheetId};
use std::collections::{HashMap, HashSet};

/// A sheet made from a form, and the drawing of its form as the project keeps it (its form parts point into it).
#[derive(Clone, Debug, PartialEq)]
pub struct MadeSheet {
    pub sheet: SheetFile,
    pub form: FormRec,
}

/// Reads forms for new sheets and draws them; the layer that knows their format plugs it into the store.
pub trait FormReader: Send + Sync {
    /// Sheet `id` numbered `number` made from `form` on `day` (`yyyy-mm-dd`): its head and elements as the form has
    /// them, without the devices of the form.
    fn sheet(&self, form: &FormDef, id: u32, number: i64, day: &str) -> Result<MadeSheet, EditError>;
    /// The primitives of every part of the kept form `form`, by position; the field at position `k` shows `texts[k]` and
    /// the logo places show `logo`.
    fn drawing(&self, form: &FormDef, texts: &[(usize, String)], logo: Option<&crate::file::LogoRec>) -> Vec<Vec<Prim>>;
}

pub(super) fn read_error(e: crate::io::ReadError) -> EditError {
    EditError::Refused(e.to_string())
}

/// The key of a data field.
fn field_key(i: &Item) -> Option<&str> {
    match i {
        Item::Form { form: FormKind::Field(k), .. } => Some(k.trim()),
        _ => None,
    }
}

/// The text of the field `key` on `f`, if the sheet has one.
fn field_on<'a>(f: &'a SheetFile, key: &str) -> Option<&'a str> {
    f.items.iter().find(|i| field_key(i) == Some(key)).and_then(|i| match i {
        Item::Form { text, .. } => text.as_deref(),
        _ => None,
    })
}

/// The facts of a sheet; a sheet written before the head kept title, index and created date has the first two
/// estimated from its fields.
fn sheet_facts(f: &SheetFile, number: i64) -> SheetFacts {
    let h = &f.head;
    let old = h.title.is_empty() && h.index.is_empty() && h.created.is_empty();
    let or_field = |own: &str, key: &str| if old { field_on(f, key).unwrap_or_default().to_string() } else { own.to_string() };
    SheetFacts { number, title: or_field(&h.title, "Pge_tit_0"), plant: h.plant.clone(), place: h.place.clone(), index: or_field(&h.index, "Pge_idx"), created: h.created.clone() }
}

impl Project {
    /// Plugs in the reader of the forms for new sheets.
    pub fn set_forms(&mut self, forms: Option<std::sync::Arc<dyn FormReader>>) {
        self.forms = forms;
    }

    /// Fills the data fields of the sheets from the book, of every sheet or only of `only`; only fields whose text
    /// differs change; gives how many did. The sheets are read.
    pub(super) fn refresh_fields(&mut self, only: Option<u32>) -> Result<usize, EditError> {
        let project = &self.folder.data.project;
        let book = BookFacts { numbers: project.sheets.iter().map(|s| s.number).collect(), project: project.texts.clone(), data: self.field_data.clone() };
        // a project written before it kept its texts keeps the texts its fields show
        let no_texts = book.project.iter().all(String::is_empty);
        let entries: Vec<SheetEntry> = project.sheets.iter().filter(|s| only.is_none_or(|o| o == s.id)).cloned().collect();
        let mut changed = 0;
        for e in entries {
            let f = self.folder.sheet(e.id).map_err(read_error)?;
            let facts = sheet_facts(f, e.number);
            let header = map::header(&f.head.header);
            for item in f.items.iter_mut() {
                let Item::Form { form: FormKind::Field(key), text, outline, .. } = item else { continue };
                let key = key.trim();
                let want = match key {
                    "Pge_path" => match outline {
                        Some(o) => form::path_text(e.number, &header, (o[0] + o[2]) / 2.0),
                        None => continue,
                    },
                    // a sheet without its created date keeps the date its fields show
                    k if k.starts_with("Pge_cre_") && facts.created.is_empty() => continue,
                    k if k.starts_with("Pro_") && no_texts => continue,
                    k => match form::field_text(k, &facts, &book) {
                        Some(t) => t,
                        None => continue,
                    },
                };
                // an empty field has no text, as in EWF
                if text.as_deref().unwrap_or_default() != want {
                    *text = (!want.is_empty()).then_some(want);
                    changed += 1;
                }
            }
        }
        self.forget_all();
        Ok(changed)
    }

    /// Refuses a number that is taken or out of range; then reads every sheet, as the fields of all of them follow.
    fn free_number(&mut self, number: i64) -> Result<(), EditError> {
        if self.folder.data.project.sheets.iter().any(|s| s.number == number) {
            return Err(EditError::Refused(format!("Blatt {number} existiert bereits")));
        }
        if !(1..=9999).contains(&number) {
            return Err(EditError::Refused("Blattnummer 1…9999".into()));
        }
        self.load_all().map_err(read_error)
    }

    /// Plant and place of a new sheet `number`: those of the sheet before it (or of the first sheet).
    fn plant_before(&mut self, number: i64) -> Result<(String, String), EditError> {
        let sheets = &self.folder.data.project.sheets;
        let before = sheets.iter().filter(|s| s.number < number).max_by_key(|s| s.number).or(sheets.first()).map(|s| (s.id, s.number));
        Ok(match before {
            Some((id, n)) => {
                let facts = sheet_facts(self.folder.sheet(id).map_err(read_error)?, n);
                (facts.plant, facts.place)
            }
            None => Default::default(),
        })
    }

    /// Puts the new sheet `f` into the book at its number and fills the fields of every sheet.
    pub(super) fn insert_sheet(&mut self, f: SheetFile) -> Result<SheetId, EditError> {
        let (id, number) = (f.head.id, f.head.number);
        let p = &mut self.folder.data.project;
        p.next_sheet = p.next_sheet.max(id + 1);
        let at = p.sheets.iter().position(|s| s.number > number).unwrap_or(p.sheets.len());
        p.sheets.insert(at, SheetEntry { id, number });
        self.folder.put_sheet(f);
        self.refresh_fields(None)?;
        Ok(SheetId::from_u32(id))
    }

    fn add_sheet(&mut self, number: i64, title: &str, form: &FormDef) -> Result<SheetId, EditError> {
        let reader = self.forms.clone().ok_or_else(|| refused("Blätter aus einem Formular anlegen"))?;
        self.free_number(number)?;
        let (plant, place) = self.plant_before(number)?;
        let day = form::today();
        let id = self.folder.data.project.next_sheet;
        let MadeSheet { sheet: mut f, form: kept } = reader.sheet(form, id, number, &day)?;
        f.head.form = Some(kept.keep(&mut self.folder.data.forms));
        f.head.title = title.to_string();
        f.head.index = "-".into();
        f.head.created = day;
        f.head.plant = plant;
        f.head.place = place;
        self.insert_sheet(f)
    }

    fn copy_sheet(&mut self, sheet: SheetId, number: i64, title: &str, swaps: &[(String, String)], along: &[(i64, i64)]) -> Result<SheetId, EditError> {
        let src = sheet.as_u32();
        let from = self.folder.data.project.sheets.iter().find(|s| s.id == src).ok_or(EditError::NoSheet(sheet))?.number;
        self.free_number(number)?;
        let (plant, place) = self.plant_before(number)?;
        let mut f = self.folder.sheet(src).map_err(read_error)?.clone();
        let id = self.folder.data.project.next_sheet;
        let h = &mut f.head;
        (h.id, h.number, h.header.number) = (id, number, number.to_string());
        (h.title, h.index, h.created, h.plant, h.place) = (title.to_string(), "-".into(), form::today(), plant, place);
        // the sheet itself and the ones copied along; longer numbers first (13 is not found in 132)
        let mut prefixes: Vec<(String, String)> = vec![(from.to_string(), number.to_string())];
        prefixes.extend(along.iter().filter(|(o, _)| *o != from).map(|(o, n)| (o.to_string(), n.to_string())));
        prefixes.sort_by_key(|(o, _)| std::cmp::Reverse(o.len()));
        for item in f.items.iter_mut() {
            swap_item(item, swaps, &prefixes);
        }
        // as in EWF the devices are pasted onto the copy: they come after everything else in the drawing order
        let (devices, rest): (Vec<Item>, Vec<Item>) = std::mem::take(&mut f.items).into_iter().partition(|i| matches!(i, Item::Device(d) if !d.locked));
        let moved: HashSet<u32> = devices.iter().flat_map(|i| if let Item::Device(d) = i { d.parts.iter().map(Part::id).collect() } else { vec![] }).collect();
        let (pasted, kept): (Vec<u32>, Vec<u32>) = f.head.order.iter().partition(|id| moved.contains(id));
        f.head.order = kept.into_iter().chain(pasted).collect();
        f.items = rest.into_iter().chain(devices).collect();
        self.place_copies(&mut f, swaps);
        self.insert_sheet(f)
    }

    /// The devices of the copy `f` get new placements, in the order of the old ones. A device's tag is resolved in the
    /// project as when it is typed; a part without its own tag follows its main symbol when that was copied along, else
    /// it keeps its device. Links go only to placements copied along; partners and contact slots do not come along.
    fn place_copies(&mut self, f: &mut SheetFile, swaps: &[(String, String)]) {
        let data = &mut self.folder.data;
        let tags: HashMap<i64, String> = f
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Device(d) if !d.locked => Some((d.placement?, d.parts.iter().find_map(|p| if let Part::Text { field, text, .. } = p { (field == "tag").then(|| text.clone()) } else { None })?)),
                _ => None,
            })
            .filter(|(_, t)| !t.trim().is_empty())
            .collect();
        let mut olds: Vec<i64> = f.items.iter().filter_map(|i| if let Item::Device(d) = i { d.placement.filter(|_| !d.locked) } else { None }).collect();
        olds.sort();
        olds.dedup();
        let next = data.placements.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        let map: HashMap<i64, i64> = olds.iter().enumerate().map(|(k, o)| (*o, next + k as i64)).collect();
        let mut reg = Register {
            placements: std::mem::take(&mut data.placements),
            devices: std::mem::take(&mut data.devices),
            cables: std::mem::take(&mut data.cables),
            symbols: Vec::new(),
            next_device: data.project.next_device,
            next_placement: data.project.next_placement,
            rule: data.project.tag_rule,
            mirror: false,
            renamed: Vec::new(),
            reassign: Vec::new(),
            channels: Vec::new(),
        };
        let (plant, place) = (f.head.plant.clone(), f.head.place.clone());
        let ascii: Vec<(String, String)> = swaps.iter().filter(|(a, b)| a.is_ascii() && b.is_ascii()).cloned().collect();
        let mut device_of: HashMap<i64, i64> = HashMap::new();
        let mut copies = Vec::new();
        for old in &olds {
            let Some(rec) = reg.placements.iter().find(|p| p.id == *old) else { continue };
            let mut rec = rec.clone();
            if let Some(t) = tags.get(old) {
                let d = device_for(&mut reg, t.trim_start_matches(['-', '=', '+']), &plant, &place, rec.class);
                device_of.insert(*old, d);
            }
            rec.id = map[old];
            copies.push((*old, rec));
        }
        for (old, rec) in copies.iter_mut() {
            let master = rec.master.and_then(|m| map.get(&m).copied());
            let owner = match device_of.get(old) {
                Some(d) => Some(*d),
                // a part without its own tag follows its main symbol copied along
                None => match rec.master.and_then(|m| device_of.get(&m)) {
                    Some(d) => Some(*d),
                    None => super::owner(rec).filter(|d| reg.has_tag_rec(*d)),
                },
            };
            super::set_owner(rec, owner);
            rec.master = master;
            rec.partner = None;
            rec.slots.clear();
            rec.sheet = f.head.id;
            for t in rec.texts.iter_mut().filter(|t| t.number <= 5) {
                t.text = swap_words(&t.text, &ascii);
            }
        }
        let (number, header) = (f.head.number, f.head.header.clone());
        for item in f.items.iter_mut() {
            let Item::Device(d) = item else { continue };
            if d.locked {
                continue;
            }
            let Some(new) = d.placement.and_then(|p| map.get(&p).copied()) else { continue };
            d.placement = Some(new);
            d.master = None;
            let at = location_at(number, &header, d.at[0]);
            if let Some((_, rec)) = copies.iter_mut().find(|(_, r)| r.id == new) {
                rec.location = at;
            }
        }
        reg.placements.extend(copies.into_iter().map(|(_, r)| r));
        reg.placements.sort_by_key(|p| p.id);
        data.placements = reg.placements;
        data.devices = reg.devices;
        data.cables = reg.cables;
        data.project.next_device = reg.next_device;
        data.project.next_placement = data.project.next_placement.max(next + olds.len() as i64);
    }

    fn delete_sheet(&mut self, sheet: SheetId) -> Result<(), EditError> {
        let id = sheet.as_u32();
        if !self.folder.data.project.sheets.iter().any(|s| s.id == id) {
            return Err(EditError::NoSheet(sheet));
        }
        self.load_all().map_err(read_error)?;
        let on_sheet = |f: &SheetFile| f.items.iter().filter_map(|i| if let Item::Device(d) = i { d.placement } else { None }).collect::<Vec<i64>>();
        let mut gone: HashSet<i64> = self.folder.data.placements.iter().filter(|p| p.sheet == id).map(|p| p.id).collect();
        gone.extend(self.folder.loaded(id).map(on_sheet).unwrap_or_default());
        // parts on other sheets whose main symbol goes lose the link and their reference text
        let location = map::field_rec(&Field::Location);
        let others: Vec<u32> = self.folder.data.project.sheets.iter().map(|s| s.id).filter(|s| *s != id).collect();
        for other in others {
            let f = self.folder.sheet(other).map_err(read_error)?;
            for item in f.items.iter_mut() {
                let Item::Device(d) = item else { continue };
                if !d.master.is_some_and(|m| gone.contains(&m)) {
                    continue;
                }
                d.master = None;
                for part in d.parts.iter_mut() {
                    if let Part::Text { field, text, .. } = part {
                        if *field == location {
                            text.clear();
                        }
                    }
                }
            }
        }
        let data = &mut self.folder.data;
        data.placements.retain(|p| !gone.contains(&p.id));
        unlink(&mut data.placements, &gone);
        data.project.sheets.retain(|s| s.id != id);
        // a list that was written on the sheet no longer has it
        data.project.tables.values_mut().for_each(|ids| ids.retain(|t| *t != id));
        data.project.tables.retain(|_, ids| !ids.is_empty());
        self.folder.drop_sheet(id);
        self.refresh_fields(None).map(|_| ())
    }

    /// Gives `sheet` the number `number`: the book keeps its order by number, the locations of the placements on the sheet
    /// and every text that shows a number follow.
    fn renumber_sheet(&mut self, sheet: SheetId, number: i64) -> Result<(), EditError> {
        let id = sheet.as_u32();
        let old = self.folder.data.project.sheets.iter().find(|s| s.id == id).ok_or(EditError::NoSheet(sheet))?.number;
        if old == number {
            return Ok(());
        }
        self.free_number(number)?;
        let p = &mut self.folder.data.project;
        p.sheets.retain(|s| s.id != id);
        let at = p.sheets.iter().position(|s| s.number > number).unwrap_or(p.sheets.len());
        p.sheets.insert(at, SheetEntry { id, number });
        let f = self.folder.sheet(id).map_err(read_error)?;
        (f.head.number, f.head.header.number) = (number, number.to_string());
        let moved: Vec<(i64, String)> = f
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Device(d) if !d.locked => Some((d.placement?, location_at(number, &f.head.header, d.at[0]))),
                _ => None,
            })
            .collect();
        for (pid, at) in moved {
            if let Some(rec) = self.folder.data.placements.iter_mut().find(|r| r.id == pid) {
                rec.location = at;
            }
        }
        self.refresh_texts().map(|_| ())
    }

    /// Draws sheet `sheet` on `form`: its form parts give way to those of the form, which lie at the bottom of the
    /// drawing; paper, frame and paths come from the form, the zero point stays the sheet's. The devices take the place
    /// of the path they lie in.
    fn set_form(&mut self, sheet: SheetId, form: &FormDef) -> Result<(), EditError> {
        let reader = self.forms.clone().ok_or_else(|| refused("Formulare wechseln"))?;
        let id = sheet.as_u32();
        let number = self.folder.data.project.sheets.iter().find(|s| s.id == id).ok_or(EditError::NoSheet(sheet))?.number;
        self.load_all().map_err(read_error)?;
        let MadeSheet { sheet: made, form: kept } = reader.sheet(form, id, number, &form::today())?;
        let name = kept.keep(&mut self.folder.data.forms);
        let f = self.folder.sheet(id).map_err(read_error)?;
        let old: HashSet<u32> = f.items.iter().filter(|i| matches!(i, Item::Form { .. })).map(Item::id).collect();
        f.items.retain(|i| !matches!(i, Item::Form { .. }));
        f.head.order.retain(|i| !old.contains(i));
        let mut ids = Vec::new();
        for mut item in made.items.into_iter().filter(|i| matches!(i, Item::Form { .. })) {
            let nid = f.head.next_id;
            f.head.next_id += 1;
            super::clip::set_id(&mut item, nid);
            ids.push(nid);
            f.items.push(item);
        }
        f.head.order = ids.into_iter().chain(std::mem::take(&mut f.head.order)).collect();
        let zero = f.head.header.zero;
        let h = &mut f.head.header;
        (h.format, h.paper, h.frame, h.paths) = (made.head.header.format, made.head.header.paper, made.head.header.frame, made.head.header.paths);
        h.zero = zero;
        f.head.form = Some(name);
        let moved: Vec<(i64, String)> = f
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Device(d) if !d.locked => Some((d.placement?, location_at(number, &f.head.header, d.at[0]))),
                _ => None,
            })
            .collect();
        for (pid, at) in moved {
            if let Some(rec) = self.folder.data.placements.iter_mut().find(|r| r.id == pid) {
                rec.location = at;
            }
        }
        self.refresh_fields(None)?;
        self.refresh_texts().map(|_| ())
    }

    fn set_head(&mut self, sheet: SheetId, head: &HeadData) -> Result<(), EditError> {
        let id = sheet.as_u32();
        if !self.folder.data.project.sheets.iter().any(|s| s.id == id) {
            return Err(EditError::NoSheet(sheet));
        }
        let h = &mut self.folder.sheet(id).map_err(read_error)?.head;
        // as in EWF: an index emptied is written as the index before the first revision
        let index = if head.index.is_empty() && h.index != head.index { "-".to_string() } else { head.index.clone() };
        let (title, plant, place) = (head.title.clone(), head.plant.clone(), head.place.clone());
        let created = if head.created.is_empty() { h.created.clone() } else { head.created.clone() };
        if (&h.title, &h.plant, &h.place, &h.index, &h.created) == (&title, &plant, &place, &index, &created) {
            return Ok(());
        }
        (h.title, h.plant, h.place, h.index, h.created) = (title, plant, place, index, created);
        self.refresh_fields(Some(id)).map(|_| ())
    }

    /// Sets plant and place of `sheets` and of every device that has a placement on one of them. A part left `None`
    /// stays; an empty one is removed.
    fn set_place(&mut self, sheets: &[SheetId], plant: Option<&str>, place: Option<&str>) -> Result<(), EditError> {
        let ids: HashSet<u32> = sheets.iter().map(|s| s.as_u32()).collect();
        if let Some(missing) = sheets.iter().find(|s| !self.folder.data.project.sheets.iter().any(|e| e.id == s.as_u32())) {
            return Err(EditError::NoSheet(*missing));
        }
        for id in &ids {
            let h = &mut self.folder.sheet(*id).map_err(read_error)?.head;
            if let Some(p) = plant {
                h.plant = p.to_string();
            }
            if let Some(p) = place {
                h.place = p.to_string();
            }
        }
        let data = &mut self.folder.data;
        let devices: HashSet<i64> = data.placements.iter().filter(|p| ids.contains(&p.sheet)).filter_map(|p| device_of_placement(&data.placements, p.id)).collect();
        let tagged = data.devices.iter_mut().filter(|d| devices.contains(&d.id)).map(|d| (&mut d.plant, &mut d.place));
        for (d_plant, d_place) in tagged.chain(data.cables.iter_mut().filter(|c| devices.contains(&c.id)).map(|c| (&mut c.plant, &mut c.place))) {
            if let Some(p) = plant {
                *d_plant = p.to_string();
            }
            if let Some(p) = place {
                *d_place = p.to_string();
            }
        }
        self.refresh_fields(None).map(|_| ())
    }
}

/// Replaces the words of `swaps` in every text of `item`; a tag that starts with the number of a sheet copied (the
/// first of `prefixes` that does) takes the new one.
fn swap_item(item: &mut Item, swaps: &[(String, String)], prefixes: &[(String, String)]) {
    let swap = |t: &mut String| *t = swap_words(t, swaps);
    match item {
        Item::Text { text, .. } | Item::DeviceText { text, .. } => swap(text),
        Item::Form { text: Some(t), .. } => swap(t),
        Item::Device(d) => {
            for p in d.parts.iter_mut() {
                match p {
                    Part::Text { field, text, .. } => {
                        swap(text);
                        if field == "tag" {
                            if let Some(t) = prefixes.iter().map(|(a, b)| swap_page_prefix(text, a, b)).find(|t| t != text) {
                                *text = t;
                            }
                        }
                    }
                    Part::Pin { label: Some(l), .. } | Part::Port { label: Some(l), .. } => swap(&mut l.text),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

impl Book for Project {
    fn devices(&self) -> std::sync::Arc<kxmodel::Devices> {
        std::sync::Arc::new(crate::model::devices(&self.folder.data))
    }

    fn sheets(&self) -> Vec<SheetInfo> {
        let title = |e: &SheetEntry| match self.folder.loaded(e.id) {
            Some(f) => sheet_facts(f, e.number).title,
            None => self.folder.stored(e.id).map(|f| sheet_facts(&f, e.number).title).unwrap_or_default(),
        };
        self.folder.data.project.sheets.iter().map(|e| SheetInfo { number: e.number, title: title(e) }).collect()
    }

    fn open_sheet(&mut self, number: i64) -> Option<SheetId> {
        let id = self.folder.data.project.sheets.iter().find(|s| s.number == number)?.id;
        self.folder.read(id).ok()?;
        Some(SheetId::from_u32(id))
    }

    fn break_points(&self) -> Vec<kxmodel::breaks::BreakPoint> {
        self.break_points_now()
    }

    fn cabinets(&mut self) -> kxmodel::Cabinets {
        self.cabinets_now()
    }

    fn apply_cabinet(&mut self, edit: &kxmodel::CabinetEdit) -> Result<(), EditError> {
        self.apply_cabinet_edit(edit)
    }

    fn sheet_of(&self, number: i64) -> Option<SheetId> {
        self.sheet_numbered(number)
    }

    fn is_principle(&self, number: i64) -> bool {
        self.sheet_numbered(number).and_then(|id| Store::sheet(self, id)).is_some_and(|m| m.kind.value == kxmodel::SheetKind::Principle)
    }

    fn tag_of(&self, sym: kxmodel::PlacementId, page: i64) -> String {
        let devs = Book::devices(self);
        let shown = devs.tagged_of(sym).filter(|_| devs.placement(sym).is_some_and(|p| p.device.is_some() || p.cable.is_some())).map(|d| {
            let head = |n: i64| self.sheet_numbered(n).and_then(|id| Book::head(self, id)).map(|h| (h.plant, h.place)).unwrap_or_default();
            let tag_text = |t: &str| format!("-{t}");
            kxmodel::links::shown_tag(d, page, &kxmodel::links::LabelRules { head: &head, tag_text: &tag_text })
        });
        match shown {
            Some(t) if !t.is_empty() => t,
            _ => format!("Sym {}", sym.as_i64()),
        }
    }

    fn head(&self, sheet: SheetId) -> Option<HeadData> {
        let e = self.folder.data.project.sheets.iter().find(|s| s.id == sheet.as_u32())?;
        let facts = match self.folder.loaded(e.id) {
            Some(f) => sheet_facts(f, e.number),
            None => sheet_facts(&self.folder.stored(e.id)?, e.number),
        };
        Some(HeadData { title: facts.title, plant: facts.plant, place: facts.place, index: facts.index, created: facts.created })
    }

    fn form_definition(&mut self, sheet: SheetId) -> Option<std::sync::Arc<FormDef>> {
        let id = self.folder.data.project.sheets.iter().find(|s| s.id == sheet.as_u32())?.id;
        let name = match self.folder.loaded(id) {
            Some(f) => f.head.form.clone(),
            None => self.folder.stored(id)?.head.form,
        };
        let forms = &self.folder.data.forms;
        let own = name.and_then(|n| forms.iter().find(|f| f.name == n)).and_then(|f| f.definition());
        own.or_else(|| forms.iter().find_map(|f| f.definition())).map(std::sync::Arc::new)
    }

    fn form(&self, sheet: SheetId) -> Option<kxmodel::form::layout::Form> {
        let m = Store::sheet(self, sheet)?;
        let name = self.form_name(sheet).unwrap_or_else(|| m.header.format.clone());
        let areas = self.folder.data.forms.iter().find(|f| f.name == name).map(|f| f.list_areas.as_slice()).unwrap_or_default();
        Some(kxmodel::form::layout::Form::of(&name, &m).with_list_areas(areas))
    }

    fn apply_sheet(&mut self, edit: &SheetEdit) -> Result<Option<SheetId>, EditError> {
        match edit {
            SheetEdit::Add { number, title, form } => self.add_sheet(*number, title, form).map(Some),
            SheetEdit::Delete { sheet } => self.delete_sheet(*sheet).map(|_| None),
            SheetEdit::SetHead { sheet, head } => self.set_head(*sheet, head).map(|_| None),
            SheetEdit::SetPlace { sheets, plant, place } => self.set_place(sheets, plant.as_deref(), place.as_deref()).map(|_| None),
            SheetEdit::Copy { sheet, number, title, swaps, along } => self.copy_sheet(*sheet, *number, title, swaps, along).map(Some),
            SheetEdit::Renumber { sheet, number } => self.renumber_sheet(*sheet, *number).map(|_| None),
            SheetEdit::SetForm { sheet, form } => self.set_form(*sheet, form).map(|_| None),
            SheetEdit::LinkBreaks => self.link_breaks().map(|_| None),
        }
    }

    fn apply_register(&mut self, edit: &RegisterEdit) -> Result<Option<kxmodel::CableId>, EditError> {
        self.apply_cable(edit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::{Header, Known, Origin, SheetHead, SheetKind};

    fn sheet(title: &str, index: &str, created: &str, fields: &[(&str, &str)]) -> SheetFile {
        let items: Vec<Item> =
            fields.iter().enumerate().map(|(i, (k, t))| Item::Form { id: i as u32 + 1, form: FormKind::Field((*k).into()), part: None, text: Some((*t).into()), outline: None, look: None }).collect();
        let header = Header { number: "7".into(), format: "A3".into(), paper: [0.0; 4], frame: [0.0; 4], paths: [0.0; 4], zero: [0.0, 0.0], grid_pt: 10.0 };
        let head = SheetHead {
            id: 1,
            number: 7,
            next_id: items.len() as u32 + 1,
            header,
            kind: Known { value: SheetKind::Electrical, origin: Origin::Rule },
            terminal_line_pt: None,
            bands: None,
            wire_origin: Origin::Rule,
            plant: "H1".into(),
            place: String::new(),
            title: title.into(),
            index: index.into(),
            created: created.into(),
            form: None,
            order: items.iter().map(Item::id).collect(),
        };
        SheetFile { head, items }
    }

    #[test]
    fn a_sheet_written_before_its_head_kept_the_facts_has_title_and_index_from_its_fields() {
        let fields = [("Pge_tit_0", "Einspeisung"), ("Pge_idx", "a"), ("Pge_anl", "=X9")];
        let old = sheet_facts(&sheet("", "", "", &fields), 7);
        assert_eq!((old.title.as_str(), old.index.as_str()), ("Einspeisung", "a"));
        assert_eq!(old.plant, "H1", "plant and place come from the head only");
        let new = sheet_facts(&sheet("", "-", "2026-12-10", &fields), 7);
        assert_eq!((new.title.as_str(), new.index.as_str(), new.created.as_str()), ("", "-", "2026-12-10"), "a head with facts is taken as it is");
    }
}
