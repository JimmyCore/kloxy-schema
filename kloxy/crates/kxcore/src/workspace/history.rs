//! Undo history: steps with their parts and the sidecar state, checkpoints, rollback, AI proposals beside the user's
//! step, the rule guard and recovery after a panic.

use super::{Document, Workspace};
use kxewf::session::{Delta, Snapshot};
use kxmodel::edit::{History, Undo};

const UNDO_LIMIT: usize = 80;

/// Parts of the sidecar that belong to an undo step (page kinds, plant names, list pages
/// and the links of texts and data point marks with principle symbols; everything that hangs on page and object numbers).
#[derive(Clone)]
pub(crate) struct Side {
    sheet_kinds: std::collections::BTreeMap<i64, kxsdk::project::sheetkind::SheetKind>,
    anlagen: std::collections::BTreeMap<String, String>,
    /// letter profile in the sidecar and the session
    tag_profile: String,
    profile_id: Option<String>,
    /// pages of the list pages per kind (`table_pages`)
    table_pages: std::collections::BTreeMap<String, Vec<i64>>,
    /// the plant model: units, text groups at principle symbols, data point marks and reference texts. A number once
    /// handed out is never given again, so the numbers retired and the next id only grow when the step is taken back.
    plant: kxmodel::PlantModel,
    /// tagging rule and tags fixed by hand
    tag_rule: String,
    tag_pattern: String,
    tag_opts: (bool, bool, bool),
    fixed_tags: Vec<kxmodel::DeviceId>,
    /// devices supplied by others
    foreign: Vec<kxmodel::DeviceId>,
    /// options chosen per device
    device_options: Vec<kxsdk::project::sidecar::DeviceOptions>,
    /// add-ons and cards in slots
    addons: Vec<kxsdk::project::sidecar::AddOn>,
    seats: Vec<kxsdk::project::sidecar::Seat>,
    /// what the project keeps of its PLC besides the drawing and the seats
    plc: kxmodel::PlcRecord,
    /// project values in the sidecar and what the schematic last received from its project
    attributes: Vec<kxsdk::project::sidecar::Attribute>,
    functions: std::collections::BTreeMap<String, String>,
    locations: std::collections::BTreeMap<String, String>,
    received: kxsdk::project::solution::Received,
    /// core colours chosen by hand
    core_colors: std::collections::BTreeMap<String, String>,
}

/// Part of an undo step: open while the step runs (the state before), afterwards the
/// change itself (`Delta`: only what is new, gone or different, by id).
enum Part {
    Open(Snapshot),
    Closed(Delta),
}

/// State before an input or command (`Workspace::rule_guard`): number of the last step, number of steps, the
/// loaded pages.
pub(crate) struct Guard {
    seq: u64,
    made: u64,
    joins: u64,
    before: Option<kxewf::session::Before>,
}

/// A step in the undo history: its parts (several if a command calls another with a step of its own),
/// if needed with the sidecar state before.
pub(crate) struct Step {
    id: u64,
    parts: Vec<Part>,
    side: Option<Side>,
    /// changes of the project file (`<Name>.kxp`) in this step, oldest first
    project: Vec<kxproject::Delta>,
}

/// Briefly, what the parts of a step did to the schematic (`kxmodel::op::summary`).
fn step_note(parts: &[Part]) -> String {
    let changes: Vec<kxmodel::op::Change> = parts
        .iter()
        .flat_map(|p| match p {
            Part::Closed(d) => d.changes(),
            Part::Open(_) => Vec::new(),
        })
        .collect();
    let note = kxmodel::op::summary(&changes);
    // many pages at once (tags in the whole project): only the count
    let pages: usize = parts.iter().map(|p| if let Part::Closed(d) = p { d.page_count() } else { 0 }).sum();
    if note.is_empty() && pages > 1 {
        return format!("{pages} Blätter geändert");
    }
    note
}

impl Workspace {
    /// The last step failed: restore the state from the snapshot, without a redo entry. A click on a locked
    /// object no longer counts.
    pub(crate) fn rollback(&mut self) {
        self.doc.rollback();
        self.tool.set_locked_click(None);
    }

    /// Test hook: the last arrow step is `age` old, whatever the machine took for the steps since.
    pub fn set_nudge_age(&mut self, age: std::time::Duration) {
        self.view.age_nudge(age);
    }

    /// AI command: the steps it created since `mark` merge into the open proposal (whose snapshot
    /// covers them). If one of them changed project data next to the schematic (locks, page kinds …), the proposal does not cover
    /// that on discard: then everything since `mark` is taken back and `false` returned.
    pub(crate) fn fold_steps_since(&mut self, mark: u64) -> bool {
        let mut popped: Vec<Step> = Vec::new();
        while self.doc.undo.last().map(|s| s.id > mark).unwrap_or(false) {
            popped.extend(self.doc.undo.pop());
        }
        self.doc.saved_redo = None;
        if !popped.iter().any(|s| s.side.is_some() || !s.project.is_empty()) {
            return true;
        }
        // the earliest remembered state of the project data (the oldest step is taken out last)
        let side = popped.iter_mut().rev().find_map(|s| s.side.take());
        // take back newest first: afterwards the state before the command applies
        self.doc.unwind(popped);
        if let Some(side) = side {
            self.doc.restore_side(side);
            self.tool.set_locked_click(None);
        }
        self.doc.touch_all();
        false
    }

    /// [`Workspace::fold_steps_since`] on a kloxy project: the steps since `mark` leave the undo list (the proposal records
    /// what changed since `from`, taken before the command). A step that changed the project file next to the schematic
    /// is taken back whole and `false` returned.
    pub(crate) fn fold_kloxy_steps_since(&mut self, mark: u64, from: &kxkxp::history::Mark) -> bool {
        let steps = &mut self.doc.kloxy_steps;
        let at = steps.undo.iter().position(|(id, _)| *id > mark).unwrap_or(steps.undo.len());
        let popped: Vec<(u64, kxkxp::history::Chain)> = steps.undo.split_off(at);
        steps.forget_redo();
        let with_project = popped.iter().any(|(id, _)| steps.project.get(id).is_some_and(|d| !d.is_empty()));
        if !with_project {
            for (id, _) in &popped {
                steps.project.remove(id);
            }
            let sid = self.doc.proposal.current.as_ref().map(|p| p.session_id);
            if let (Some(k), Some(p)) = (self.doc.kloxy.as_ref(), self.doc.proposal.current.as_mut().filter(|p| Some(p.session_id) == sid)) {
                p.record(from, k);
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

    /// After a panic in the middle of a job: steps the job created since `mark` are taken back
    /// (the session goes to the state before, the redo list comes back), all pages are redrawn.
    /// Returns `true` if something was taken back.
    pub fn recover_after_panic(&mut self, mark: u64) -> bool {
        let rolled = self.take_back_since(mark);
        self.view.clear_selection();
        self.doc.lists.clear();
        rolled
    }

    /// Takes back the steps created after number `mark`: the session goes to the state before, the
    /// redo list comes back, all pages are redrawn. `true` if there were such steps.
    fn take_back_since(&mut self, mark: u64) -> bool {
        if self.doc.session.is_none() {
            return self.take_back_kloxy_since(mark);
        }
        // newest first; the oldest has the state before
        let mut popped: Vec<Step> = Vec::new();
        while self.doc.undo.last().map(|s| s.id > mark).unwrap_or(false) {
            popped.extend(self.doc.undo.pop());
        }
        let rolled = !popped.is_empty();
        let side = popped.last_mut().and_then(|s| s.side.take());
        self.doc.unwind(popped);
        if let Some(side) = side {
            self.doc.restore_side(side);
            self.tool.set_locked_click(None);
        }
        if let Some(r) = self.doc.saved_redo.take() {
            if self.doc.redo.is_empty() {
                self.doc.redo = r;
            }
        }
        self.doc.touch_all();
        rolled
    }

    /// [`Workspace::take_back_since`] on a kloxy project: the steps after number `mark` are reverted newest first, with
    /// what they changed in the project file; the redo list they cleared stays gone.
    fn take_back_kloxy_since(&mut self, mark: u64) -> bool {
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
        self.doc.touch_all();
        rolled
    }

    /// Rules in one place: if the input or command created a step since `g`, or joined a change into the last one,
    /// `kxsdk::rules` checks the new state. On a violation everything since `g` goes back; the domain message is returned.
    /// Undo and redo create no step: they restore states that were checked already.
    pub(crate) fn enforce(&mut self, g: Guard) -> Option<String> {
        let refusal = self.breach(&g)?;
        self.take_back(g);
        Some(refusal.text)
    }

    /// The first rule the step since `g` broke; `None` when it kept them all or made or joined no step.
    pub(crate) fn breach(&self, g: &Guard) -> Option<kxsdk::rules::Refusal> {
        if self.doc.checkpoints == g.made && self.doc.joins == g.joins {
            return None;
        }
        kxsdk::rules::check(self.doc.session.as_ref()?, g.before.as_ref()?).err()
    }

    /// Takes back everything since `g`.
    pub(crate) fn take_back(&mut self, g: Guard) {
        if !self.take_back_since(g.seq) {
            // the step is gone already, the change is not: only the pages back
            if let (Some(s), Some(before)) = (self.doc.session.as_mut(), g.before) {
                before.restore_pages(s);
            }
            self.doc.touch_all();
        }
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
        if self.doc.session.is_none() {
            return self.kloxy_step(true);
        }
        let Some(mut step) = self.doc.undo.pop() else { return false };
        self.doc.navs += 1;
        let cur_side = step.side.as_ref().map(|_| self.doc.capture_side());
        // the step is done: take back its change, it moves into the redo list
        self.doc.close_step(&mut step);
        let s = self.doc.session.as_mut().expect("Schema offen: undo prüft session weiter oben");
        for part in step.parts.iter().rev() {
            if let Part::Closed(d) = part {
                d.revert(s);
            }
        }
        self.doc.step_note = step_note(&step.parts);
        self.doc.merge_project(&step.project, false);
        let side = std::mem::replace(&mut step.side, cur_side);
        self.doc.redo.push(step);
        if let Some(side) = side {
            self.doc.restore_side(side);
            self.tool.set_locked_click(None);
        }
        self.view.clear_selection();
        self.doc.touch_all();
        true
    }

    /// Like `undo`, but the step does not go into the redo list (it was never wanted: the point of a double click).
    pub(crate) fn undo_discard(&mut self) -> bool {
        let done = self.undo();
        if done {
            if self.doc.session.is_some() {
                self.doc.redo.pop();
            } else {
                self.doc.drop_kloxy_redo();
            }
        }
        done
    }

    pub fn redo(&mut self) -> bool {
        if self.doc.session.is_none() {
            return self.kloxy_step(false);
        }
        let Some(mut step) = self.doc.redo.pop() else { return false };
        self.doc.navs += 1;
        let cur_side = step.side.as_ref().map(|_| self.doc.capture_side());
        // the step before is done (its end is the current state)
        if let Some(snap) = self.doc.session.as_ref().map(|s| s.snapshot()) {
            self.doc.close_top(&snap);
        }
        let s = self.doc.session.as_mut().expect("Schema offen: redo prüft session weiter oben");
        for part in step.parts.iter() {
            if let Part::Closed(d) = part {
                d.apply(s);
            }
        }
        self.doc.step_note = step_note(&step.parts);
        self.doc.merge_project(&step.project, true);
        let side = std::mem::replace(&mut step.side, cur_side);
        self.doc.step_seq += 1;
        step.id = self.doc.step_seq;
        self.doc.undo.push(step);
        if let Some(side) = side {
            self.doc.restore_side(side);
            self.tool.set_locked_click(None);
        }
        self.view.clear_selection();
        self.doc.touch_all();
        true
    }
}

impl Document {
    /// Restores the sidecar parts of a step and writes the files again. Errors become notes for the user (`notes`).
    pub(super) fn restore_side(&mut self, side: Side) {
        if let Some(kp) = self.kp.as_mut() {
            kp.sheet_kinds = side.sheet_kinds;
            kp.anlagen = side.anlagen;
            kp.tag_profile = side.tag_profile;
            kp.table_pages = side.table_pages;
            let mut plant = side.plant;
            for r in &kp.plant.retired {
                if !plant.retired.contains(r) {
                    plant.retired.push(r.clone());
                }
            }
            plant.next_id = plant.next_id.max(kp.plant.next_id);
            kp.plant = plant;
            kp.tag_rule = side.tag_rule;
            kp.tag_pattern = side.tag_pattern;
            (kp.tag_reorder, kp.tag_split_strips, kp.tag_cables_serial) = side.tag_opts;
            kp.fixed_tags = side.fixed_tags;
            kp.foreign = side.foreign;
            kp.device_options = side.device_options;
            kp.addons = side.addons;
            kp.seats = side.seats;
            kp.plc = side.plc;
            kp.attributes = side.attributes;
            kp.functions = side.functions;
            kp.locations = side.locations;
            kp.received = side.received;
            kp.core_colors = side.core_colors;
            self.lists.clear();
            if let Some(s) = self.session.as_mut() {
                kxsdk::project::sheetkind::apply(kp, s);
            }
        }
        if let (Some(id), Some(s)) = (side.profile_id.as_deref(), self.session.as_mut()) {
            s.tag_profile = kxewf::session::designation::Profile::from_id(id);
        }
        crate::docs::projdata::sidecar_changed(self);
    }

    /// The last step failed: restore the state from the snapshot, without a redo entry.
    pub(crate) fn rollback(&mut self) {
        if self.session.is_none() {
            return;
        }
        let Some(mut step) = self.undo.pop() else { return };
        self.navs += 1;
        let side = step.side.take();
        self.unwind(vec![step]);
        if let Some(side) = side {
            self.restore_side(side);
        }
        if let Some(r) = self.saved_redo.take() {
            self.redo = r;
        }
        self.touch_all();
    }

    /// An undo step before a change. Clears the redo list.
    pub fn checkpoint(&mut self) {
        self.ensure_follow_base();
        if let Some(snap) = self.session.as_ref().map(|s| s.snapshot()) {
            self.checkpoints += 1;
            self.close_top(&snap);
            let step = self.new_step(snap);
            self.undo.push(step);
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
            // keep the redo list until the step is really made (drop_checkpoint hands it back)
            self.saved_redo = Some(std::mem::take(&mut self.redo));
        }
    }

    /// The accepted AI proposal as one undo step: its changes as they happened.
    /// What accepting still follows up afterwards (tags by path) belongs to the same step.
    pub(crate) fn push_done(&mut self, done: Vec<Delta>) {
        let Some(snap) = self.session.as_ref().map(|s| s.snapshot()) else { return };
        self.close_top(&snap);
        self.step_seq += 1;
        let mut parts: Vec<Part> = done.into_iter().map(Part::Closed).collect();
        parts.push(Part::Open(snap));
        self.undo.push(Step { id: self.step_seq, parts, side: None, project: Vec::new() });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// The accepted AI proposal as one undo step on either store; `project` is what the AI changed in the project file.
    /// What accepting still follows up (tags by path) belongs to the same step.
    pub(crate) fn accept_steps(&mut self, p: kxsdk::tools::Proposal, project: Vec<kxproject::Delta>) {
        if self.session.is_some() {
            self.push_done(p.into_steps::<kxewf::session::Session>());
            self.record_project(project);
            if self.apply_tag_rule().is_some_and(|r| !r.renamed.is_empty()) {
                self.touch_all();
            }
            return;
        }
        let mut steps = p.into_steps::<kxkxp::store::Project>();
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

    /// Before an AI tool: the user's running step ends here, so the AI's change
    /// does not fall into it (else undo would take it along). Returns the step that runs on afterwards.
    pub(crate) fn pause_step(&mut self) -> Option<u64> {
        let snap = self.session.as_ref()?.snapshot();
        let top = self.undo.last()?;
        if !matches!(top.parts.last(), Some(Part::Open(_))) {
            return None;
        }
        let id = top.id;
        self.close_top(&snap);
        Some(id)
    }

    /// Are project records (plant model, settings, marks) changed and not saved yet: by an undo step, which undoing takes
    /// back, or by a setting outside the steps?
    pub(crate) fn records_unsaved(&self) -> bool {
        self.kp_unsaved.get() || self.undo.iter().any(|s| s.side.is_some() && s.id > self.records_saved_step.get())
    }

    /// The project records are saved with the steps done so far.
    pub(crate) fn records_saved(&self) {
        self.records_saved_step.set(self.step_seq);
        self.kp_unsaved.set(false);
    }

    /// The last step (after `checkpoint`) also changes page kinds, plant names, list pages or principle labels: remember their state
    /// with the step, so undo and redo take them along. Call before the first change of these parts.
    pub(crate) fn mark_side(&mut self) {
        let side = self.capture_side();
        if let Some(step) = self.undo.last_mut() {
            if step.side.is_none() {
                step.side = Some(side);
            }
        }
    }

    fn new_step(&mut self, snap: Snapshot) -> Step {
        self.step_seq += 1;
        Step { id: self.step_seq, parts: vec![Part::Open(snap)], side: None, project: Vec::new() }
    }

    /// The top step is done, its state after is `end`: condense the open part into the change.
    fn close_top(&mut self, end: &Snapshot) {
        if let Some(step) = self.undo.last_mut() {
            if let Some(part) = step.parts.last_mut() {
                if let Part::Open(base) = part {
                    *part = Part::Closed(Delta::between(base, end));
                }
            }
        }
    }

    /// Closes the open part of the step with the current state.
    fn close_step(&self, step: &mut Step) {
        let Some(s) = self.session.as_ref() else { return };
        if let Some(part) = step.parts.last_mut() {
            if let Part::Open(base) = part {
                *part = Part::Closed(Delta::between(base, &s.snapshot()));
            }
        }
    }

    /// Takes back the steps, newest first: the session is then in the state before the oldest.
    fn unwind(&mut self, steps: Vec<Step>) {
        if self.session.is_none() {
            return;
        }
        for step in steps {
            self.merge_project(&step.project, false);
            let s = self.session.as_mut().expect("checked above");
            for part in step.parts.into_iter().rev() {
                match part {
                    Part::Open(snap) => s.restore(snap),
                    Part::Closed(d) => {
                        d.revert(s);
                    }
                }
            }
        }
    }

    /// After the AI tool: the user's step runs on from the current state (another part).
    pub(crate) fn resume_step(&mut self, paused: Option<u64>) {
        let Some(id) = paused else { return };
        let Some(snap) = self.session.as_ref().map(|s| s.snapshot()) else { return };
        if let Some(step) = self.undo.last_mut().filter(|s| s.id == id) {
            step.parts.push(Part::Open(snap));
        }
    }

    fn capture_side(&self) -> Side {
        Side {
            sheet_kinds: self.kp.as_ref().map(|k| k.sheet_kinds.clone()).unwrap_or_default(),
            anlagen: self.kp.as_ref().map(|k| k.anlagen.clone()).unwrap_or_default(),
            tag_profile: self.kp.as_ref().map(|k| k.tag_profile.clone()).unwrap_or_default(),
            profile_id: self.session.as_ref().map(|s| s.tag_profile.id().to_string()),
            table_pages: self.kp.as_ref().map(|k| k.table_pages.clone()).unwrap_or_default(),
            plant: self.kp.as_ref().map(|k| k.plant.clone()).unwrap_or_default(),
            tag_rule: self.kp.as_ref().map(|k| k.tag_rule.clone()).unwrap_or_default(),
            tag_pattern: self.kp.as_ref().map(|k| k.tag_pattern.clone()).unwrap_or_default(),
            tag_opts: self.kp.as_ref().map(|k| (k.tag_reorder, k.tag_split_strips, k.tag_cables_serial)).unwrap_or_default(),
            fixed_tags: self.kp.as_ref().map(|k| k.fixed_tags.clone()).unwrap_or_default(),
            foreign: self.kp.as_ref().map(|k| k.foreign.clone()).unwrap_or_default(),
            device_options: self.kp.as_ref().map(|k| k.device_options.clone()).unwrap_or_default(),
            addons: self.kp.as_ref().map(|k| k.addons.clone()).unwrap_or_default(),
            seats: self.kp.as_ref().map(|k| k.seats.clone()).unwrap_or_default(),
            plc: self.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default(),
            attributes: self.kp.as_ref().map(|k| k.attributes.clone()).unwrap_or_default(),
            functions: self.kp.as_ref().map(|k| k.functions.clone()).unwrap_or_default(),
            locations: self.kp.as_ref().map(|k| k.locations.clone()).unwrap_or_default(),
            received: self.kp.as_ref().map(|k| k.received.clone()).unwrap_or_default(),
            core_colors: self.kp.as_ref().map(|k| k.core_colors.clone()).unwrap_or_default(),
        }
    }

    /// The last step (after `checkpoint`) changed the project file: undo and redo take these changes along.
    pub(crate) fn record_project(&mut self, deltas: impl IntoIterator<Item = kxproject::Delta>) {
        if self.session.is_none() {
            if let Some(id) = self.kloxy_steps.undo.last().map(|s| s.0) {
                self.kloxy_steps.project.entry(id).or_default().extend(deltas);
                self.kloxy_steps.forget_redo();
            }
            return;
        }
        if let Some(step) = self.undo.last_mut() {
            step.project.extend(deltas);
        }
    }

    /// Starts the undo step of a change of the project file alone, on either store.
    pub(crate) fn begin_project_step(&mut self) -> bool {
        if self.session.is_some() {
            self.checkpoint();
            self.mark_side();
            return true;
        }
        let Some(k) = self.kloxy.as_ref() else { return false };
        // an empty step of the schematic that holds the changes of the project file
        let step = k.since(&k.mark());
        self.step_seq += 1;
        self.kloxy_steps.undo.push((self.step_seq, step.into()));
        true
    }

    /// Takes the step `begin_project_step` made away again before anything was recorded; the redo list stays.
    pub(crate) fn drop_project_step(&mut self) {
        if self.session.is_some() {
            self.drop_checkpoint();
        } else if let Some((id, _)) = self.kloxy_steps.undo.pop() {
            self.kloxy_steps.project.remove(&id);
            self.kloxy_steps.created.remove(&id);
        }
    }

    /// Takes the step `begin_project_step` made back with what it recorded, without a redo entry.
    pub(crate) fn rollback_project_step(&mut self) {
        if self.session.is_some() {
            self.rollback();
        } else if let Some((id, step)) = self.kloxy_steps.undo.pop() {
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

    /// The last step was no change after all: drop the snapshot again.
    pub fn drop_checkpoint(&mut self) {
        self.undo.pop();
        if let Some(r) = self.saved_redo.take() {
            self.redo = r;
        }
    }

    /// Mark for `recover_after_panic`: number of the top undo step before a job.
    pub fn step_mark(&self) -> u64 {
        if self.session.is_none() {
            return self.kloxy_mark();
        }
        self.undo.last().map(|s| s.id).unwrap_or(0)
    }

    /// State before an input or command, for [`Workspace::enforce`]. Costs hardly anything (pointers to the pages).
    pub(crate) fn rule_guard(&self) -> Guard {
        Guard { seq: self.step_seq, made: self.checkpoints, joins: self.joins, before: self.session.as_ref().map(|s| s.before()) }
    }

    /// What the last undo or redo step did, briefly ("Gerät -K1 verschoben"); empty if it was
    /// nothing on the schematic (only project data).
    pub fn take_step_note(&mut self) -> String {
        std::mem::take(&mut self.step_note)
    }
}
