//! Drawing the script of a plant: the sheets it needs, and its kits and field feeders on them, as one undo step.

#[path = "preview.rs"]
mod preview;
#[path = "routes.rs"]
pub(super) mod routes;
use super::kits::kit_symbols;
use crate::workspace::Workspace;
use kxcatalog::PartKind;
use kxmodel::edit::{Book, Edit, EditError, SheetEdit, Store};
use kxmodel::form::SheetType;
use kxmodel::ElementId;
use kxmodel::Field;
use kxproject::ObjectId;
use kxsdk::api::plant::generate::{Gap, Origin, Step};
use kxsdk::api::plant::regenerate::{decide, look, Action, Do, Now, Recorded, Wanted};
use kxsdk::api::standard::sheet_layout::Band;
use kxsdk::api::standard::sheet_structure::SheetRole;
use kxsdk::api::wiring::feeder::{self, FieldSyms};
use kxsdk::api::wiring::group::{self, Layout, Part};
use kxsdk::api::wiring::kits::{BreakSyms, KitSyms, KITS};
use serde::Serialize;
use std::collections::BTreeMap;

/// One part of a typical that was drawn.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Drawn {
    pub origin: Origin,
    /// number of the sheet it is on
    pub sheet: i64,
    pub elements: Vec<ElementId>,
    /// fingerprints of what was wanted and of what it looked like when drawn
    pub script: String,
    pub look: String,
}

/// What generating a plant drew.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Generated {
    /// numbers of the sheets that were made
    pub sheets: Vec<i64>,
    /// what was drawn, part by part
    pub drawn: Vec<Drawn>,
    /// parts that cannot be drawn by the generator yet, one line each
    pub skipped: Vec<String>,
    /// placeholders the model could not fill
    pub gaps: Vec<Gap>,
    pub assigned: usize,
    pub unassigned: Vec<String>,
    /// regenerating: what was done with every part, and why it was left as it is
    pub actions: Vec<Action>,
}

/// Only newly drawn endpoints in this transaction may be connected.
#[derive(Default)]
pub(crate) struct GenerationBatch {
    pub pending: std::collections::BTreeSet<String>,
    previous: Vec<Drawn>,
}

/// What a field feeder needs: its pins with their offsets and its symbols.
type FeederSyms = (Vec<(String, [f64; 2])>, FieldSyms);

/// The library symbols the script needs, read before anything is drawn so that nothing is drawn halfway.
struct Prepared {
    drawings: BTreeMap<String, kxkxp::drawing::Drawing>,
    kits: BTreeMap<usize, KitSyms>,
    feeders: BTreeMap<String, FeederSyms>,
    breaks: Option<BreakSyms>,
    rail_sets: Vec<kxsdk::api::wiring::kits::RailSet>,
}

impl group::Symbols for Prepared {
    fn kit(&mut self, k: usize, _: &kxsdk::api::wiring::kits::KitGeometry) -> Result<KitSyms, String> {
        self.kits.get(&k).cloned().ok_or_else(|| format!("{}: Symbole nicht vorbereitet.", KITS[k].name))
    }
    fn feeder(&mut self, device: &str) -> Result<(Vec<(String, [f64; 2])>, FieldSyms), String> {
        self.feeders.get(device).cloned().ok_or_else(|| format!("{device}: Symbole nicht vorbereitet."))
    }
    fn breaks(&mut self) -> Result<BreakSyms, String> {
        self.breaks.clone().ok_or_else(|| "Keine Unterbrechungsstellen (Verweis < / >) in der Bibliothek gefunden.".to_string())
    }
    fn rail_sets(&mut self) -> Vec<kxsdk::api::wiring::kits::RailSet> {
        self.rail_sets.clone()
    }
}

fn sheet_type(role: SheetRole) -> SheetType {
    match role {
        SheetRole::Cover => SheetType::Cover,
        SheetRole::Contents => SheetType::Contents,
        SheetRole::PlantCover => SheetType::Overview,
        SheetRole::Principle => SheetType::Principle,
        SheetRole::Power | SheetRole::Control | SheetRole::Field => SheetType::Circuit,
    }
}

/// The field of a device a typical text goes to.
fn device_field(name: &str) -> Option<Field> {
    Some(match name {
        "desc" => Field::Desc,
        "note" => Field::Note,
        "place" => Field::Place,
        "text1" => Field::Text(1),
        "text2" => Field::Text(2),
        "text3" => Field::Text(3),
        _ => return None,
    })
}

/// Writes the filled texts and the article of a part onto its device (the one with tag `tag`). A text for a field
/// devices do not have is named, not dropped.
fn set_device_texts<S: kxmodel::edit::Schematic + ?Sized>(
    s: &mut S,
    sheet: kxmodel::SheetId,
    selected: (&[ElementId], &str),
    texts: &BTreeMap<String, String>,
    article: &str,
    origin: &Origin,
    skipped: &mut Vec<String>,
) -> Result<(), EditError> {
    if texts.is_empty() && article.is_empty() {
        return Ok(());
    }
    let (scope, tag) = selected;
    let device = s.sheet(sheet).and_then(|m| {
        let mut own = m.devices.iter().filter(|d| scope.contains(&d.id));
        let first = own.next()?;
        if own.next().is_none() {
            return Some(first.id);
        }
        m.devices.iter().find(|d| scope.contains(&d.id) && !tag.is_empty() && d.tag() == tag).map(|d| d.id)
    });
    let Some(device) = device else {
        skipped.push(format!("{} {}: das Gerät für Texte und Artikel wurde nicht gefunden.", origin.aggregate.code(), origin.part));
        return Ok(());
    };
    let mut apply = |e: Edit| s.apply(&e).map(|_| ()).map_err(|e| EditError::Refused(e.to_string()));
    for (name, text) in texts {
        match device_field(name) {
            Some(Field::Text(n)) => apply(Edit::SetNumberedText { sheet, device, number: n, text: text.clone() })?,
            Some(field) => apply(Edit::SetDeviceText { sheet, device, field, text: text.clone() })?,
            None => skipped.push(format!("{} {}: das Textfeld «{name}» gibt es am Gerät nicht.", origin.aggregate.code(), origin.part)),
        }
    }
    if !article.is_empty() {
        apply(Edit::SetArticle { sheet, device, article: article.to_string() })?;
    }
    Ok(())
}

type ChannelPlan = (kxplc::Catalog, kxplant::plc::native::Derived, kxplc::PlcProject, kxmodel::PlcRecord, Option<std::rc::Rc<kxmodel::symbol::SymbolDefinition>>);

pub(crate) fn equipment_key(class: kxmodel::Class, role: kxmodel::Role) -> Option<&'static str> {
    use kxmodel::Class;
    match class {
        Class::Protection => Some("protection"),
        Class::Coil | Class::Switch => Some("switching"),
        Class::Cable if role == kxmodel::Role::Main => Some("cable"),
        _ => None,
    }
}

// Merge only when every changed field still equals its generated value.
fn merge_articles(part: &kxkxp::file::GeneratedPart, step: &Step, sheet: &kxmodel::Sheet) -> Option<Vec<Edit>> {
    let mut old = step.clone();
    let Step::Part { equipment, .. } = &mut old else { return None };
    if !equipment.keys().eq(part.equipment.keys()) {
        return None;
    }
    let wanted = std::mem::replace(equipment, part.equipment.clone());
    if old.fingerprint() != part.script {
        return None;
    }
    let mut edits = Vec::new();
    for dev in sheet.devices.iter().filter(|d| part.elements.contains(&d.id.as_u32())) {
        let Some(key) = equipment_key(dev.class, dev.role) else { continue };
        let Some(article) = wanted.get(key) else { continue };
        if article == &part.equipment[key] {
            continue;
        }
        if dev.article != part.equipment[key] {
            return None;
        }
        edits.push(Edit::SetArticle { sheet: kxmodel::SheetId::from_u32(part.sheet), device: dev.id, article: article.clone() });
    }
    (!edits.is_empty()).then_some(edits)
}

impl Workspace {
    fn prepare_symbols(&mut self, script: &kxsdk::api::plant::generate::Script) -> Result<Prepared, String> {
        let mut p = Prepared { drawings: BTreeMap::new(), kits: BTreeMap::new(), feeders: BTreeMap::new(), breaks: None, rail_sets: crate::base::settings::ELECTRICAL_RAIL_SETS.value_in(&self.doc) };
        let index = self.doc.book.index();
        let roles = self.doc.std_load().map(|s| s.symbol_roles).unwrap_or_default();
        for step in &script.steps {
            let Step::Part { what, .. } = step else { continue };
            match what {
                PartKind::Kit { name } => {
                    let k = super::kit_index(name).ok_or_else(|| format!("Paket «{name}» gibt es nicht."))?;
                    if let std::collections::btree_map::Entry::Vacant(e) = p.kits.entry(k) {
                        e.insert(kit_symbols(self, k)?);
                    }
                    if p.breaks.is_none() {
                        p.breaks = self.doc.rail_break_syms().ok();
                    }
                }
                PartKind::Feeder { device } => {
                    if p.feeders.contains_key(device) {
                        continue;
                    }
                    let fp = feeder::resolve(&index, &roles, device)?;
                    let mut load = |path: &std::path::Path| self.doc.book.symbol(path).map(|d| kxsdk::api::ops::symbol(&d)).ok_or_else(|| format!("Symbol {} ist defekt.", path.display()));
                    let syms = FieldSyms {
                        device: load(&fp.device)?,
                        term_first: load(&fp.term_first)?,
                        term_next: load(&fp.term_next)?,
                        term_pe: fp.term_pe.as_deref().map(&mut load).transpose()?,
                        term_n: fp.term_n.as_deref().map(&mut load).transpose()?,
                        cab_first: load(&fp.cab_first)?,
                        cab_next: load(&fp.cab_next)?,
                    };
                    p.feeders.insert(device.clone(), (fp.pins.clone(), syms));
                }
                PartKind::Macro { file } => {
                    p.drawings.insert(file.clone(), crate::engineering_typicals::load_drawing(file)?);
                }
                PartKind::Symbol { symbol, .. } => {
                    if kxsdk::api::principle::typical::company_symbol(symbol).is_none() {
                        return Err(format!("Firmensymbol {symbol} fehlt."));
                    }
                }
            }
        }
        if !script.composition.connections.is_empty() && p.breaks.is_none() {
            p.breaks = self.doc.rail_break_syms().ok();
        }
        Ok(p)
    }

    /// Draws plant `plant`: its sheets and the kits and field feeders of its typicals, in one undo step. Parts of
    /// another kind are named in the result and left to the planner.
    pub fn engineering_generate(&mut self, plant: &str) -> Result<Generated, String> {
        self.generate_run(plant, false, &mut GenerationBatch::default())
    }

    /// Draws plant `plant` again next to the planner's hand work: parts the model now asks for are drawn, parts only the
    /// generator's side changed are drawn again, parts the model no longer asks for and nobody touched are removed;
    /// what the planner changed or deleted stays, and a part both changed stays and is reported. One undo step.
    pub fn engineering_regenerate(&mut self, plant: &str) -> Result<Generated, String> {
        self.generate_run(plant, true, &mut GenerationBatch::default())
    }

    /// Numbers of the sheets the generator made.
    pub(crate) fn generated_numbers(&self) -> Vec<i64> {
        let Some(k) = self.doc.kloxy.as_ref() else { return Vec::new() };
        let ids: Vec<u32> = k.generated().map(|g| g.sheets.clone()).unwrap_or_default();
        k.sheets().into_iter().filter(|i| k.sheet_numbered(i.number).is_some_and(|id| ids.contains(&id.as_u32()))).map(|i| i.number).collect()
    }

    fn channel_plan(&mut self, plant: &str, out: &mut Generated) -> Result<Option<ChannelPlan>, String> {
        use crate::base::settings::{PLC_SET_CONFIG, PLC_SPARE_CHANNELS};
        use crate::plant::plc;
        let project = self.doc.objects_project().ok_or("Kein Projekt.")?;
        let owner = self.doc.generation_owner(&project, plant)?;
        let demands = self.doc.plant_demands(Some(owner));
        if demands.is_empty() {
            return Ok(None);
        }
        let cat = plc::plc_catalog();
        let Some(before) = plc::derived(self, &cat) else { return Ok(None) };
        let mut after = before.proj.clone();
        let requested = project.objects().plants.get(owner).and_then(|p| p.station).and_then(|id| project.objects().stations.get(id));
        let station = match requested {
            Some(st) => plc::unique_station(&after, st),
            None if after.stations.len() == 1 => after.stations.first(),
            _ => None,
        };
        let Some(id) = station.map(|s| s.id) else {
            out.unassigned = demands.iter().filter(|d| after.find_dp(&d.dp).is_empty()).map(|d| format!("{}: Station nicht eindeutig.", d.dp)).collect();
            return Ok(None);
        };
        let options = kxplc::AutoOptions { spare_channels: PLC_SPARE_CHANNELS.value_in(&self.doc), set_config: PLC_SET_CONFIG.value_in(&self.doc) };
        let (assigned, missing) = plc::assign_free(&cat, &mut after, id, &demands, &options);
        out.assigned = assigned;
        out.unassigned = missing.into_iter().map(|(dp, reason)| format!("{dp}: {reason}")).collect();
        if assigned == 0 {
            return Ok(None);
        }
        drop(project);
        let record = kxplc::record::record_of(&after, &self.doc.plc_record());
        let slot_ref = self.doc.book.named_definition(kxsdk::api::library::plc::SLOT_REF);
        Ok(Some((cat, before, after, record, slot_ref)))
    }

    pub(crate) fn generate_run(&mut self, plant: &str, again: bool, batch: &mut GenerationBatch) -> Result<Generated, String> {
        if !self.doc.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        self.doc.proposal.project_guard()?;
        if self.doc.engineering_plant_states().iter().any(|r| r.code == plant.trim().trim_start_matches('=') && r.state == super::PlantState::Released) {
            return Err("Die Anlage ist freigegeben.".into());
        }
        // regenerating: the sheets the generator made count as free, so that the plan gives them the same numbers
        let keep = if again { self.generated_numbers() } else { Vec::new() };
        let script = self.doc.engineering_script_with(plant, &keep)?;
        let mut syms = self.prepare_symbols(&script)?;
        let base = self.sheet_layout(self.doc.page_nums().first().copied().unwrap_or(1));
        let assigned = self.doc.assigned_form_defs();
        let first = script
            .steps
            .iter()
            .find_map(|s| if let Step::Sheet { number, .. } = s { Some(*number) } else { None })
            .or_else(|| self.doc.page_nums().first().copied())
            .ok_or("Die Anlage hat nichts zu zeichnen.")?;
        let plant = plant.trim().trim_start_matches('=');
        let (owner, in_plant) = self.generated_scope(plant)?;

        if !again && self.doc.kloxy.as_ref().and_then(|k| k.generated()).is_some_and(|g| g.parts.iter().any(|p| in_plant.contains(&p.aggregate))) {
            return Err(format!("Die Anlage {plant} ist schon erzeugt. Neu erzeugen führt die Handänderungen mit."));
        }
        let mut out = Generated { gaps: script.gaps.clone(), ..Default::default() };

        let plc = self.channel_plan(plant, &mut out)?;
        let seats = self.doc.seats();
        let done = self.doc.edit_with_tags(
            first,
            false,
            |s| {
                if let Some((cat, before, after, record, slot_ref)) = &plc {
                    kxplant::plc::ewf::apply(s, cat, before, after).map_err(EditError::Refused)?;
                    s.set_plc(record.clone());
                    let devs = Book::devices(s);
                    let now = kxplant::plc::native::derive_with(&devs, &kxplant::plc::native::read_model(&devs), cat, record, &seats);
                    kxplant::plc::ewf::sync_slot_refs(s, cat, &now, slot_ref.as_deref());
                }
                let mut rec = s.generated().cloned().unwrap_or_default();
                let mut drawn_now: Vec<Drawn> = Vec::new();
                for step in &script.steps {
                    if let Step::Sheet { number, title, role, template, .. } = step {
                        if !template.is_empty() {
                            return Err(EditError::Refused(format!("Die Blattvorlage «{template}» wird noch nicht gelesen: in der Blattstruktur leer lassen.")));
                        }
                        let want = sheet_type(*role);
                        let form = match assigned.iter().find(|(t, _)| *t == want) {
                            Some((_, f)) => f.clone().map_err(EditError::Refused)?,
                            None => {
                                let model = kxsdk::api::standard::sheet_layout::model_sheet(s, *number);
                                let id = s.open_sheet(model).ok_or_else(|| EditError::Refused("Kein Blatt als Vorbild für die Form.".into()))?;
                                s.form_definition(id).ok_or_else(|| EditError::Refused("Das Vorbild hat keine Form.".into()))?
                            }
                        };
                        let made = s.apply_sheet(&SheetEdit::Add { number: *number, title: title.clone(), form }).map_err(|e| EditError::Refused(String::from(e)))?;
                        out.sheets.push(*number);
                        if let Some(id) = made.or_else(|| s.open_sheet(*number)) {
                            rec.sheets.push(id.as_u32());
                        }
                    }
                }

                // what to do with every part
                let parts: Vec<&Step> = script.steps.iter().filter(|x| matches!(x, Step::Part { .. })).collect();
                let mut todo: Vec<(&Step, Do)> = parts.iter().map(|p| (*p, Do::Draw)).collect();
                if again {
                    let (recorded, mut actions) = preview::compare(s, &rec, &in_plant, &parts);
                    for action in actions.iter_mut().filter(|a| a.what == Do::Conflict) {
                        let Some(part) = rec.parts.iter_mut().find(|p| p.aggregate == action.aggregate.code() && p.typical == action.typical && p.part == action.part) else { continue };
                        let Some(step) = parts
                            .iter()
                            .copied()
                            .find(|step| matches!(step, Step::Part {origin, ..} if origin.aggregate == action.aggregate && origin.typical == action.typical && origin.part == action.part))
                        else {
                            continue;
                        };
                        let sheet = kxmodel::SheetId::from_u32(part.sheet);
                        let Some(m) = s.sheet(sheet) else { continue };
                        if let Some(edits) = merge_articles(part, step, &m) {
                            for edit in edits {
                                s.apply(&edit)?;
                            }
                            part.script = step.fingerprint();
                            if let Step::Part { equipment, .. } = step {
                                part.equipment.clone_from(equipment);
                            }
                            // Keep the old drawing fingerprint so subsequent runs still protect the manual edit.
                            action.what = Do::KeepHandChange;
                        }
                    }
                    // removing and drawing again start by taking the old elements away
                    for a in &actions {
                        if matches!(a.what, Do::Remove | Do::Redraw) {
                            if let Some((_, p)) = recorded.iter().find(|(r, _)| (r.aggregate, r.typical.as_str(), r.part.as_str()) == (a.aggregate, a.typical.as_str(), a.part.as_str())) {
                                let sheet = kxmodel::SheetId::from_u32(p.sheet);
                                let ids: Vec<ElementId> = p.elements.iter().map(|e| ElementId::from_u32(*e)).filter(|e| s.sheet(sheet).is_some_and(|m| m.pos_of(*e).is_some())).collect();
                                if !ids.is_empty() {
                                    s.apply(&Edit::Delete { sheet, ids }).map_err(|e| EditError::Refused(e.to_string()))?;
                                }
                            }
                        }
                        if a.what == Do::Remove {
                            rec.parts.retain(|p| !(p.aggregate == a.aggregate.code() && p.typical == a.typical && p.part == a.part));
                        }
                    }
                    todo = parts
                        .iter()
                        .map(|p| {
                            let Step::Part { origin, .. } = p else { unreachable!() };
                            let what = actions
                                .iter()
                                .find(|a| (a.aggregate, a.typical.as_str(), a.part.as_str()) == (origin.aggregate, origin.typical.as_str(), origin.part.as_str()))
                                .map(|a| a.what)
                                .unwrap_or(Do::Draw);
                            (*p, what)
                        })
                        .collect();
                    out.actions = actions;
                } else {
                    out.actions = parts
                        .iter()
                        .filter_map(|p| {
                            if let Step::Part { origin, .. } = p {
                                Some(Action { aggregate: origin.aggregate, typical: origin.typical.clone(), part: origin.part.clone(), what: Do::Draw })
                            } else {
                                None
                            }
                        })
                        .collect();
                }

                for (step, what) in todo {
                    if !matches!(what, Do::Draw | Do::Redraw) {
                        continue;
                    }
                    if let Some(d) = draw_part(s, &base, &mut syms, step, &mut out.skipped)? {
                        drawn_now.push(d);
                    }
                }

                // where every drawn part comes from, kept with the project; a part drawn again replaces the old record
                for Drawn { origin, sheet, elements: ids, script, look } in &drawn_now {
                    let sheet = s.open_sheet(*sheet).ok_or_else(|| EditError::Refused(format!("Das Blatt {sheet} gibt es nicht.")))?.as_u32();
                    rec.parts.retain(|p| !(p.aggregate == origin.aggregate.code() && p.typical == origin.typical && p.part == origin.part));
                    rec.parts.push(kxkxp::file::GeneratedPart {
                        plant: owner.clone(),
                        equipment: parts
                            .iter()
                            .find_map(|step| match step {
                                Step::Part { origin: o, equipment, .. } if o == origin => Some(equipment.clone()),
                                _ => None,
                            })
                            .unwrap_or_default(),
                        aggregate: origin.aggregate.code(),
                        typical: origin.typical.clone(),
                        version: origin.version,
                        part: origin.part.clone(),
                        sheet,
                        elements: ids.iter().map(|i| i.as_u32()).collect(),
                        script: script.clone(),
                        drawn: look.clone(),
                    });
                }
                if !script.composition.connections.is_empty() {
                    let current = drawn_now.len();
                    drawn_now.extend(batch.previous.iter().filter(|d| script.composition.connections.iter().any(|c| c.ends.iter().any(|e| e.origin == d.origin))).cloned());
                    for link in &script.composition.connections {
                        if link.ends.iter().any(|e| batch.pending.contains(&e.plant)) {
                            continue;
                        }
                        if let Err(reason) = routes::route(s, &rec, link, syms.breaks.as_ref(), &mut drawn_now) {
                            out.skipped.push(format!("{} · {reason}", link.id));
                        }
                    }
                    for d in &drawn_now {
                        let Some(part) = rec.parts.iter_mut().find(|p| p.aggregate == d.origin.aggregate.code() && p.typical == d.origin.typical && p.part == d.origin.part) else { continue };
                        let before = part.elements.len();
                        for element in &d.elements {
                            if !part.elements.contains(&element.as_u32()) {
                                part.elements.push(element.as_u32());
                            }
                        }
                        if before != part.elements.len() {
                            let sheet = s.sheet(kxmodel::SheetId::from_u32(part.sheet)).ok_or_else(|| EditError::Refused("Blatt fehlt.".into()))?;
                            if let Now::There(fingerprint) = look(&sheet, &part.elements.iter().copied().map(ElementId::from_u32).collect::<Vec<_>>()) {
                                part.drawn = fingerprint;
                            }
                        }
                    }
                    drawn_now.truncate(current);
                }
                // Only an unambiguous field placement of the same aggregate may become a master.
                let mut model = s.plant().clone();
                for step in &script.steps {
                    let Step::Part { what: PartKind::Symbol { .. }, origin, sheet, .. } = step else { continue };
                    if !drawn_now.iter().any(|p| p.origin.aggregate == origin.aggregate) {
                        continue;
                    }
                    let Some(symbol) = rec.parts.iter().find(|p| p.aggregate == origin.aggregate.code() && p.part == origin.part && p.typical == origin.typical) else { continue };
                    let Some(view) = s.open_sheet(*sheet).and_then(|id| s.sheet(id)).and_then(|m| m.devices.iter().find(|d| symbol.elements.contains(&d.id.as_u32())).and_then(|d| d.placement)) else {
                        continue;
                    };
                    if !drawn_now.iter().any(|p| p.origin == *origin) && s.devices().placement(view).is_some_and(|v| v.master.is_some()) {
                        continue;
                    }
                    let mut masters = Vec::new();
                    for part in rec.parts.iter().filter(|p| p.aggregate == origin.aggregate.code() && p.part != origin.part) {
                        if let Some(m) = s.sheet(kxmodel::SheetId::from_u32(part.sheet)) {
                            masters.extend(m.devices.iter().filter(|d| d.class.is_field() && part.elements.contains(&d.id.as_u32())).filter_map(|d| d.placement));
                        }
                    }
                    match masters.as_slice() {
                        [master] => {
                            crate::plant::principle_marks::link_native(s, &mut model, *sheet, view, *master).map_err(EditError::Refused)?;
                        }
                        [] => out.skipped.push(format!("{} · Querverweis ohne Feldgerät.", origin.aggregate.code())),
                        _ => out.skipped.push(format!("{} · Feldgerät für Querverweis nicht eindeutig.", origin.aggregate.code())),
                    }
                }
                s.set_plant(model);
                s.set_generated(Some(rec).filter(|r| !r.parts.is_empty() || !r.sheets.is_empty() || !r.views.is_empty()));
                Ok(drawn_now)
            },
            |s, drawn| {
                if drawn.is_empty() {
                    return;
                }
                let mut rec = s.generated().cloned().unwrap_or_default();
                for d in drawn {
                    let Some(id) = s.open_sheet(d.sheet) else { continue };
                    let Some(m) = s.sheet(id) else { continue };
                    if let Now::There(l) = look(&m, &d.elements) {
                        if let Some(p) = rec.parts.iter_mut().find(|p| p.aggregate == d.origin.aggregate.code() && p.typical == d.origin.typical && p.part == d.origin.part) {
                            p.drawn = l;
                        }
                    }
                }
                s.set_generated(Some(rec));
            },
        );
        out.drawn = done.map_err(|e| format!("Nicht möglich: {}", String::from(e)))?.value;
        if !batch.pending.is_empty() && !script.composition.connections.is_empty() {
            batch.previous.extend(out.drawn.iter().filter(|d| script.composition.connections.iter().any(|c| c.ends.iter().any(|e| e.origin == d.origin))).cloned());
        }
        self.view.clear_selection();
        self.doc.touch_all();
        Ok(out)
    }
}

/// Draws one part of the script on its sheet: the kit or the field feeder, then its texts and article. Parts of another
/// kind are named in `skipped`.
fn draw_part<S: kxmodel::edit::Schematic + ?Sized>(
    s: &mut S,
    base: &kxsdk::api::standard::sheet_layout::Aufbau,
    syms: &mut Prepared,
    step: &Step,
    skipped: &mut Vec<String>,
) -> Result<Option<Drawn>, EditError> {
    let Step::Part { sheet, x, what, texts, article, origin, equipment, .. } = step else { return Ok(None) };
    let id = s.open_sheet(*sheet).ok_or_else(|| EditError::Refused(format!("Das Blatt {sheet} gibt es nicht.")))?;
    let m = s.sheet(id).ok_or_else(|| EditError::Refused(format!("Das Blatt {sheet} gibt es nicht.")))?;
    let page = base.for_page(&m);
    let line = page.y(&m.header, Band::Terminals);
    let part = match what {
        PartKind::Kit { name } => Part::Kit(super::kit_index(name).ok_or_else(|| EditError::Refused(format!("Paket «{name}» gibt es nicht.")))?),
        PartKind::Feeder { device } => Part::Feeder(device.clone()),
        other => {
            let elements = match other {
                PartKind::Macro { file } => {
                    let mut d = syms.drawings.get(file).ok_or_else(|| EditError::Refused(format!("Zeichnung {file} fehlt.")))?.clone();
                    for (key, value) in texts {
                        d.set_text(key, value);
                    }
                    let b = d.bbox().ok_or_else(|| EditError::Refused(format!("Zeichnung {file} ist leer.")))?;
                    kxsdk::api::wiring::drawing::place_drawing(s, id, &d, [x - b[0], line - b[1]]).objects
                }
                PartKind::Symbol { symbol, at, aggregate_code, .. } => {
                    let def = kxsdk::api::principle::typical::company_symbol(symbol).ok_or_else(|| EditError::Refused(format!("Symbol {symbol} fehlt.")))?;
                    let tag = (!aggregate_code.is_empty()).then_some(aggregate_code.as_str());
                    let ids = kxsdk::api::ops::place(s, *sheet, &def, [x + at[0], line + at[1]], tag)?;
                    set_device_texts(s, id, (&ids, aggregate_code), texts, article, origin, skipped)?;
                    ids
                }
                _ => unreachable!(),
            };
            if elements.is_empty() {
                return Err(EditError::Refused(format!("Baustein {} ist leer.", origin.part)));
            }
            let drawn = s.sheet(id).map(|m| look(&m, &elements));
            let Some(Now::There(fingerprint)) = drawn else {
                return Err(EditError::Refused("Baustein nicht lesbar.".into()));
            };
            return Ok(Some(Drawn { origin: origin.clone(), sheet: *sheet, elements, script: step.fingerprint(), look: fingerprint }));
        }
    };
    let layout =
        Layout { line, bands: page.bands_at(&m.header, line), protect: base.is_learned(Band::Protect).then(|| page.y(&m.header, Band::Protect)), x: *x, right: m.header.frame[0] + m.header.frame[2] };
    let list = [group::Typical { name: origin.part.clone(), parts: vec![part] }];
    let placed = group::build_group(s, *sheet, &layout, &list, syms).map_err(EditError::Refused)?;
    if let Some(e) = placed.errors.first() {
        return Err(EditError::Refused(e.clone()));
    }
    if !placed.no_room.is_empty() {
        return Err(EditError::Refused(format!("Auf Blatt {sheet} ist bei {} kein Platz mehr.", origin.aggregate.code())));
    }
    let tag = placed.placed.iter().flat_map(|(_, p)| p).map(|p| p.device_tag.clone()).find(|t| !t.is_empty()).unwrap_or_default();
    let elements: Vec<ElementId> = placed.placed.into_iter().flat_map(|(_, p)| p).flat_map(|p| p.objects).collect();
    set_device_texts(s, id, (&elements, &tag), texts, article, origin, skipped)?;
    if !equipment.is_empty() {
        let current = s.sheet(id).ok_or(EditError::NoSheet(id))?;
        for dev in current.devices.iter().filter(|d| elements.contains(&d.id)) {
            let Some(key) = equipment_key(dev.class, dev.role) else { continue };
            if let Some(article) = equipment.get(key) {
                s.apply(&Edit::SetArticle { sheet: id, device: dev.id, article: article.clone() })?;
            }
        }
    }
    let look = s.sheet(id).map(|m| match look(&m, &elements) {
        Now::There(l) => l,
        Now::Gone => String::new(),
    });
    Ok(Some(Drawn { origin: origin.clone(), sheet: *sheet, elements, script: step.fingerprint(), look: look.unwrap_or_default() }))
}
