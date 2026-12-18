//! Undo history: rollback, AI proposals beside the user's step, recovery after a panic and the changes of the project
//! file that belong to a step.

use super::{Document, Workspace};
use kxmodel::edit::{History, Undo};

impl Workspace {
    /// Test hook: the last arrow step is `age` old, whatever the machine took for the steps since.
    pub fn set_nudge_age(&mut self, age: std::time::Duration) {
        self.view.age_nudge(age);
    }

    /// AI command: the steps it created since `mark` leave the undo list; the tool around the command records its
    /// change in the proposal. A step that changed the project file next to the schematic is taken back whole and
    /// `false` returned.
    pub(crate) fn fold_kloxy_steps_since(&mut self, mark: u64) -> bool {
        let steps = &mut self.doc.kloxy_steps;
        let at = steps.undo.iter().position(|(id, _)| *id > mark).unwrap_or(steps.undo.len());
        let popped: Vec<(u64, kxkxp::history::Chain)> = steps.undo.split_off(at);
        steps.forget_redo();
        let with_project = popped.iter().any(|(id, _)| steps.project.get(id).is_some_and(|d| !d.is_empty()));
        if !with_project {
            for (id, _) in &popped {
                steps.project.remove(id);
            }
            return true;
        }
        // newest first: afterwards the state before the command applies
        for (id, step) in popped.into_iter().rev() {
            let deltas = self.doc.kloxy_steps.project.remove(&id).unwrap_or_default();
            self.doc.merge_project(&deltas, false);
            if let Some(k) = self.doc.kloxy.as_mut() {
                step.revert(k);
            }
        }
        self.doc.touch_all();
        false
    }

    /// After a panic in the middle of a job: steps the job created since `mark` are taken back, all pages are redrawn.
    /// Returns `true` if something was taken back.
    pub fn recover_after_panic(&mut self, mark: u64) -> bool {
        let rolled = self.take_back_since(mark);
        self.view.clear_selection();
        self.doc.lists.clear();
        rolled
    }

    /// Takes back the steps created after number `mark`, newest first, with what they changed in the project file; the
    /// redo list they cleared stays gone. `true` if there were such steps.
    pub(crate) fn take_back_since(&mut self, mark: u64) -> bool {
        let steps = &mut self.doc.kloxy_steps;
        let at = steps.undo.iter().position(|(id, _)| *id > mark).unwrap_or(steps.undo.len());
        let popped = steps.undo.split_off(at);
        let rolled = !popped.is_empty();
        for (id, step) in popped.into_iter().rev() {
            let project = self.doc.kloxy_steps.project.remove(&id).unwrap_or_default();
            let made = self.doc.kloxy_steps.created.remove(&id);
            self.doc.merge_project(&project, false);
            if let Some(file) = made {
                self.doc.project_created_step(&file, true);
            }
            if let Some(k) = self.doc.kloxy.as_mut() {
                step.revert(k);
            }
        }
        if rolled {
            self.doc.kloxy_steps.dirty = true;
            self.doc.navs += 1;
        }
        self.doc.refresh_numbering();
        self.doc.touch_all();
        rolled
    }

    /// Runs `f` and catches a panic: instead of crashing a message comes, the half done step is
    /// taken back (`recover_after_panic`).
    pub fn run_guarded<R>(&mut self, f: impl FnOnce(&mut Workspace) -> R) -> Result<R, String> {
        let mark = self.doc.step_mark();
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut *self))) {
            Ok(r) => Ok(r),
            Err(p) => {
                let what = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
                let rolled = self.recover_after_panic(mark);
                Err(format!(
                    "Interner Fehler im Kern{}. {}",
                    if what.is_empty() { String::new() } else { format!(": {what}") },
                    if rolled { "Der angefangene Schritt wurde zurückgenommen." } else { "Das Schema wurde nicht verändert, soweit erkennbar." }
                ))
            }
        }
    }

    pub fn undo(&mut self) -> bool {
        self.kloxy_step(true)
    }

    /// Like `undo`, but the step does not go into the redo list (it was never wanted: the point of a double click).
    pub(crate) fn undo_discard(&mut self) -> bool {
        let done = self.undo();
        if done {
            self.doc.drop_kloxy_redo();
        }
        done
    }

    pub fn redo(&mut self) -> bool {
        self.kloxy_step(false)
    }
}

impl Document {
    /// Combine a completed engineering action with its project deltas in chronological order.
    pub(crate) fn group_engineering_steps(&mut self, mark: u64) {
        let history = &mut self.kloxy_steps;
        let Some(at) = history.undo.iter().position(|(id, _)| *id > mark) else { return };
        if at + 1 == history.undo.len() || history.undo[at..].iter().any(|(id, _)| history.created.contains_key(id)) {
            return;
        }
        let mut project = Vec::new();
        let mut chain = Vec::new();
        let mut last = mark;
        for (id, step) in history.undo.split_off(at) {
            last = id;
            chain.extend(step.0);
            if let Some(deltas) = history.project.remove(&id) {
                project.extend(deltas);
            }
        }
        history.undo.push((last, kxkxp::history::Chain(chain)));
        self.record_project(project);
    }

    /// The accepted AI proposal as one undo step; `project` is what the AI changed in the project file. What accepting
    /// still follows up (tags by path) belongs to the same step.
    pub(crate) fn accept_steps(&mut self, p: kxsdk::api::tools::Proposal, project: Vec<kxproject::Delta>) {
        let mut steps = p.into_steps();
        let frozen = self.tags_frozen();
        if let Some(k) = self.kloxy.as_mut() {
            let rule = k.folder.data.project.path_tags.clone().filter(|r| !frozen && !r.off);
            let mark = k.mark();
            if let Ok(report) = super::edit::tag_by_path(k, rule.as_ref()) {
                let step = k.since(&mark);
                if !step.is_empty() {
                    steps.push(step);
                    self.follow.tag_renames.extend(report.renamed);
                }
            }
        }
        let chain = kxkxp::history::Chain(steps);
        if !chain.is_empty() || !project.is_empty() {
            self.step_seq += 1;
            self.kloxy_steps.undo.push((self.step_seq, chain));
            self.kloxy_steps.forget_redo();
            self.kloxy_steps.dirty = true;
        }
        self.record_project(project);
        self.touch_all();
    }

    /// The last step changed the project file: undo and redo take these changes along.
    pub(crate) fn record_project(&mut self, deltas: impl IntoIterator<Item = kxproject::Delta>) {
        if let Some(id) = self.kloxy_steps.undo.last().map(|s| s.0) {
            self.kloxy_steps.project.entry(id).or_default().extend(deltas);
            self.kloxy_steps.forget_redo();
        }
    }

    /// Starts the undo step of a change of the project file alone.
    pub(crate) fn begin_project_step(&mut self) -> bool {
        let Some(k) = self.kloxy.as_ref() else { return false };
        // an empty step of the schematic that holds the changes of the project file
        let step = k.since(&k.mark());
        self.step_seq += 1;
        self.kloxy_steps.undo.push((self.step_seq, step.into()));
        true
    }

    /// Takes the step `begin_project_step` made away again before anything was recorded; the redo list stays.
    pub(crate) fn drop_project_step(&mut self) {
        if let Some((id, _)) = self.kloxy_steps.undo.pop() {
            self.kloxy_steps.project.remove(&id);
            self.kloxy_steps.created.remove(&id);
        }
    }

    /// Takes the step `begin_project_step` made back with what it recorded, without a redo entry.
    pub(crate) fn rollback_project_step(&mut self) {
        if let Some((id, step)) = self.kloxy_steps.undo.pop() {
            if let Some(k) = self.kloxy.as_mut() {
                step.revert(k);
            }
            let deltas = self.kloxy_steps.project.remove(&id).unwrap_or_default();
            self.kloxy_steps.created.remove(&id);
            self.merge_project(&deltas, false);
        }
    }

    /// Takes back (`again` false, newest first) or does again the project changes of a step and saves the project
    /// file. What another schematic changed since stays. A schematic whose own entry went back leaves the project.
    pub(crate) fn merge_project(&mut self, deltas: &[kxproject::Delta], again: bool) {
        if deltas.is_empty() {
            return;
        }
        let previous_numbering = self.project.as_ref().and_then(|link| link.project.head().terminal_insert);
        if again && self.project.is_none() {
            self.project = self.project_left.take();
        }
        let Some(link) = self.project.as_mut() else { return };
        // Apply point deltas to the current file. A proposal may have been open while another
        // schematic saved a different field. Delta merging preserves that edit.
        if deltas.iter().flat_map(kxproject::Delta::touched).any(|id| matches!(id, kxproject::ObjectId::DataPoint(_))) {
            match kxproject::Project::read(&link.file) {
                Ok(current) => link.project = current,
                Err(e) => {
                    self.notes.push(format!("Projektdatei nicht lesbar: {e}"));
                    return;
                }
            }
        }
        let mut failed = false;
        if again {
            for d in deltas {
                failed |= link.project.reapply(d).is_err();
            }
        } else {
            for d in deltas.iter().rev() {
                failed |= link.project.revert(d).is_err();
            }
        }
        if failed {
            self.notes.push("Die Projektdatei hat sich seither so geändert, dass nicht alles zurückgenommen werden konnte.".into());
        }
        if let Err(e) = link.project.save(&link.file) {
            self.notes.push(format!("Die Projektdatei {} konnte nicht gespeichert werden: {e}", link.file.display()));
        }
        if link.project.objects().schematics.get(link.schematic).is_none() {
            self.project_left = self.project.take();
        }
        if self.project.as_ref().and_then(|link| link.project.head().terminal_insert) != previous_numbering {
            self.refresh_numbering();
        }
    }

    /// Mark for `recover_after_panic`: number of the top undo step before a job.
    pub fn step_mark(&self) -> u64 {
        self.kloxy_mark()
    }

    /// What the last undo or redo step did, briefly ("Gerät -K1 verschoben"); empty if it was
    /// nothing on the schematic (only project data).
    pub fn take_step_note(&mut self) -> String {
        std::mem::take(&mut self.step_note)
    }
}
