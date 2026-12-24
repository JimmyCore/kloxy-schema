//! Edits on the open project: an operation runs as one undo step.

use super::{Document, Workspace};
use kxmodel::edit::{Book, EditError, History, Schematic, Store, Undo};

#[derive(Clone, Copy, PartialEq)]
enum Join {
    New,
    Compact,
    Append,
}

/// Undo and redo steps of a kloxy project, as its store records them, each with its number (see
/// [`Document::step_mark`]).
#[derive(Default)]
pub(crate) struct KloxySteps {
    pub(super) undo: Vec<(u64, kxkxp::history::Chain)>,
    pub(super) redo: Vec<(u64, kxkxp::history::Chain)>,
    /// changed since the last save (an undo back to the saved state counts as a change)
    pub(super) dirty: bool,
    /// the changes of the project file that belong to a step, by its number
    pub(super) project: std::collections::HashMap<u64, Vec<kxproject::Delta>>,
    /// the project file a step made, by the number of the step
    pub(super) created: std::collections::HashMap<u64, std::path::PathBuf>,
}

impl KloxySteps {
    /// The redo steps go (a new change was made); the project changes they held go with them.
    pub(super) fn forget_redo(&mut self) {
        for (id, _) in self.redo.drain(..) {
            self.project.remove(&id);
            self.created.remove(&id);
        }
    }
}

/// What an edit gave, and how many elements it changed.
pub struct Edited<T> {
    pub value: T,
    pub changed: usize,
    /// the edit left an undo step (of the schematic, or the joined one it was added to)
    pub stepped: bool,
}

impl Document {
    /// Is there a step to undo?
    pub fn can_undo(&self) -> bool {
        !self.kloxy_steps.undo.is_empty()
    }

    /// Is there a step to redo?
    pub fn can_redo(&self) -> bool {
        !self.kloxy_steps.redo.is_empty()
    }

    /// Has the open schematic changed since it was opened or saved? A change of the project records alone counts.
    pub fn is_dirty(&self) -> bool {
        self.kloxy_steps.dirty
    }

    /// Number of the top undo step of a kloxy project, 0 without one.
    pub(crate) fn kloxy_mark(&self) -> u64 {
        self.kloxy_steps.undo.last().map(|s| s.0).unwrap_or(0)
    }

    /// A kloxy project changed outside an undo step (the AI's proposal): it counts as unsaved.
    pub(crate) fn kloxy_changed(&mut self) {
        self.kloxy_steps.dirty = true;
    }

    /// What a discarded proposal leaves of the unsaved state of a kloxy project: as it was when the proposal began,
    /// unless the user did something since.
    pub(crate) fn kloxy_unchanged_since(&mut self, step: u64, unsaved: bool) {
        if self.kloxy.is_some() && self.kloxy_mark() == step {
            self.kloxy_steps.dirty = unsaved;
        }
    }

    /// The top step made the project file `file`; a new change, so the redo steps go.
    pub(crate) fn kloxy_steps_created(&mut self, step: u64, file: &std::path::Path) {
        self.kloxy_steps.forget_redo();
        self.kloxy_steps.created.insert(step, file.to_path_buf());
    }

    /// Forgets the step an undo just put on the redo list of a kloxy project.
    pub(super) fn drop_kloxy_redo(&mut self) {
        self.kloxy_steps.redo.pop();
    }

    /// Takes back the last step of a kloxy project as if it never happened, without a redo entry: a later part of the
    /// command that made it failed.
    pub(crate) fn rollback_kloxy(&mut self) {
        let (Some(k), Some((_, step))) = (self.kloxy.as_mut(), self.kloxy_steps.undo.pop()) else { return };
        step.revert(k);
        self.kloxy_steps.dirty = true;
        self.navs += 1;
        self.touch_all();
    }

    /// Writes the kloxy project; the undo history stays.
    pub(super) fn save_kloxy(&mut self) -> Result<(), String> {
        let k = self.kloxy.as_mut().ok_or("Kein Schema geöffnet")?;
        k.folder.save().map_err(|e| e.to_string())?;
        self.kloxy_saved();
        Ok(())
    }

    /// The kloxy project was written (saving, saving as): nothing is unsaved.
    pub(super) fn kloxy_saved(&mut self) {
        self.kloxy_steps.dirty = false;
        self.delete_project_files_gone();
        self.gen += 1;
    }

    /// Runs `f` on the open schematic as one undo step for page `page`. A refused edit, or one that changed nothing,
    /// leaves no step; a refused edit is taken back whole. Tagging by path follows in the same step.
    pub fn edit<T>(&mut self, page: i64, f: impl FnOnce(&mut dyn Schematic) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        self.edit_joined(page, false, f)
    }

    pub(crate) fn edit_text(&mut self, page: i64, id: kxmodel::ElementId, text: &str) -> Result<(), EditError> {
        let titles = self.kloxy.as_ref().map(|k| kxsdk::api::plant::sheets::page_functions(k, page));
        let prior = self.gen;
        self.edit_geometry(page, |s| kxsdk::api::ops::set_text(s, page, id, text))?;
        if let Some(before) = titles {
            if self.gen == prior + 1 && self.kloxy_steps.undo.last().and_then(|(_, chain)| chain.local_text_page()) == Some(page) {
                self.retain_text_reports(page, &before, self.navs);
            }
        }
        Ok(())
    }

    /// [`Document::edit`]; with `join` the edit becomes part of the last undo step (a key held down).
    pub fn edit_joined<T>(&mut self, page: i64, join: bool, f: impl FnOnce(&mut dyn Schematic) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        self.edit_kloxy(page, join, |k| f(k))
    }

    /// [`Document::edit`] for what reads looks as well (the principle domain): the closure gets the store with them.
    pub fn edit_sync<T>(&mut self, page: i64, f: impl FnOnce(&mut dyn kxsdk::api::sync::SyncStore) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        self.edit_kloxy(page, false, |k| f(k))
    }

    /// [`Document::edit_sync`] with the plant model too, and `join` as in [`Document::edit_joined`]. The model stays
    /// changed only if the edit is not refused; it is part of the undo step. The aggregates of the model belong to the
    /// project: what the edit does to them is written there, with the step (the plant model of the schematic keeps
    /// the rest).
    pub fn edit_plant<T>(&mut self, page: i64, join: bool, f: impl FnOnce(&mut dyn kxsdk::api::sync::SyncStore, &mut kxmodel::PlantModel) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        self.edit_plant_moving(page, join, false, f)
    }

    /// [`Document::edit_plant`]; with `move_kept` the aggregates the schematic itself still keeps move to the project
    /// even if the edit does not change any aggregate (else they move with the first change of one).
    pub(crate) fn edit_plant_moving<T>(
        &mut self,
        page: i64,
        join: bool,
        move_kept: bool,
        f: impl FnOnce(&mut dyn kxsdk::api::sync::SyncStore, &mut kxmodel::PlantModel) -> Result<T, EditError>,
    ) -> Result<Edited<T>, EditError> {
        let mut view = self.plant_model().map(std::borrow::Cow::into_owned).unwrap_or_default();
        let before = view.aggregates.clone();
        let schematic = self.project.as_ref().map(|l| l.schematic);
        let mut objects = match &self.project {
            Some(l) => l.project.clone(),
            None => self.own_objects().map_err(EditError::Refused)?,
        };
        let waits = schematic.is_some() && self.proposal.project_work_waits();
        let mut deltas = Vec::new();
        let done = self.edit_kloxy(page, join, |k| {
            let value = f(k, &mut view)?;
            let after = std::mem::take(&mut view.aggregates);
            if after != before || (move_kept && !k.plant().aggregates.is_empty()) {
                if waits {
                    return Err(EditError::Refused(super::proposal_slot::PROPOSAL_OPEN.into()));
                }
                deltas = objects.put_aggregates(schematic, &before, &after).map_err(|e| EditError::Refused(e.to_string()))?;
                if schematic.is_none() {
                    k.set_own_objects(crate::docs::engineering::own_text(&objects));
                }
            } else {
                // nothing changed them: what the schematic keeps stays with it
                view.aggregates = k.plant().aggregates.clone();
            }
            k.set_plant(view);
            Ok(value)
        })?;
        if schematic.is_some() && !deltas.is_empty() {
            self.install_project(objects, deltas, done.stepped).map_err(EditError::Refused)?;
        }
        Ok(done)
    }

    /// [`Document::edit`] for the sheets a list was written to: the closure gets the sheets of the last run (`key`) and
    /// gives the sheets it used, which are kept as the new run. The marks are part of the step (the project record).
    pub fn edit_tables(
        &mut self,
        key: &str,
        f: impl FnOnce(&mut dyn kxmodel::edit::Schematic, &[kxmodel::SheetId]) -> Result<Vec<kxmodel::SheetId>, EditError>,
    ) -> Result<Edited<Vec<i64>>, EditError> {
        self.edit_kloxy(0, false, |k| {
            let ids = k.table_sheets(key);
            let used = f(k, &ids)?;
            k.set_table_sheets(key, &used);
            Ok(kxdocs::lists::numbers_of(k, &used))
        })
    }

    /// [`Document::edit_joined`] on the kloxy project, for what only it can do (pasting its own clip).
    pub fn edit_kloxy<T>(&mut self, page: i64, join: bool, f: impl FnOnce(&mut kxkxp::store::Project) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        self.edit_with_tags(page, join, f, |_, _| {})
    }

    /// Follow-up changes append a delta to the same command. Replaying the previous
    /// delta just to obtain a mark would discard every cached sheet model.
    pub(crate) fn edit_follow<T>(&mut self, page: i64, f: impl FnOnce(&mut kxkxp::store::Project) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        self.transaction(page, Join::Append, true, f, |_, _| {})
    }

    /// Record generated fingerprints after tagging and validation, inside the same undo step.
    pub(crate) fn edit_with_tags<T>(
        &mut self,
        page: i64,
        join: bool,
        f: impl FnOnce(&mut kxkxp::store::Project) -> Result<T, EditError>,
        after: impl FnOnce(&mut kxkxp::store::Project, &T),
    ) -> Result<Edited<T>, EditError> {
        self.transaction(page, if join { Join::Compact } else { Join::New }, true, f, after)
    }

    /// Redrawing graphics and moving provisional objects must leave all existing tags alone.
    pub(crate) fn edit_geometry<T>(&mut self, page: i64, f: impl FnOnce(&mut dyn Schematic) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        self.transaction(page, Join::New, false, |k| f(k), |_, _| {})
    }

    pub(crate) fn check_graphic_change(&self, page: i64, device: kxmodel::ElementId) -> Result<(), EditError> {
        let Some(link) = self.project.as_ref() else { return Ok(()) };
        let member = link.project.objects().schematics.get(link.schematic).ok_or_else(|| EditError::Refused("Projektzuordnung fehlt.".into()))?;
        if member.article_mappings.is_empty() {
            return Ok(());
        }
        let Some(placement) = self.model(page).and_then(|m| m.device_of(device).and_then(|d| d.placement)) else { return Ok(()) };
        if member.article_mappings.iter().any(|m| m.placement == placement || m.principle.as_ref().is_some_and(|v| v.placement == placement)) {
            return Err(EditError::Refused("Grafik ist an eine geprüfte Artikelzuordnung gebunden. Zuerst die Zuordnung prüfen.".into()));
        }
        Ok(())
    }

    /// A graphics-only change must never renumber the circuit.
    pub fn redraw_graphic(&mut self, page: i64, device: kxmodel::ElementId, definition: &kxmodel::symbol::SymbolDefinition) -> Result<(), EditError> {
        self.check_graphic_change(page, device)?;
        if let Some(existing) = self.kloxy.as_ref().and_then(|k| k.folder.data.symbols.iter().find(|s| s.name.eq_ignore_ascii_case(&definition.id))) {
            if existing.definition.as_ref() != Some(definition) {
                return Err(EditError::Refused("Diese Symbolkennung hat im Projekt bereits eine andere Definition. Bitte eine eigene Kennung wählen.".into()));
            }
        }
        self.edit_geometry(page, |s| kxsdk::api::ops::redraw(s, page, device, definition)).map(|_| ())
    }

    fn transaction<T>(
        &mut self,
        page: i64,
        join: Join,
        number_by_path: bool,
        f: impl FnOnce(&mut kxkxp::store::Project) -> Result<T, EditError>,
        after: impl FnOnce(&mut kxkxp::store::Project, &T),
    ) -> Result<Edited<T>, EditError> {
        self.ensure_follow_base();
        let frozen = !number_by_path || self.tags_frozen();
        let keep = std::mem::take(&mut self.keep_tags);
        let k = self.kloxy.as_mut().ok_or_else(|| EditError::Refused("Kein Schema geöffnet.".into()))?;
        // the joined step is taken back for the mark and brought again: the new step holds both
        let joined = if join == Join::Compact { self.kloxy_steps.undo.pop() } else { None };
        if let Some((_, prev)) = &joined {
            prev.revert(k);
        }
        let mark = k.mark();
        if let Some((_, prev)) = &joined {
            prev.apply(k);
        }
        // what the edit alone does: an edit that does nothing leaves the joined step as it was
        let own_mark = joined.as_ref().map(|_| k.mark());
        let sheet = k.open_sheet(page);
        let was = sheet.and_then(|id| k.sheet(id));
        // the rule as the edit leaves it (an edit may mark a tag as fixed)
        let mut renamed = Vec::new();
        for number in keep {
            k.set_tag_fixed(kxmodel::DeviceId::from_i64(number), true);
        }
        k.begin_placements();
        let done = f(k)
            .and_then(|value| {
                if join == Join::Append && k.since(&mark).is_empty() {
                    return Ok(value);
                }
                let rule = k.folder.data.project.path_tags.clone().filter(|r| !frozen && !r.off);
                self.tag_passes += 1;
                tag_by_path(k, rule.as_ref()).map(|r| {
                    renamed = r.renamed;
                    value
                })
            })
            .and_then(|value| {
                kloxy_rules(k, page, sheet, was.as_deref()).map(|_| {
                    after(k, &value);
                    value
                })
            });
        k.end_placements();
        let value = match done {
            Ok(value) => value,
            Err(e) => {
                k.rewind(own_mark.unwrap_or(mark));
                if let Some(prev) = joined {
                    self.kloxy_steps.undo.push(prev);
                }
                return Err(e);
            }
        };
        let step = k.since(&mark);
        let does_nothing = own_mark.is_some_and(|m| k.since(&m).is_empty());
        let changed = if does_nothing { 0 } else { step.changes().len() };
        let stepped = !step.is_empty() && !does_nothing;
        if stepped {
            let local = step.local_text_page();
            if let Some((_, chain)) = self.kloxy_steps.undo.last_mut().filter(|_| join == Join::Append) {
                chain.0.push(step);
            } else {
                let id = match &joined {
                    Some((id, _)) => *id,
                    None => {
                        self.step_seq += 1;
                        self.step_seq
                    }
                };
                self.kloxy_steps.undo.push((id, step.into()));
            }
            self.kloxy_steps.forget_redo();
            self.kloxy_steps.dirty = true;
            self.follow.tag_renames.extend(renamed);
            if let Some(page) = local {
                self.touch(page);
            } else {
                self.touch_all();
            }
        } else if let Some(prev) = joined {
            self.kloxy_steps.undo.push(prev);
        }
        Ok(Edited { value, changed, stepped })
    }
}

/// Tagging by path after an edit on a kloxy project, when the project has the rule.
pub(super) fn tag_by_path(k: &mut kxkxp::store::Project, rule: Option<&kxkxp::file::PathTags>) -> Result<kxmodel::pathtags::PathTagReport, EditError> {
    match rule {
        Some(r) => kxsdk::api::pathtags::apply(k, &r.fixed(), &r.options()),
        None => Ok(Default::default()),
    }
}

/// The rules of the sheet the edit was for, from its state before to now (`kxsdk::api::rules::check_sheet`).
fn kloxy_rules(k: &kxkxp::store::Project, page: i64, sheet: Option<kxmodel::SheetId>, was: Option<&kxmodel::Sheet>) -> Result<(), EditError> {
    let Some(now) = sheet.and_then(|id| k.sheet(id)) else { return Ok(()) };
    let devices = std::cell::OnceCell::new();
    let strip_tag = |p: kxmodel::PlacementId| devices.get_or_init(|| k.devices()).device_of(p).map(|d| format!("-{}", d.tag));
    kxsdk::api::rules::check_sheet(page, was, &now, &strip_tag).map_err(|r| EditError::Refused(r.text))
}

impl Workspace {
    /// Runs `f` and takes back everything it did to the kloxy project, as if it never happened: no undo step, no redo step
    /// lost, nothing unsaved. What `f` returns stays, so a change can be looked at before it is made.
    pub(crate) fn trial<T>(&mut self, f: impl FnOnce(&mut Workspace) -> T) -> T {
        let steps = std::mem::take(&mut self.doc.kloxy_steps);
        let renames = self.doc.follow.tag_renames.len();
        let value = f(self);
        if let Some(k) = self.doc.kloxy.as_mut() {
            while let Some((_, step)) = self.doc.kloxy_steps.undo.pop() {
                step.revert(k);
            }
        }
        self.doc.kloxy_steps = steps;
        self.doc.follow.tag_renames.truncate(renames);
        self.doc.touch_all();
        value
    }

    /// Runs `f` so that the tags of `numbers` (devices and cables) stay as they are: the edit it makes marks them as fixed
    /// first, in the same undo step.
    pub(crate) fn keeping_tags<T>(&mut self, numbers: Vec<i64>, f: impl FnOnce(&mut Workspace) -> T) -> T {
        self.doc.keep_tags = numbers;
        let value = f(self);
        self.doc.keep_tags.clear();
        value
    }

    /// Undo (`back`) or redo of the last step on a kloxy project.
    pub(super) fn kloxy_step(&mut self, back: bool) -> bool {
        let Some(k) = self.doc.kloxy.as_mut() else { return false };
        let steps = &mut self.doc.kloxy_steps;
        let (from, to) = if back { (&mut steps.undo, &mut steps.redo) } else { (&mut steps.redo, &mut steps.undo) };
        let Some(step) = from.pop() else { return false };
        let local = step.1.local_text_page().map(|page| (page, kxsdk::api::plant::sheets::page_functions(k, page)));
        if back {
            step.1.revert(k);
        } else {
            step.1.apply(k);
        }
        self.doc.step_note = kxmodel::op::summary(&step.1.changes());
        let project = steps.project.get(&step.0).cloned().unwrap_or_default();
        let made = steps.created.get(&step.0).cloned();
        let local = local.filter(|_| project.is_empty() && made.is_none());
        to.push(step);
        steps.dirty = true;
        // the changes of the project file go and come with the step
        self.doc.merge_project(&project, !back);
        self.doc.refresh_numbering();
        if let Some(file) = made {
            self.doc.project_created_step(&file, back);
        }
        self.doc.navs += 1;
        self.view.clear_selection();
        if let Some((page, titles)) = local {
            self.doc.touch(page);
            self.doc.retain_text_reports(page, &titles, self.doc.navs - 1);
        } else {
            self.doc.touch_all();
        }
        true
    }
}
