//! Edits on either store: an operation runs as one undo step on the EWF session or on the kloxy project.

use super::{Document, Workspace};
use kxmodel::edit::{Book, EditError, History, Schematic, Store, Undo};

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
}

impl Document {
    /// Is there a step to undo, on either store?
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || !self.kloxy_steps.undo.is_empty()
    }

    /// Is there a step to redo, on either store?
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty() || !self.kloxy_steps.redo.is_empty()
    }

    /// Has the open schematic changed since it was opened or saved? A change of the project records alone counts, on
    /// either store.
    pub fn is_dirty(&self) -> bool {
        match &self.session {
            Some(s) => s.is_dirty() || self.records_unsaved(),
            None => self.kloxy_steps.dirty,
        }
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
    /// command that made it failed. The project counts as changed, as the disk may have gone back to an older state.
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
    /// leaves no step; a refused edit on kloxy is taken back whole. On kloxy tagging by path follows in the same step.
    pub fn edit<T>(&mut self, page: i64, f: impl FnOnce(&mut dyn Schematic) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        self.edit_joined(page, false, f)
    }

    /// [`Document::edit`]; with `join` the edit becomes part of the last undo step (a key held down).
    pub fn edit_joined<T>(&mut self, page: i64, join: bool, f: impl FnOnce(&mut dyn Schematic) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        if self.session.is_some() {
            return self.edit_ewf(page, join, |s| f(s));
        }
        if self.kloxy.is_none() {
            return Err(EditError::Refused("Kein Schema geöffnet.".into()));
        }
        self.edit_kloxy(page, join, |k| f(k))
    }

    /// [`Document::edit`] for what reads looks as well (the principle domain): the closure gets the store with them.
    pub fn edit_sync<T>(&mut self, page: i64, f: impl FnOnce(&mut dyn kxsdk::sync::SyncStore) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        self.edit_plant(page, false, |s, _| f(s))
    }

    /// [`Document::edit_sync`] with the plant model too, and `join` as in [`Document::edit_joined`]. The model stays
    /// changed only if the edit is not refused; on kloxy it is part of the undo step.
    pub fn edit_plant<T>(&mut self, page: i64, join: bool, f: impl FnOnce(&mut dyn kxsdk::sync::SyncStore, &mut kxmodel::PlantModel) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        let mut plant = self.plant_model().cloned().unwrap_or_default();
        if self.session.is_some() {
            let done = self.edit_ewf(page, join, |s| f(s, &mut plant));
            if done.is_ok() && self.plant_model() != Some(&plant) {
                // undo and redo take the model along: its state before is kept with the step
                self.mark_side();
                if let Some(kp) = self.kp.as_mut() {
                    kp.plant = plant;
                }
            }
            return done;
        }
        if self.kloxy.is_none() {
            return Err(EditError::Refused("Kein Schema geöffnet.".into()));
        }
        self.edit_kloxy(page, join, |k| {
            let value = f(k, &mut plant)?;
            k.set_plant(plant);
            Ok(value)
        })
    }

    /// [`Document::edit`] for the sheets a list was written to: the closure gets the sheets of the last run (`key`) and
    /// gives the sheets it used, which are kept as the new run. The marks are part of the step on either store (the sidecar
    /// of an EWF project, the project record of a kloxy project).
    pub fn edit_tables(
        &mut self,
        key: &str,
        f: impl FnOnce(&mut dyn kxmodel::edit::Schematic, &[kxmodel::SheetId]) -> Result<Vec<kxmodel::SheetId>, EditError>,
    ) -> Result<Edited<Vec<i64>>, EditError> {
        if self.session.is_some() {
            let numbers = self.kp.as_ref().and_then(|k| k.table_pages.get(key).cloned()).unwrap_or_default();
            let ids: Vec<kxmodel::SheetId> = numbers.iter().filter_map(|n| self.session.as_ref().and_then(|s| s.sheet_id(*n))).collect();
            let done = self.edit_ewf(0, false, |s| f(s, &ids).map(|used| kxdocs::lists::numbers_of(s, &used)))?;
            if self.kp.as_ref().is_some_and(|k| k.table_pages.get(key) != Some(&done.value)) {
                self.mark_side();
                if let Some(kp) = self.kp.as_mut() {
                    kp.table_pages.insert(key.to_string(), done.value.clone());
                }
            }
            return Ok(done);
        }
        if self.kloxy.is_none() {
            return Err(EditError::Refused("Kein Schema geöffnet.".into()));
        }
        self.edit_kloxy(0, false, |k| {
            let ids = k.table_sheets(key);
            let used = f(k, &ids)?;
            k.set_table_sheets(key, &used);
            Ok(kxdocs::lists::numbers_of(k, &used))
        })
    }

    /// [`Document::edit_joined`] on the kloxy project, for what only it can do (pasting its own clip).
    pub fn edit_kloxy<T>(&mut self, page: i64, join: bool, f: impl FnOnce(&mut kxkxp::store::Project) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        self.ensure_follow_base();
        let frozen = self.tags_frozen();
        let k = self.kloxy.as_mut().ok_or_else(|| EditError::Refused(crate::commands::EWF_ONLY.into()))?;
        // the joined step is taken back for the mark and brought again: the new step holds both
        let joined = if join { self.kloxy_steps.undo.pop() } else { None };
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
        let done = f(k)
            .and_then(|value| {
                let rule = k.folder.data.project.path_tags.clone().filter(|r| !frozen && !r.off);
                tag_by_path(k, rule.as_ref()).map(|r| {
                    renamed = r.renamed;
                    value
                })
            })
            .and_then(|value| kloxy_rules(k, page, sheet, was.as_deref()).map(|_| value));
        let step = k.since(&mark);
        let does_nothing = own_mark.is_some_and(|m| k.since(&m).is_empty());
        let changed = if does_nothing { 0 } else { step.changes().len() };
        match done {
            Ok(value) => {
                if !step.is_empty() && !does_nothing {
                    let id = match &joined {
                        Some((id, _)) => *id,
                        None => {
                            self.step_seq += 1;
                            self.step_seq
                        }
                    };
                    self.kloxy_steps.undo.push((id, step.into()));
                    self.kloxy_steps.forget_redo();
                    self.kloxy_steps.dirty = true;
                    self.follow.tag_renames.extend(renamed);
                    // an edit may reach other sheets (a renamed device)
                    self.touch_all();
                } else if let Some(prev) = joined {
                    self.kloxy_steps.undo.push(prev);
                }
                Ok(Edited { value, changed })
            }
            Err(e) => {
                step.revert(k);
                if let Some(prev) = joined {
                    prev.1.apply(k);
                    self.kloxy_steps.undo.push(prev);
                }
                Err(e)
            }
        }
    }

    /// [`Document::edit`] on the EWF session: the step is a checkpoint (none when `join`), what changed is what the
    /// transaction saw on the sheet; a change of the project file alone (a link in the register) counts as one. A
    /// refused edit is taken back whole, as on kloxy.
    pub(crate) fn edit_ewf<T>(&mut self, page: i64, join: bool, f: impl FnOnce(&mut kxewf::session::Session) -> Result<T, EditError>) -> Result<Edited<T>, EditError> {
        if !join {
            self.checkpoint();
        }
        let Some(s) = self.session.as_mut() else { return Err(EditError::Refused("Kein Schema geöffnet.".into())) };
        let tx = s.begin();
        let done = f(s);
        if done.is_err() {
            tx.rollback(s);
            if !join {
                self.drop_checkpoint();
            }
            return done.map(|value| Edited { value, changed: 0 });
        }
        let grew = tx.model(s, page).zip(s.model(page)).is_some_and(|(was, now)| now.devices.len() > was.devices.len());
        let changed = match tx.page_ops(s, page).len() {
            0 if !tx.delta(s).is_empty() => 1,
            n => n,
        };
        match done {
            Ok(value) if changed > 0 => {
                if join {
                    self.joins += 1;
                }
                // a new device is tagged by path in the same step, as on kloxy
                if grew {
                    self.apply_tag_rule_here();
                }
                self.touch(page);
                Ok(Edited { value, changed })
            }
            done => {
                if !join {
                    self.drop_checkpoint();
                }
                done.map(|value| Edited { value, changed })
            }
        }
    }
}

/// Tagging by path after an edit on a kloxy project, when the project has the rule.
pub(super) fn tag_by_path(k: &mut kxkxp::store::Project, rule: Option<&kxkxp::file::PathTags>) -> Result<kxmodel::pathtags::PathTagReport, EditError> {
    match rule {
        Some(r) => kxsdk::pathtags::apply(k, &r.fixed(), &r.options()),
        None => Ok(Default::default()),
    }
}

/// The rules of the sheet the edit was for, from its state before to now (`kxsdk::rules::check_sheet`).
fn kloxy_rules(k: &kxkxp::store::Project, page: i64, sheet: Option<kxmodel::SheetId>, was: Option<&kxmodel::Sheet>) -> Result<(), EditError> {
    let Some(now) = sheet.and_then(|id| k.sheet(id)) else { return Ok(()) };
    let strip_tag = |p: kxmodel::PlacementId| k.devices().device_of(p).map(|d| format!("-{}", d.tag));
    kxsdk::rules::check_sheet(page, was, &now, &strip_tag).map_err(|r| EditError::Refused(r.text))
}

impl Workspace {
    /// Undo (`back`) or redo of the last step on a kloxy project.
    pub(super) fn kloxy_step(&mut self, back: bool) -> bool {
        let Some(k) = self.doc.kloxy.as_mut() else { return false };
        let steps = &mut self.doc.kloxy_steps;
        let (from, to) = if back { (&mut steps.undo, &mut steps.redo) } else { (&mut steps.redo, &mut steps.undo) };
        let Some(step) = from.pop() else { return false };
        if back {
            step.1.revert(k);
        } else {
            step.1.apply(k);
        }
        self.doc.step_note = kxmodel::op::summary(&step.1.changes());
        let project = steps.project.get(&step.0).cloned().unwrap_or_default();
        let made = steps.created.get(&step.0).cloned();
        to.push(step);
        steps.dirty = true;
        // the changes of the project file go and come with the step
        self.doc.merge_project(&project, !back);
        if let Some(file) = made {
            self.doc.project_created_step(&file, back);
        }
        self.doc.navs += 1;
        self.view.clear_selection();
        self.doc.touch_all();
        true
    }
}
