//! A tool's change and the open proposal: the state before a tool, the rules after it, the record in the proposal, the
//! gate before accepting, discarding.

use crate::workspace::Document;
use kxkxp::history::Mark;
use kxmodel::edit::{Book, History, Undo};
use kxmodel::op::{Change, Count};
use kxmodel::ElementId;
use kxsdk::api::rules::Refusal;
use kxsdk::api::tools::{Author, Gate, Proposal};

/// The state of the open project before a tool ran: the schematic's store and how many project changes the proposal held.
pub(crate) struct ToolMark {
    store: Box<Mark>,
    pub(super) project: usize,
    pub(super) points: usize,
    authorities: usize,
    pub(super) settings: std::collections::BTreeMap<String, kxsdk::api::settings::Proposal>,
}

impl std::ops::Deref for ToolMark {
    type Target = Mark;
    fn deref(&self) -> &Mark {
        &self.store
    }
}

impl Document {
    /// The state before a tool; `None` without a project.
    pub(crate) fn tool_mark(&mut self) -> Option<ToolMark> {
        // the follow-up of texts starts from the state before the first change
        self.ensure_follow_base();
        let project = self.proposal.project.len();
        self.kloxy.as_ref().map(|k| ToolMark {
            store: Box::new(k.mark()),
            project,
            points: self.proposal.current.as_ref().map_or(0, |p| p.point_edits.len()),
            authorities: self.proposal.current.as_ref().map_or(0, |p| p.authorities.len()),
            settings: self.proposal.current.as_ref().map(|p| p.settings.clone()).unwrap_or_default(),
        })
    }

    /// The rules of the schematic for what changed since `mark` (`kxsdk::api::rules`).
    pub(crate) fn tool_rules(&mut self, mark: &ToolMark) -> Result<(), Refusal> {
        match self.kloxy.as_mut() {
            Some(k) => kxsdk::api::rules::check_since(k, mark, &|k, p| k.devices().device_of(p).map(|d| format!("-{}", d.tag))),
            None => Ok(()),
        }
    }

    /// What the tool changed, as operations.
    pub(crate) fn tool_changes(&self, mark: &ToolMark) -> Vec<Change> {
        self.kloxy.as_ref().map(|k| k.changes_since(mark)).unwrap_or_default()
    }

    /// Takes back everything since `mark`, in the schematic and in the project file; the project changes leave the
    /// proposal. All sheets count as changed.
    pub(crate) fn tool_rollback(&mut self, mark: ToolMark) {
        if let Some(k) = self.kloxy.as_mut() {
            k.rewind(*mark.store);
        }
        if let Some(p) = self.proposal.current.as_mut() {
            p.settings = mark.settings;
            p.point_edits.truncate(mark.points);
            p.authorities.truncate(mark.authorities);
        }
        self.refresh_numbering();
        let undone = self.proposal.project.split_off(mark.project.min(self.proposal.project.len()));
        self.merge_project(&undone, false);
        self.touch_all();
    }

    /// A tool of `by` stayed: what it did belongs to the proposal of the task `owner` (discarding takes back exactly that),
    /// and `by` stays its author. A change also counts as unsaved and may reach any sheet.
    pub(crate) fn tool_record(&mut self, mark: &ToolMark, owner: u64, by: Author) {
        let proposal = self.proposal.current.as_mut().filter(|p| p.session_id == owner);
        let Some(k) = self.kloxy.as_ref() else { return };
        if let Some(p) = proposal {
            p.record(mark, k, by);
        }
        if !k.since(mark).is_empty() {
            self.kloxy_changed();
            self.touch_all();
        }
    }

    /// A tool just opened the proposal: remember whether the document was unsaved, its last undo step and the person
    /// signed in.
    pub(crate) fn proposal_began(&mut self, unsaved: bool) {
        self.proposal.started_unsaved = unsaved;
        self.proposal.started_at = self.kloxy_mark();
        if let Some(p) = self.proposal.current.as_mut() {
            p.person = crate::base::users::author();
        }
    }

    /// New, deleted and changed elements of the proposal.
    pub(crate) fn proposal_count(&self, p: &Proposal) -> Count {
        self.kloxy.as_ref().map(|k| p.count(k)).unwrap_or_default()
    }

    /// What the proposal placed new on `page` and is still there.
    pub(crate) fn proposal_new_ids(&self, p: &Proposal, page: i64) -> Vec<ElementId> {
        self.kloxy.as_ref().map(|k| p.new_ids(k, page)).unwrap_or_default()
    }

    /// The elements the proposal's tools touched: sheet and id.
    pub(crate) fn proposal_touched(&self, p: &Proposal) -> Vec<(i64, ElementId)> {
        if self.kloxy.is_some() {
            p.touched()
        } else {
            Vec::new()
        }
    }

    /// Takes back the AI's changes of `p`; what the user did next to them stays. Returns how many pieces the user changed
    /// after the AI.
    pub(crate) fn proposal_discard(&mut self, p: Proposal) -> usize {
        self.kloxy.as_mut().map(|k| p.discard(k)).unwrap_or(0)
    }

    /// A proposal a failed step just created, back to the state before.
    pub(crate) fn proposal_rollback(&mut self, p: Proposal) {
        if let Some(k) = self.kloxy.as_mut() {
            p.rollback_fresh(k);
        }
        self.touch_all();
    }

    /// What the checks before accepting find in the project as it is now.
    pub(crate) fn gate(&mut self, std: Option<&kxsdk::api::standard::drawing::Standard>) -> Gate {
        // a kloxy project has no consistency check against a project database; its sheets are the project
        let mut unavailable = Vec::new();
        let connections = self.connection_findings().unwrap_or_else(|e| {
            unavailable.push(format!("Verbindungsprüfung nicht verfügbar · {e}"));
            Vec::new()
        });
        let standard = std.map(|st| {
            self.std_findings(st).unwrap_or_else(|e| {
                unavailable.push(format!("Standardprüfung nicht verfügbar · {e}"));
                Vec::new()
            })
        });
        let mut result = Gate::collect(Vec::new(), connections, standard);
        result.unavailable = unavailable;
        result
    }

    /// The findings the proposal `p` brought, as the gate before accepting counts them: those of the state now without
    /// the ones from the start. If the user worked next to the proposal, the state without the AI's changes is the
    /// comparison (taken back for a moment, then exactly the current state again).
    /// Evaluated once per state: while nothing it depends on changed, the last result is reused.
    pub(crate) fn proposal_findings(&mut self, p: &Proposal) -> Vec<String> {
        let key = self.checked(p);
        if let Some((_, found)) = self.revs.verified.as_ref().filter(|(k, _)| *k == key) {
            return found.clone();
        }
        let found = self.evaluate_proposal(p);
        self.revs.evaluations += 1;
        self.revs.verified = Some((key, found.clone()));
        found
    }

    fn evaluate_proposal(&mut self, p: &Proposal) -> Vec<String> {
        let std = self.std_load();
        let with_std = std.is_some();
        let worked = self.kloxy.as_ref().is_some_and(|k| p.user_worked(k));
        let without = worked.then(|| self.gate_without_ai(p, std.as_ref()));
        let now = self.gate(std.as_ref());
        let had = |n: &i64| p.had_page(*n);
        let new_pages: Vec<i64> = self.page_nums().into_iter().filter(|n| !had(n)).collect();
        p.findings(&now, without.as_ref().and_then(|g| g.as_ref()), &new_pages, with_std)
    }

    /// The findings now (without the standard) and the new ones of the open proposal: what `check_consistency` tells.
    pub(crate) fn consistency(&mut self) -> (usize, Vec<String>) {
        let total = self.gate(None).findings.len();
        let new = match self.proposal.current.take() {
            Some(p) => {
                let new = self.proposal_findings(&p);
                self.proposal.current = Some(p);
                new
            }
            None => Vec::new(),
        };
        (total, new)
    }

    /// The gate of the state without the AI's changes (they come back afterwards); `None` when there was nothing to take
    /// back.
    fn gate_without_ai(&mut self, p: &Proposal, std: Option<&kxsdk::api::standard::drawing::Standard>) -> Option<Gate> {
        let back = p.take_back_ai(self.kloxy.as_mut()?)?;
        self.touch_all();
        let gate = self.gate(std);
        if let Some(k) = self.kloxy.as_mut() {
            k.rewind(back);
        }
        self.touch_all();
        Some(gate)
    }
}
