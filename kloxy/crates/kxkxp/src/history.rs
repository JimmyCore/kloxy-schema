//! Undo for a kloxy schematic: what changed between two states, by id. Per sheet only the items that are new, gone or
//! different, the order of the items and the drawing order; in the register only the devices, cables and placements
//! that are new, gone or different, and so the definitions of the symbols in use; in the book the sheets that came or went,
//! the list of sheets, the project texts, the path rule, the names of plants and places and the plant model. `revert` takes the change
//! back, `apply` brings it again. Both merge with what someone else did since, with the same rules as an EWF project:
//! only this change goes, what both changed stays as it is now and is counted, and ids never come back for something
//! new.

use crate::file::{
    AttributeRec, CableRec, DeviceRec, FormRec, GeneratedRec, Item, Levels, LogoRec, Part, PathTags, PlacementRec, ProjectHeader, ReceivedRec, SheetEntry, SheetFile, SheetHead, SymbolRec,
};
use crate::model;
use crate::store::Project;
use kxmodel::edit::{merge_order, History, Undo};
use kxmodel::form::layout::ListArea;
use kxmodel::op::{self, CableAct, Change};
use kxmodel::{Aggregate, Cabinets, DpMarks, ElementId, PlantModel, PlcRecord, PrincipleLabel, Sheet};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;

/// The attributes a project keeps besides its three texts.
type Attributes = Option<Vec<AttributeRec>>;

/// The values of the project's own settings, by key.
type Settings = BTreeMap<String, serde_json::Value>;

/// One setting of the project before and after a change (`None`: it had no value).
type SettingChange = (String, Option<serde_json::Value>, Option<serde_json::Value>);

/// The settings that differ between two states, by key.
fn setting_changes(before: &Settings, after: &Settings) -> Vec<SettingChange> {
    let keys: std::collections::BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    keys.into_iter().filter(|k| before.get(*k) != after.get(*k)).map(|k| (k.clone(), before.get(k).cloned(), after.get(k).cloned())).collect()
}

/// The list areas of the forms, by the name of the form.
type FormAreas = Vec<(String, Vec<ListArea>)>;

/// The sheets of the lists written as tables, by the key of the list.
type Tables = BTreeMap<String, Vec<u32>>;

fn form_areas(forms: &[FormRec]) -> FormAreas {
    forms.iter().filter(|f| !f.list_areas.is_empty()).map(|f| (f.name.clone(), f.list_areas.clone())).collect()
}

/// The forms with the list areas `areas` and no other.
fn put_form_areas(forms: &mut [FormRec], areas: &FormAreas) {
    for f in forms {
        f.list_areas = areas.iter().find(|(n, _)| *n == f.name).map(|(_, a)| a.clone()).unwrap_or_default();
    }
}

/// The state of a project at one moment: the book, the read sheets, the register and the symbols in use.
pub struct Mark {
    book: Vec<SheetEntry>,
    texts: [String; 3],
    /// the path rule with the devices whose tags it leaves
    rule: Option<PathTags>,
    levels: Levels,
    tag_profile: String,
    settings: Settings,
    header: Option<ProjectHeader>,
    attributes: Attributes,
    received: Option<ReceivedRec>,
    logo: Option<LogoRec>,
    plc: Option<PlcRecord>,
    generated: Option<GeneratedRec>,
    form_areas: FormAreas,
    tables: Tables,
    cabinets: Option<Cabinets>,
    /// the sheets read at the mark, shared with the project: a sheet still the same copy did not change since
    sheets: BTreeMap<u32, Arc<SheetFile>>,
    placements: Vec<PlacementRec>,
    devices: Vec<DeviceRec>,
    cables: Vec<CableRec>,
    symbols: Vec<SymbolRec>,
    plant: PlantModel,
    objects: String,
}

/// Keyed things before and after: their order, what is gone, new or different.
struct Keyed<K, T> {
    seq: (Vec<K>, Vec<K>),
    gone: Vec<T>,
    new: Vec<T>,
    changed: Vec<(T, T)>,
}

impl<K: Clone + Eq + Hash, T: Clone + PartialEq> Keyed<K, T> {
    fn between(a: &[T], b: &[T], key: impl Fn(&T) -> K) -> Self {
        // Most edits leave the whole register alone. An empty delta needs no
        // index and must not retain two copies of every unchanged key.
        if a == b {
            return Self { seq: Default::default(), gone: Vec::new(), new: Vec::new(), changed: Vec::new() };
        }
        let ia: HashMap<K, &T> = a.iter().map(|t| (key(t), t)).collect();
        let ib: HashMap<K, &T> = b.iter().map(|t| (key(t), t)).collect();
        let (ia, ib) = (&ia, &ib);
        Keyed {
            seq: (a.iter().map(&key).collect(), b.iter().map(&key).collect()),
            gone: a.iter().filter(|t| !ib.contains_key(&key(t))).cloned().collect(),
            new: b.iter().filter(|t| !ia.contains_key(&key(t))).cloned().collect(),
            changed: b.iter().filter_map(|t| ia.get(&key(t)).filter(|x| **x != t).map(|x| ((*x).clone(), t.clone()))).collect(),
        }
    }

    fn is_empty(&self) -> bool {
        self.gone.is_empty() && self.new.is_empty() && self.changed.is_empty() && self.seq.0 == self.seq.1
    }

    /// Takes `cur` from the state before to the state after (`back`: the other way), merged with what is there now.
    /// Gives the keys this change dropped and brought, and how many things both changed.
    fn run(&self, cur: &mut Vec<T>, key: impl Fn(&T) -> K, back: bool) -> (HashSet<K>, HashSet<K>, usize) {
        if self.is_empty() {
            return (HashSet::new(), HashSet::new(), 0);
        }
        let (from, to) = if back { (&self.seq.1, &self.seq.0) } else { (&self.seq.0, &self.seq.1) };
        let (drop, bring) = if back { (&self.new, &self.gone) } else { (&self.gone, &self.new) };
        let keys: Vec<K> = cur.iter().map(&key).collect();
        let mut pool: HashMap<K, T> = std::mem::take(cur).into_iter().map(|t| (key(&t), t)).collect();
        let mut conflicts = 0;
        for (a, b) in &self.changed {
            let (f, t) = if back { (b, a) } else { (a, b) };
            match pool.get_mut(&key(f)) {
                Some(x) if x == f => *x = t.clone(),
                // someone else changed it since: theirs stays
                Some(_) => conflicts += 1,
                // someone else deleted it since
                None => {}
            }
        }
        // what this change brought goes with it, even if someone else touched it since
        let drop: HashSet<K> = drop.iter().map(&key).collect();
        for k in &drop {
            pool.remove(k);
        }
        let mut brought = HashSet::new();
        for t in bring {
            let k = key(t);
            if let std::collections::hash_map::Entry::Vacant(e) = pool.entry(k.clone()) {
                e.insert(t.clone());
                brought.insert(k);
            }
        }
        let want = if keys == *from { to.clone() } else { merge_order(&keys, &drop, &brought, to) };
        *cur = want.iter().filter_map(|k| pool.remove(k)).collect();
        (drop, brought, conflicts)
    }
}

/// What changed on one sheet.
struct SheetStep {
    sheet: u32,
    /// its number when the change was made
    page: i64,
    items: Keyed<u32, Item>,
    /// drawing order before, after
    order: (Vec<u32>, Vec<u32>),
    /// the rest of the head (without order and next id) before, after, when it changed
    head: Option<Box<(SheetHead, SheetHead)>>,
}

/// A change of a kloxy schematic between two marks.
pub struct Step {
    /// the list of sheets of the book
    book: Keyed<u32, SheetEntry>,
    /// sheets added and deleted, whole
    came: Vec<SheetFile>,
    gone: Vec<SheetFile>,
    /// the project texts before, after, when they changed
    texts: Option<Box<([String; 3], [String; 3])>>,
    /// the path rule (with the devices whose tags it leaves) before and after, when it changed
    rule: Option<Box<(Option<PathTags>, Option<PathTags>)>>,
    /// the names of plants and places before and after, when they changed
    levels: Option<Box<(Levels, Levels)>>,
    /// the letter profile before and after, when it changed
    tag_profile: Option<Box<(String, String)>>,
    /// the settings of the project that changed, each before and after
    settings: Vec<SettingChange>,
    /// the settings of the project header before and after, when they changed
    header: Option<Box<(Option<ProjectHeader>, Option<ProjectHeader>)>>,
    /// the attributes of the project before and after, when they changed
    attributes: Option<Box<(Attributes, Attributes)>>,
    /// what the schematic received from its project before and after, when it changed
    received: Option<Box<(Option<ReceivedRec>, Option<ReceivedRec>)>>,
    /// the logo before and after, when it changed
    logo: Option<Box<(Option<LogoRec>, Option<LogoRec>)>>,
    /// the PLC record before and after, when it changed
    plc: Option<Box<(Option<PlcRecord>, Option<PlcRecord>)>>,
    /// what the generator drew, before and after, when it changed
    generated: Option<Box<(Option<GeneratedRec>, Option<GeneratedRec>)>>,
    /// the list areas of the forms before and after, when they changed
    form_areas: Option<Box<(FormAreas, FormAreas)>>,
    /// the sheets of the lists written as tables before and after, when they changed
    tables: Option<Box<(Tables, Tables)>>,
    /// the cabinet views before and after, when they changed
    cabinets: Option<Box<(Option<Cabinets>, Option<Cabinets>)>>,
    /// the id the next new sheet gets, after the change; ids are never given again
    next_sheet: u32,
    sheets: Vec<SheetStep>,
    placements: Keyed<i64, PlacementRec>,
    devices: Keyed<i64, DeviceRec>,
    cables: Keyed<i64, CableRec>,
    symbols: Keyed<String, SymbolRec>,
    /// the plant model, when it changed
    plant: Option<Box<PlantStep>>,
    /// the own objects of a schematic without a project before and after, when they changed
    objects: Option<Box<(String, String)>>,
    /// what the change did, as operations of the model
    changes: Vec<Change>,
}

/// What changed in the plant model: the aggregates by id, the records of the principle diagram by sheet and symbol.
/// A number once handed out is never given again, so numbers retired and the next id only grow, also on undo.
struct PlantStep {
    aggregates: Keyed<u32, Aggregate>,
    labels: Keyed<(i64, i64), PrincipleLabel>,
    marks: Keyed<(i64, i64), DpMarks>,
    refs: Keyed<(i64, i64), PrincipleLabel>,
    retired: Vec<String>,
    next_id: u32,
}

fn label_key(l: &PrincipleLabel) -> (i64, i64) {
    (l.page, l.sym.as_i64())
}

fn marks_key(m: &DpMarks) -> (i64, i64) {
    (m.page, m.sym.as_i64())
}

impl PlantStep {
    fn between(a: &PlantModel, b: &PlantModel) -> Option<Box<PlantStep>> {
        let step = PlantStep {
            aggregates: Keyed::between(&a.aggregates, &b.aggregates, |x| x.id),
            labels: Keyed::between(&a.princ_labels, &b.princ_labels, label_key),
            marks: Keyed::between(&a.dp_marks, &b.dp_marks, marks_key),
            refs: Keyed::between(&a.elec_refs, &b.elec_refs, label_key),
            retired: b.retired.iter().filter(|r| !a.retired.contains(r)).cloned().collect(),
            next_id: b.next_id,
        };
        (!step.is_empty()).then(|| Box::new(step))
    }

    fn is_empty(&self) -> bool {
        self.aggregates.is_empty() && self.labels.is_empty() && self.marks.is_empty() && self.refs.is_empty() && self.retired.is_empty()
    }

    fn run(&self, p: &mut PlantModel, back: bool) -> usize {
        let mut conflicts = self.aggregates.run(&mut p.aggregates, |x| x.id, back).2;
        conflicts += self.labels.run(&mut p.princ_labels, label_key, back).2;
        conflicts += self.marks.run(&mut p.dp_marks, marks_key, back).2;
        conflicts += self.refs.run(&mut p.elec_refs, label_key, back).2;
        for r in &self.retired {
            if !p.retired.contains(r) {
                p.retired.push(r.clone());
            }
        }
        p.next_id = p.next_id.max(self.next_id);
        conflicts
    }
}

/// The head without what changes with every element (drawing order, next id).
fn head_rest(h: &SheetHead) -> SheetHead {
    let mut h = h.clone();
    h.order.clear();
    h.next_id = 0;
    h
}

/// The ids of the elements an item is made of: the parts of a device, everything else itself.
fn touched_ids(i: &Item) -> Vec<u32> {
    drawn_ids(i)
}

/// The ids an item has in the drawing order: a device its parts, everything else itself.
fn drawn_ids(i: &Item) -> Vec<u32> {
    match i {
        Item::Device(d) => d.parts.iter().map(Part::id).collect(),
        _ => vec![i.id()],
    }
}

fn sheet_step(a: &SheetFile, b: &SheetFile) -> Option<SheetStep> {
    let (ha, hb) = (head_rest(&a.head), head_rest(&b.head));
    let step = SheetStep {
        sheet: b.head.id,
        page: b.head.number,
        items: Keyed::between(&a.items, &b.items, Item::id),
        order: (a.head.order.clone(), b.head.order.clone()),
        head: (ha != hb).then(|| Box::new((ha, hb))),
    };
    (!step.items.is_empty() || step.order.0 != step.order.1 || step.head.is_some()).then_some(step)
}

impl SheetStep {
    fn run(&self, f: &mut SheetFile, back: bool) -> usize {
        let (_, brought, mut conflicts) = self.items.run(&mut f.items, Item::id, back);
        // the drawing order holds the parts of a device, not the device
        let (dropped, bring) = if back { (&self.items.new, &self.items.gone) } else { (&self.items.gone, &self.items.new) };
        let drop: HashSet<u32> = dropped.iter().flat_map(drawn_ids).collect();
        let brought: HashSet<u32> = bring.iter().filter(|i| brought.contains(&i.id())).flat_map(drawn_ids).collect();
        let (from, to) = if back { (&self.order.1, &self.order.0) } else { (&self.order.0, &self.order.1) };
        f.head.order = if f.head.order == *from { to.clone() } else { merge_order(&f.head.order, &drop, &brought, to) };
        if let Some(h) = &self.head {
            let (from, to) = if back { (&h.1, &h.0) } else { (&h.0, &h.1) };
            if head_rest(&f.head) == *from {
                let (order, next) = (std::mem::take(&mut f.head.order), f.head.next_id);
                f.head = to.clone();
                (f.head.order, f.head.next_id) = (order, next);
            } else {
                conflicts += 1;
            }
        }
        // an id once given is never given again, also after undo
        let top = f.items.iter().map(Item::id).chain(self.items.new.iter().chain(&self.items.gone).map(Item::id)).max().map(|m| m + 1).unwrap_or(0);
        f.head.next_id = f.head.next_id.max(top);
        conflicts
    }
}

impl Project {
    fn run_step(&mut self, step: &Step, back: bool) -> usize {
        let mut conflicts = 0;
        let (drop, bring) = if back { (&step.came, &step.gone) } else { (&step.gone, &step.came) };
        for f in drop {
            self.folder.drop_sheet(f.head.id);
        }
        for f in bring {
            self.folder.put_sheet(f.clone());
        }
        let project = &mut self.folder.data.project;
        conflicts += step.book.run(&mut project.sheets, |s| s.id, back).2;
        if let Some(t) = &step.texts {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if project.texts == *from {
                project.texts = to.clone();
            } else {
                conflicts += 1;
            }
        }
        if let Some(t) = &step.rule {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if project.path_tags == *from {
                project.path_tags = to.clone();
            } else {
                conflicts += 1;
            }
        }
        if let Some(t) = &step.levels {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if project.levels == *from {
                project.levels = to.clone();
            } else {
                conflicts += 1;
            }
        }
        if let Some(t) = &step.tag_profile {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if project.tag_profile == *from {
                project.tag_profile = to.clone();
            } else {
                conflicts += 1;
            }
        }
        for (key, a, b) in &step.settings {
            let (from, to) = if back { (b, a) } else { (a, b) };
            if project.settings.get(key) == from.as_ref() {
                match to {
                    Some(v) => {
                        project.settings.insert(key.clone(), v.clone());
                    }
                    None => {
                        project.settings.remove(key);
                    }
                }
            } else {
                conflicts += 1;
            }
        }
        if let Some(t) = &step.received {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if project.received == *from {
                project.received = to.clone();
            } else {
                conflicts += 1;
            }
        }
        if let Some(t) = &step.header {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if project.header == *from {
                project.header = to.clone();
            } else {
                conflicts += 1;
            }
        }
        if let Some(t) = &step.logo {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if project.logo == *from {
                project.logo = to.clone();
            } else {
                conflicts += 1;
            }
        }
        if let Some(t) = &step.generated {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if project.generated == *from {
                project.generated = to.clone();
            } else {
                conflicts += 1;
            }
        }
        if let Some(t) = &step.plc {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if project.plc == *from {
                project.plc = to.clone();
            } else {
                conflicts += 1;
            }
        }
        if let Some(t) = &step.form_areas {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if form_areas(&self.folder.data.forms) == *from {
                put_form_areas(&mut self.folder.data.forms, to);
            } else {
                conflicts += 1;
            }
        }
        if let Some(t) = &step.tables {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if project.tables == *from {
                project.tables = to.clone();
            } else {
                conflicts += 1;
            }
        }
        if let Some(t) = &step.cabinets {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if project.cabinets == *from {
                project.cabinets = to.clone();
            } else {
                conflicts += 1;
            }
        }
        if let Some(t) = &step.attributes {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if project.attributes == *from {
                project.attributes = to.clone();
            } else {
                conflicts += 1;
            }
        }
        project.next_sheet = project.next_sheet.max(step.next_sheet);
        for s in &step.sheets {
            if let Ok(f) = self.folder.sheet(s.sheet) {
                conflicts += s.run(f, back);
            }
        }
        let data = &mut self.folder.data;
        conflicts += step.placements.run(&mut data.placements, |p| p.id, back).2;
        conflicts += step.devices.run(&mut data.devices, |d| d.id, back).2;
        conflicts += step.cables.run(&mut data.cables, |c| c.id, back).2;
        conflicts += step.symbols.run(&mut data.symbols, |s| s.name.clone(), back).2;
        if let Some(p) = &step.plant {
            conflicts += p.run(&mut data.plant, back);
        }
        if let Some(t) = &step.objects {
            let (from, to) = if back { (&t.1, &t.0) } else { (&t.0, &t.1) };
            if data.objects == *from {
                data.objects = to.clone();
            } else {
                conflicts += 1;
            }
        }
        // A sheet model reads its own file and the shared project data.
        if step.only_sheet_files() {
            for sheet in &step.sheets {
                self.forget(sheet.sheet);
            }
        } else {
            self.forget_all();
        }
        conflicts
    }
}

impl Mark {
    /// Is `other` the same state? A sheet read in only one of the two marks does not count: reading changes nothing.
    fn same(&self, other: &Mark) -> bool {
        self.book == other.book
            && self.texts == other.texts
            && self.rule == other.rule
            && self.levels == other.levels
            && self.tag_profile == other.tag_profile
            && self.settings == other.settings
            && self.header == other.header
            && self.attributes == other.attributes
            && self.received == other.received
            && self.logo == other.logo
            && self.plc == other.plc
            && self.generated == other.generated
            && self.placements == other.placements
            && self.devices == other.devices
            && self.cables == other.cables
            && self.symbols == other.symbols
            && self.plant == other.plant
            && self.objects == other.objects
            && self.sheets.iter().all(|(id, a)| other.sheets.get(id).is_none_or(|b| Arc::ptr_eq(a, b) || a == b))
    }
}

impl Project {
    /// The sheet `id` as it was at `mark`: the one kept then, else as it is stored.
    fn sheet_at(&self, mark: &Mark, id: u32) -> Option<SheetFile> {
        mark.sheets.get(&id).map(|f| (**f).clone()).or_else(|| self.folder.stored(id))
    }

    /// Is the sheet `id` the very copy the mark keeps (unchanged since)?
    fn kept_at(&self, mark: &Mark, id: u32) -> bool {
        matches!((mark.sheets.get(&id), self.folder.shared(id)), (Some(a), Some(b)) if Arc::ptr_eq(a, b))
    }
}

impl History for Project {
    type Mark = Mark;
    type Step = Step;

    fn same_state(a: &Mark, b: &Mark) -> bool {
        a.same(b)
    }

    fn rewind(&mut self, mut mark: Mark) {
        // Undo reserves ids for redo. An aborted transaction publishes no ids, so
        // restore the original sheet files instead, including counter-only changes.
        let mut back = self.since(&mark);
        back.sheets.clear();
        back.revert(self);
        self.folder.data.plant.next_id = mark.plant.next_id;
        let changed: Vec<_> = self.folder.shared_sheets().filter_map(|(id, _)| (!self.kept_at(&mark, id)).then_some(id)).collect();
        for id in changed {
            self.folder.rewind_sheet(id, mark.sheets.remove(&id));
            self.forget(id);
        }
    }

    fn changes_since(&self, mark: &Mark) -> Vec<Change> {
        self.since(mark).changes
    }

    fn sheets_at(mark: &Mark) -> Vec<(i64, String)> {
        mark.book.iter().map(|s| (s.number, mark.sheets.get(&s.id).map(|f| f.head.title.clone()).unwrap_or_default())).collect()
    }

    fn model_at(&self, mark: &Mark, page: i64) -> Option<std::sync::Arc<kxmodel::Sheet>> {
        let id = mark.book.iter().find(|s| s.number == page)?.id;
        let file = self.sheet_at(mark, id)?;
        let mut data = self.folder.data.clone();
        data.placements = mark.placements.clone();
        data.devices = mark.devices.clone();
        data.cables = mark.cables.clone();
        data.symbols = mark.symbols.clone();
        Some(std::sync::Arc::new(model::sheet(&file, &data)))
    }

    fn changed_pages(&self, mark: &Mark) -> Vec<i64> {
        let was: HashSet<u32> = mark.book.iter().map(|s| s.id).collect();
        let mut pages: Vec<i64> = self
            .folder
            .data
            .project
            .sheets
            .iter()
            .filter(|e| match self.folder.loaded(e.id) {
                Some(_) if self.kept_at(mark, e.id) => false,
                Some(b) if was.contains(&e.id) => self.sheet_at(mark, e.id).is_none_or(|a| sheet_step(&a, b).is_some()),
                Some(_) => true,
                None => false,
            })
            .map(|e| e.number)
            .collect();
        pages.sort();
        pages
    }

    fn mark(&self) -> Mark {
        let data = &self.folder.data;
        Mark {
            book: data.project.sheets.clone(),
            texts: data.project.texts.clone(),
            rule: data.project.path_tags.clone(),
            levels: data.project.levels.clone(),
            tag_profile: data.project.tag_profile.clone(),
            settings: data.project.settings.clone(),
            header: data.project.header.clone(),
            attributes: data.project.attributes.clone(),
            received: data.project.received.clone(),
            logo: data.project.logo.clone(),
            plc: data.project.plc.clone(),
            generated: data.project.generated.clone(),
            form_areas: form_areas(&data.forms),
            tables: data.project.tables.clone(),
            cabinets: data.project.cabinets.clone(),
            sheets: self.folder.shared_sheets().map(|(id, f)| (id, f.clone())).collect(),
            placements: data.placements.clone(),
            devices: data.devices.clone(),
            cables: data.cables.clone(),
            symbols: data.symbols.clone(),
            plant: data.plant.clone(),
            objects: data.objects.clone(),
        }
    }

    fn since(&self, mark: &Mark) -> Step {
        let project = &self.folder.data.project;
        let was: HashMap<u32, &SheetEntry> = mark.book.iter().map(|s| (s.id, s)).collect();
        let is: HashMap<u32, &SheetEntry> = project.sheets.iter().map(|s| (s.id, s)).collect();
        let came: Vec<SheetFile> = project.sheets.iter().filter(|s| !was.contains_key(&s.id)).filter_map(|s| self.folder.loaded(s.id).cloned()).collect();
        let gone: Vec<SheetFile> = mark.book.iter().filter(|s| !is.contains_key(&s.id)).filter_map(|s| self.sheet_at(mark, s.id)).collect();
        let mut changes: Vec<Change> = Vec::new();
        changes.extend(gone.iter().map(|f| Change::RemovePage { page: was[&f.head.id].number, title: f.head.title.clone() }));
        let mut sheets = Vec::new();
        let mut pairs: Vec<(SheetFile, &SheetFile)> = Vec::new();
        for b in self.folder.loaded_sheets().filter(|b| was.contains_key(&b.head.id) && !self.kept_at(mark, b.head.id)) {
            // read after the mark: compare with the file as it is stored
            let Some(a) = self.sheet_at(mark, b.head.id) else { continue };
            if let Some(s) = sheet_step(&a, b) {
                sheets.push(s);
                pairs.push((a, b));
            }
        }
        let placements = Keyed::between(&mark.placements, &self.folder.data.placements, |p| p.id);
        let devices = Keyed::between(&mark.devices, &self.folder.data.devices, |d| d.id);
        let cables = Keyed::between(&mark.cables, &self.folder.data.cables, |c| c.id);
        let symbols = Keyed::between(&mark.symbols, &self.folder.data.symbols, |s| s.name.clone());
        // the models before need the register as it was
        let mut before = std::borrow::Cow::Borrowed(&self.folder.data);
        let register_unchanged = placements.is_empty() && devices.is_empty() && cables.is_empty() && symbols.is_empty();
        if !pairs.is_empty() && !register_unchanged {
            let data = before.to_mut();
            data.placements.clone_from(&mark.placements);
            data.devices.clone_from(&mark.devices);
            data.cables.clone_from(&mark.cables);
            data.symbols.clone_from(&mark.symbols);
        }
        // per sheet in book order: a new sheet, then what is on it (all of it is new) or what changed
        let mut by_page: Vec<(i64, u8, Change)> = Vec::new();
        for f in &came {
            let page = is[&f.head.id].number;
            by_page.push((page, 0, Change::AddPage { page, title: f.head.title.clone() }));
            let ops = op::diff(&Sheet::default(), &model::sheet(f, &self.folder.data));
            if !ops.is_empty() {
                by_page.push((page, 1, Change::Page { page, ops }));
            }
        }
        for (a, b) in &pairs {
            let ops = op::diff(&model::sheet(a, &before), &model::sheet(b, &self.folder.data));
            if !ops.is_empty() {
                by_page.push((b.head.number, 1, Change::Page { page: b.head.number, ops }));
            }
        }
        by_page.sort_by_key(|c| (c.0, c.1));
        changes.extend(by_page.into_iter().map(|c| c.2));
        changes.extend(cable_changes(&cables, &mark.placements, &self.folder.data.placements));
        let book = Keyed::between(&mark.book, &project.sheets, |s| s.id);
        let texts = (mark.texts != project.texts).then(|| Box::new((mark.texts.clone(), project.texts.clone())));
        let rule = (mark.rule != project.path_tags).then(|| Box::new((mark.rule.clone(), project.path_tags.clone())));
        let levels = (mark.levels != project.levels).then(|| Box::new((mark.levels.clone(), project.levels.clone())));
        let tag_profile = (mark.tag_profile != project.tag_profile).then(|| Box::new((mark.tag_profile.clone(), project.tag_profile.clone())));
        let settings = setting_changes(&mark.settings, &project.settings);
        let header = (mark.header != project.header).then(|| Box::new((mark.header.clone(), project.header.clone())));
        let plant = PlantStep::between(&mark.plant, &self.folder.data.plant);
        let objects = (mark.objects != self.folder.data.objects).then(|| Box::new((mark.objects.clone(), self.folder.data.objects.clone())));
        let attributes = (mark.attributes != project.attributes).then(|| Box::new((mark.attributes.clone(), project.attributes.clone())));
        let received = (mark.received != project.received).then(|| Box::new((mark.received.clone(), project.received.clone())));
        let logo = (mark.logo != project.logo).then(|| Box::new((mark.logo.clone(), project.logo.clone())));
        let plc = (mark.plc != project.plc).then(|| Box::new((mark.plc.clone(), project.plc.clone())));
        let generated = (mark.generated != project.generated).then(|| Box::new((mark.generated.clone(), project.generated.clone())));
        let areas = form_areas(&self.folder.data.forms);
        let form_areas = (mark.form_areas != areas).then(|| Box::new((mark.form_areas.clone(), areas)));
        let tables = (mark.tables != project.tables).then(|| Box::new((mark.tables.clone(), project.tables.clone())));
        let cabinets = (mark.cabinets != project.cabinets).then(|| Box::new((mark.cabinets.clone(), project.cabinets.clone())));
        Step {
            book,
            came,
            gone,
            texts,
            rule,
            levels,
            tag_profile,
            settings,
            header,
            attributes,
            received,
            logo,
            plc,
            generated,
            form_areas,
            tables,
            cabinets,
            next_sheet: project.next_sheet,
            sheets,
            placements,
            devices,
            cables,
            symbols,
            plant,
            objects,
            changes,
        }
    }
}

/// The cables that came, went or changed where no sheet shows it: a cable without a view, or the data of a drawn one.
fn cable_changes(cables: &Keyed<i64, CableRec>, before: &[PlacementRec], now: &[PlacementRec]) -> Vec<Change> {
    let drawn = |ps: &[PlacementRec], id: i64| ps.iter().any(|p| p.cable == Some(id));
    let data = |c: &CableRec| CableRec { id: 0, tag: String::new(), plant: String::new(), place: String::new(), ..c.clone() };
    let came = cables.new.iter().filter(|c| !drawn(now, c.id)).map(|c| (c, CableAct::Added));
    let gone = cables.gone.iter().filter(|c| !drawn(before, c.id)).map(|c| (c, CableAct::Removed));
    let changed = cables.changed.iter().filter(|(a, b)| !drawn(now, b.id) || data(a) != data(b)).map(|(_, b)| (b, CableAct::Changed));
    came.chain(gone).chain(changed).map(|(c, act)| Change::Cable { tag: c.tag.clone(), act }).collect()
}

impl Undo<Project> for Step {
    fn revert(&self, p: &mut Project) -> usize {
        p.run_step(self, true)
    }

    fn apply(&self, p: &mut Project) -> usize {
        p.run_step(self, false)
    }

    fn changes(&self) -> Vec<Change> {
        self.changes.clone()
    }

    fn touched(&self) -> Vec<(i64, ElementId)> {
        let mut out = Vec::new();
        for s in &self.sheets {
            let items = s.items.gone.iter().chain(&s.items.new).chain(s.items.changed.iter().map(|(_, b)| b));
            out.extend(items.flat_map(touched_ids).map(|id| (s.page, ElementId::from_u32(id))));
        }
        // a sheet that came or went with everything on it
        for f in self.came.iter().chain(&self.gone) {
            out.extend(f.items.iter().flat_map(touched_ids).map(|id| (f.head.number, ElementId::from_u32(id))));
        }
        out
    }

    fn is_empty(&self) -> bool {
        self.sheets.is_empty() && self.only_sheet_files()
    }
}

impl Step {
    /// Only existing free text changed, with no register, order or page metadata changes.
    pub fn local_text_page(&self) -> Option<i64> {
        let [s] = self.sheets.as_slice() else { return None };
        let items = &s.items;
        (self.only_sheet_files()
            && s.head.is_none()
            && s.order.0 == s.order.1
            && items.seq.0 == items.seq.1
            && items.gone.is_empty()
            && items.new.is_empty()
            && !items.changed.is_empty()
            && items.changed.iter().all(|(a, b)| matches!((a, b), (Item::Text { placement: None, .. }, Item::Text { placement: None, .. }))))
        .then_some(s.page)
    }

    fn only_sheet_files(&self) -> bool {
        self.book.is_empty()
            && self.came.is_empty()
            && self.gone.is_empty()
            && self.texts.is_none()
            && self.rule.is_none()
            && self.levels.is_none()
            && self.tag_profile.is_none()
            && self.settings.is_empty()
            && self.header.is_none()
            && self.attributes.is_none()
            && self.received.is_none()
            && self.logo.is_none()
            && self.plc.is_none()
            && self.generated.is_none()
            && self.form_areas.is_none()
            && self.tables.is_none()
            && self.cabinets.is_none()
            && self.placements.is_empty()
            && self.devices.is_empty()
            && self.cables.is_empty()
            && self.symbols.is_empty()
            && self.plant.is_none()
            && self.objects.is_none()
    }
}

/// Several changes that undo and redo as one: the parts in the order they were made. Taking back goes newest first.
#[derive(Default)]
pub struct Chain(pub Vec<Step>);

impl Chain {
    pub fn local_text_page(&self) -> Option<i64> {
        let [step] = self.0.as_slice() else { return None };
        step.local_text_page()
    }
}

impl Undo<Project> for Chain {
    fn revert(&self, p: &mut Project) -> usize {
        self.0.iter().rev().map(|s| s.revert(p)).sum()
    }

    fn apply(&self, p: &mut Project) -> usize {
        self.0.iter().map(|s| s.apply(p)).sum()
    }

    fn changes(&self) -> Vec<Change> {
        self.0.iter().flat_map(|s| s.changes()).collect()
    }

    fn touched(&self) -> Vec<(i64, ElementId)> {
        self.0.iter().flat_map(|s| s.touched()).collect()
    }

    fn is_empty(&self) -> bool {
        self.0.iter().all(|s| s.is_empty())
    }
}

impl From<Step> for Chain {
    fn from(step: Step) -> Chain {
        Chain(vec![step])
    }
}
