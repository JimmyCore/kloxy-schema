//! Drawing the script of a plant: the sheets it needs, and its kits and field feeders on them, as one undo step.

use super::kits::kit_symbols;
use crate::workspace::Workspace;
use kxcatalog::PartKind;
use kxmodel::edit::{EditError, SheetEdit};
use kxmodel::form::SheetType;
use kxmodel::ElementId;
use kxsdk::plant::generate::{Gap, Origin, Step};
use kxsdk::standard::sheet_layout::Band;
use kxsdk::standard::sheet_structure::SheetRole;
use kxsdk::wiring::feeder::{self, FieldSyms};
use kxsdk::wiring::group::{self, Layout, Part};
use kxsdk::wiring::kits::{BreakSyms, KitSyms, KITS};
use serde::Serialize;
use std::collections::BTreeMap;

/// What generating a plant drew.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Generated {
    /// numbers of the sheets that were made
    pub sheets: Vec<i64>,
    /// what was drawn: where it comes from and its objects
    pub drawn: Vec<(Origin, Vec<ElementId>)>,
    /// parts that cannot be drawn by the generator yet, one line each
    pub skipped: Vec<String>,
    /// placeholders the model could not fill
    pub gaps: Vec<Gap>,
}

/// The library symbols the script needs, read before anything is drawn so that nothing is drawn halfway.
struct Prepared {
    kits: BTreeMap<usize, KitSyms>,
    feeders: BTreeMap<String, (Vec<(String, [f64; 2])>, FieldSyms)>,
    breaks: Option<BreakSyms>,
    rail_sets: Vec<kxsdk::wiring::kits::RailSet>,
}

impl group::Symbols for Prepared {
    fn kit(&mut self, k: usize, _: &kxsdk::wiring::kits::KitGeometry) -> Result<KitSyms, String> {
        self.kits.get(&k).cloned().ok_or_else(|| format!("{}: Symbole nicht vorbereitet.", KITS[k].name))
    }
    fn feeder(&mut self, device: &str) -> Result<(Vec<(String, [f64; 2])>, FieldSyms), String> {
        self.feeders.get(device).cloned().ok_or_else(|| format!("{device}: Symbole nicht vorbereitet."))
    }
    fn breaks(&mut self) -> Result<BreakSyms, String> {
        self.breaks.clone().ok_or_else(|| "Keine Unterbrechungsstellen (Verweis < / >) in der Bibliothek gefunden.".to_string())
    }
    fn rail_sets(&mut self) -> Vec<kxsdk::wiring::kits::RailSet> {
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

impl Workspace {
    fn prepare_symbols(&mut self, script: &kxsdk::plant::generate::Script) -> Result<Prepared, String> {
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
                    let mut load = |path: &std::path::Path| self.doc.book.symbol(path).map(|d| kxsdk::ops::symbol(&d)).ok_or_else(|| format!("Symbol {} ist defekt.", path.display()));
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
        if !self.doc.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        self.doc.proposal.guard()?;
        let script = self.engineering_script_checked(plant)?;
        let mut syms = self.prepare_symbols(&script)?;
        let base = self.sheet_layout(self.doc.page_nums().first().copied().unwrap_or(1));
        let assigned = self.doc.assigned_form_defs();
        let first = script.steps.iter().find_map(|s| if let Step::Sheet { number, .. } = s { Some(*number) } else { None }).ok_or("Die Anlage hat nichts zu zeichnen.")?;

        let mut out = Generated { gaps: script.gaps.clone(), ..Default::default() };
        let done = self.doc.edit_plant(first, false, |s, _| {
            for step in &script.steps {
                match step {
                    Step::Sheet { number, title, role, template, .. } => {
                        if !template.is_empty() {
                            return Err(EditError::Refused(format!("Die Blattvorlage «{template}» wird noch nicht gelesen: in der Blattstruktur leer lassen.")));
                        }
                        let want = sheet_type(*role);
                        let form = match assigned.iter().find(|(t, _)| *t == want) {
                            Some((_, f)) => f.clone().map_err(EditError::Refused)?,
                            None => {
                                let model = kxsdk::standard::sheet_layout::model_sheet(s, *number);
                                let id = s.open_sheet(model).ok_or_else(|| EditError::Refused("Kein Blatt als Vorbild für die Form.".into()))?;
                                s.form_definition(id).ok_or_else(|| EditError::Refused("Das Vorbild hat keine Form.".into()))?
                            }
                        };
                        s.apply_sheet(&SheetEdit::Add { number: *number, title: title.clone(), form }).map_err(|e| EditError::Refused(String::from(e)))?;
                        out.sheets.push(*number);
                    }
                    Step::Part { sheet, x, what, origin, .. } => {
                        let part = match what {
                            PartKind::Kit { name } => Part::Kit(super::kit_index(name).ok_or_else(|| EditError::Refused(format!("Paket «{name}» gibt es nicht.")))?),
                            PartKind::Feeder { device } => Part::Feeder(device.clone()),
                            other => {
                                out.skipped.push(format!("{} {}: {} wird vom Generator noch nicht gezeichnet.", origin.aggregate.code(), origin.part, other.target()));
                                continue;
                            }
                        };
                        let id = s.open_sheet(*sheet).ok_or_else(|| EditError::Refused(format!("Das Blatt {sheet} gibt es nicht.")))?;
                        let m = s.sheet(id).ok_or_else(|| EditError::Refused(format!("Das Blatt {sheet} gibt es nicht.")))?;
                        let page = base.for_page(&m);
                        let line = page.y(&m.header, Band::Terminals);
                        let layout = Layout {
                            line,
                            bands: page.bands_at(&m.header, line),
                            protect: base.is_learned(Band::Protect).then(|| page.y(&m.header, Band::Protect)),
                            x: *x,
                            right: m.header.frame[0] + m.header.frame[2],
                        };
                        let list = [group::Typical { name: origin.part.clone(), parts: vec![part] }];
                        let placed = group::build_group(s, *sheet, &layout, &list, &mut syms).map_err(EditError::Refused)?;
                        if let Some(e) = placed.errors.first() {
                            return Err(EditError::Refused(e.clone()));
                        }
                        if !placed.no_room.is_empty() {
                            return Err(EditError::Refused(format!("Auf Blatt {sheet} ist bei {} kein Platz mehr.", origin.aggregate.code())));
                        }
                        let ids = placed.placed.into_iter().flat_map(|(_, p)| p).flat_map(|p| p.objects).collect();
                        out.drawn.push((origin.clone(), ids));
                    }
                }
            }
            Ok(())
        });
        done.map_err(|e| format!("Nicht möglich: {}", String::from(e)))?;
        self.view.clear_selection();
        self.doc.touch_all();
        Ok(out)
    }

    fn engineering_script_checked(&self, plant: &str) -> Result<kxsdk::plant::generate::Script, String> {
        self.doc.engineering_script(plant)
    }
}
