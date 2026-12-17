//! Drawing the script of a plant: the sheets it needs, and its kits and field feeders on them, as one undo step.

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
    /// regenerating: what was done with every part, and why it was left as it is
    pub actions: Vec<Action>,
}

/// What a field feeder needs: its pins with their offsets and its symbols.
type FeederSyms = (Vec<(String, [f64; 2])>, FieldSyms);

/// The library symbols the script needs, read before anything is drawn so that nothing is drawn halfway.
struct Prepared {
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
    tag: &str,
    texts: &BTreeMap<String, String>,
    article: &str,
    origin: &Origin,
    skipped: &mut Vec<String>,
) -> Result<(), EditError> {
    if texts.is_empty() && article.is_empty() {
        return Ok(());
    }
    let device = s.sheet(sheet).and_then(|m| m.devices.iter().find(|d| !tag.is_empty() && d.tag() == tag).map(|d| d.id));
    let Some(device) = device else {
        skipped.push(format!("{} {}: das Gerät für Texte und Artikel wurde nicht gefunden.", origin.aggregate.code(), origin.part));
        return Ok(());
    };
    let mut apply = |e: Edit| s.apply(&e).map(|_| ()).map_err(|e| EditError::Refused(e.to_string()));
    for (name, text) in texts {
        match device_field(name) {
            Some(field) => apply(Edit::SetDeviceText { sheet, device, field, text: text.clone() })?,
            None => skipped.push(format!("{} {}: das Textfeld «{name}» gibt es am Gerät nicht.", origin.aggregate.code(), origin.part)),
        }
    }
    if !article.is_empty() {
        apply(Edit::SetArticle { sheet, device, article: article.to_string() })?;
    }
    Ok(())
}

impl Workspace {
    fn prepare_symbols(&mut self, script: &kxsdk::api::plant::generate::Script) -> Result<Prepared, String> {
        let mut p = Prepared { kits: BTreeMap::new(), feeders: BTreeMap::new(), breaks: None, rail_sets: crate::base::settings::ELECTRICAL_RAIL_SETS.value_in(&self.doc) };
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
                _ => {}
            }
        }
        Ok(p)
    }

    /// Draws plant `plant`: its sheets and the kits and field feeders of its typicals, in one undo step. Parts of
    /// another kind are named in the result and left to the planner.
    pub fn engineering_generate(&mut self, plant: &str) -> Result<Generated, String> {
        self.generate_run(plant, false)
    }

    /// Draws plant `plant` again next to the planner's hand work: parts the model now asks for are drawn, parts only the
    /// generator's side changed are drawn again, parts the model no longer asks for and nobody touched are removed;
    /// what the planner changed or deleted stays, and a part both changed stays and is reported. One undo step.
    pub fn engineering_regenerate(&mut self, plant: &str) -> Result<Generated, String> {
        self.generate_run(plant, true)
    }

    /// Numbers of the sheets the generator made.
    fn generated_numbers(&mut self) -> Vec<i64> {
        let Some(k) = self.doc.kloxy.as_mut() else { return Vec::new() };
        let ids: Vec<u32> = k.generated().map(|g| g.sheets.clone()).unwrap_or_default();
        k.sheets().into_iter().filter(|i| k.open_sheet(i.number).is_some_and(|id| ids.contains(&id.as_u32()))).map(|i| i.number).collect()
    }

    fn generate_run(&mut self, plant: &str, again: bool) -> Result<Generated, String> {
        if !self.doc.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        self.doc.proposal.guard()?;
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
        let in_plant: Vec<String> = self.doc.objects_project().map(|p| p.aggregates_of_plant(plant).into_iter().map(|a| a.code()).collect()).unwrap_or_default();

        if !again && self.doc.kloxy.as_ref().and_then(|k| k.generated()).is_some_and(|g| g.parts.iter().any(|p| in_plant.contains(&p.aggregate))) {
            return Err(format!("Die Anlage {plant} ist schon erzeugt. Neu erzeugen führt die Handänderungen mit."));
        }
        let mut out = Generated { gaps: script.gaps.clone(), ..Default::default() };
        let done = self.doc.edit_kloxy(first, false, |s| {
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
                let mine: Vec<kxkxp::file::GeneratedPart> = rec.parts.iter().filter(|p| in_plant.contains(&p.aggregate)).cloned().collect();
                let recorded: Vec<(Recorded, kxkxp::file::GeneratedPart)> = mine
                    .into_iter()
                    .filter_map(|p| {
                        let aggregate = ObjectId::from_code(&p.aggregate)?;
                        Some((Recorded { aggregate, typical: p.typical.clone(), part: p.part.clone(), script: p.script.clone(), drawn: p.drawn.clone() }, p))
                    })
                    .collect();
                let wanted: Vec<Wanted> = parts
                    .iter()
                    .filter_map(|p| {
                        if let Step::Part { origin, .. } = p {
                            Some(Wanted { aggregate: origin.aggregate, typical: origin.typical.clone(), part: origin.part.clone(), script: p.fingerprint() })
                        } else {
                            None
                        }
                    })
                    .collect();
                let mut looks: BTreeMap<(ObjectId, String, String), Now> = BTreeMap::new();
                for (r, p) in &recorded {
                    let elements: Vec<ElementId> = p.elements.iter().map(|e| ElementId::from_u32(*e)).collect();
                    let now = s.sheet(kxmodel::SheetId::from_u32(p.sheet)).map(|m| look(&m, &elements)).unwrap_or(Now::Gone);
                    looks.insert((r.aggregate, r.typical.clone(), r.part.clone()), now);
                }
                let actions =
                    decide(&recorded.iter().map(|(r, _)| r.clone()).collect::<Vec<_>>(), &wanted, &|r| looks.get(&(r.aggregate, r.typical.clone(), r.part.clone())).cloned().unwrap_or(Now::Gone));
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
            out.drawn = drawn_now;
            s.set_generated(Some(rec).filter(|r| !r.parts.is_empty() || !r.sheets.is_empty()));
            Ok(())
        });
        done.map_err(|e| format!("Nicht möglich: {}", String::from(e)))?;
        // the follow-up of the step (numbering by path, terminals) has run: what the parts look like now is what the next
        // generation compares with, in the same undo step
        let drawn = out.drawn.clone();
        if !drawn.is_empty() {
            let fixed = self.doc.edit_kloxy(first, true, |s| {
                let mut rec = s.generated().cloned().unwrap_or_default();
                for d in &drawn {
                    let Some(id) = s.open_sheet(d.sheet) else { continue };
                    let Some(m) = s.sheet(id) else { continue };
                    if let Now::There(l) = look(&m, &d.elements) {
                        if let Some(p) = rec.parts.iter_mut().find(|p| p.aggregate == d.origin.aggregate.code() && p.typical == d.origin.typical && p.part == d.origin.part) {
                            p.drawn = l;
                        }
                    }
                }
                s.set_generated(Some(rec));
                Ok(())
            });
            fixed.map_err(|e| format!("Nicht möglich: {}", String::from(e)))?;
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
    let Step::Part { sheet, x, what, texts, article, origin, .. } = step else { return Ok(None) };
    let part = match what {
        PartKind::Kit { name } => Part::Kit(super::kit_index(name).ok_or_else(|| EditError::Refused(format!("Paket «{name}» gibt es nicht.")))?),
        PartKind::Feeder { device } => Part::Feeder(device.clone()),
        other => {
            skipped.push(format!("{} {}: {} wird vom Generator noch nicht gezeichnet.", origin.aggregate.code(), origin.part, other.target()));
            return Ok(None);
        }
    };
    let id = s.open_sheet(*sheet).ok_or_else(|| EditError::Refused(format!("Das Blatt {sheet} gibt es nicht.")))?;
    let m = s.sheet(id).ok_or_else(|| EditError::Refused(format!("Das Blatt {sheet} gibt es nicht.")))?;
    let page = base.for_page(&m);
    let line = page.y(&m.header, Band::Terminals);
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
    set_device_texts(s, id, &tag, texts, article, origin, skipped)?;
    let look = s.sheet(id).map(|m| match look(&m, &elements) {
        Now::There(l) => l,
        Now::Gone => String::new(),
    });
    Ok(Some(Drawn { origin: origin.clone(), sheet: *sheet, elements, script: step.fingerprint(), look: look.unwrap_or_default() }))
}
