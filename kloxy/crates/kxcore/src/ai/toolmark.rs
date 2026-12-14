//! A tool's change and the open proposal on either store: the state before a tool, the rules after it, the record in
//! the proposal, the gate before accepting, discarding.

use crate::workspace::Document;
use kxewf::session::Tx;
use kxkxp::history::Mark;
use kxmodel::edit::{Book, History, Undo};
use kxmodel::op::{Change, Count};
use kxmodel::ElementId;
use kxsdk::rules::Refusal;
use kxsdk::tools::{Gate, Proposal};

/// The state of the open project before a tool ran.
pub(crate) enum ToolMark {
    Ewf(Box<Tx>),
    Kloxy(Box<Mark>),
}

impl Document {
    /// The state before a tool; `None` without a project.
    pub(crate) fn tool_mark(&mut self) -> Option<ToolMark> {
        if let Some(s) = self.session.as_ref() {
            return Some(ToolMark::Ewf(Box::new(s.begin())));
        }
        // the follow-up of texts starts from the state before the first change
        self.ensure_follow_base();
        self.kloxy.as_ref().map(|k| ToolMark::Kloxy(Box::new(k.mark())))
    }

    /// The rules of the schematic for what changed since `mark` (`kxsdk::rules`).
    pub(crate) fn tool_rules(&mut self, mark: &ToolMark) -> Result<(), Refusal> {
        match (mark, self.session.as_mut(), self.kloxy.as_mut()) {
            (ToolMark::Ewf(tx), Some(s), _) => kxsdk::rules::check(s, tx.before()),
            (ToolMark::Kloxy(m), _, Some(k)) => kxsdk::rules::check_since(k, m, &|k, p| k.devices().device_of(p).map(|d| format!("-{}", d.tag))),
            _ => Ok(()),
        }
    }

    /// What the tool changed, as operations.
    pub(crate) fn tool_changes(&self, mark: &ToolMark) -> Vec<Change> {
        match (mark, self.session.as_ref(), self.kloxy.as_ref()) {
            (ToolMark::Ewf(tx), Some(s), _) => tx.changes(s),
            (ToolMark::Kloxy(m), _, Some(k)) => k.changes_since(m),
            _ => Vec::new(),
        }
    }

    /// Takes back everything since `mark`; all sheets count as changed.
    pub(crate) fn tool_rollback(&mut self, mark: ToolMark) {
        match (mark, self.session.as_mut(), self.kloxy.as_mut()) {
            (ToolMark::Ewf(tx), Some(s), _) => tx.rollback(s),
            (ToolMark::Kloxy(m), _, Some(k)) => k.rewind(*m),
            _ => {}
        }
        self.touch_all();
    }

    /// The tool of the task `owner` stayed: what it did belongs to the task's proposal (discarding takes back exactly
    /// that). On a kloxy project a change also counts as unsaved and may reach any sheet.
    pub(crate) fn tool_record(&mut self, mark: &ToolMark, owner: Option<u64>) {
        let proposal = self.proposal.current.as_mut().filter(|p| Some(p.session_id) == owner);
        match (mark, self.session.as_ref(), self.kloxy.as_ref()) {
            (ToolMark::Ewf(tx), Some(s), _) => {
                if let Some(p) = proposal {
                    p.record(&**tx, s);
                }
            }
            (ToolMark::Kloxy(m), _, Some(k)) => {
                if let Some(p) = proposal {
                    p.record(&**m, k);
                }
                if !k.since(m).is_empty() {
                    self.kloxy_changed();
                    self.touch_all();
                }
            }
            _ => {}
        }
    }

    /// New, deleted and changed elements of the proposal.
    pub(crate) fn proposal_count(&self, p: &Proposal) -> Count {
        match (self.session.as_ref(), self.kloxy.as_ref()) {
            (Some(s), _) => p.count(s),
            (None, Some(k)) => p.count(k),
            _ => Count::default(),
        }
    }

    /// What the proposal placed new on `page` and is still there.
    pub(crate) fn proposal_new_ids(&self, p: &Proposal, page: i64) -> Vec<ElementId> {
        match (self.session.as_ref(), self.kloxy.as_ref()) {
            (Some(s), _) => p.new_ids(s, page),
            (None, Some(k)) => p.new_ids(k, page),
            _ => Vec::new(),
        }
    }

    /// The elements the proposal's tools touched: sheet and id.
    pub(crate) fn proposal_touched(&self, p: &Proposal) -> Vec<(i64, ElementId)> {
        match (self.session.as_ref(), self.kloxy.as_ref()) {
            (Some(_), _) => p.touched::<kxewf::session::Session>(),
            (None, Some(_)) => p.touched::<kxkxp::store::Project>(),
            _ => Vec::new(),
        }
    }

    /// Takes back the AI's changes of `p`; what the user did next to them stays. Returns how many pieces the user changed
    /// after the AI.
    pub(crate) fn proposal_discard(&mut self, p: Proposal) -> usize {
        match (self.session.as_mut(), self.kloxy.as_mut()) {
            (Some(s), _) => p.discard(s),
            (None, Some(k)) => p.discard(k),
            _ => 0,
        }
    }

    /// A proposal a failed step just created, back to the state before.
    pub(crate) fn proposal_rollback(&mut self, p: Proposal) {
        match (self.session.as_mut(), self.kloxy.as_mut()) {
            (Some(s), _) => p.rollback_fresh(s),
            (None, Some(k)) => p.rollback_fresh(k),
            _ => {}
        }
        self.touch_all();
    }

    /// What the checks before accepting find in the project as it is now.
    pub(crate) fn gate(&mut self, std: Option<&kxsdk::standard::drawing::Standard>) -> Gate {
        if self.session.is_some() {
            let libs = self.book.libraries();
            return self.session.as_mut().map(|s| Gate::of_session(s, std, libs)).unwrap_or_default();
        }
        // a kloxy project has no consistency check against a project database; its sheets are the project
        let connections = self.connection_findings().unwrap_or_default();
        let standard = std.and_then(|st| self.std_findings(st).ok());
        Gate::collect(Vec::new(), connections, standard)
    }

    /// The findings the proposal `p` brought, as the gate before accepting counts them: those of the state now without
    /// the ones from the start. If the user worked next to the proposal, the state without the AI's changes is the
    /// comparison (taken back for a moment, then exactly the current state again).
    pub(crate) fn proposal_findings(&mut self, p: &Proposal) -> Vec<String> {
        let std = self.std_load();
        let with_std = std.is_some();
        let worked = match (self.session.as_ref(), self.kloxy.as_ref()) {
            (Some(s), _) => p.user_worked(s),
            (None, Some(k)) => p.user_worked(k),
            _ => false,
        };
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
    fn gate_without_ai(&mut self, p: &Proposal, std: Option<&kxsdk::standard::drawing::Standard>) -> Option<Gate> {
        enum Back {
            Ewf(Box<Tx>),
            Kloxy(Box<Mark>),
        }
        let back = match (self.session.as_mut(), self.kloxy.as_mut()) {
            (Some(s), _) => p.take_back_ai(s).map(|m| Back::Ewf(Box::new(m))),
            (None, Some(k)) => p.take_back_ai(k).map(|m| Back::Kloxy(Box::new(m))),
            _ => None,
        }?;
        self.touch_all();
        let gate = self.gate(std);
        match (back, self.session.as_mut(), self.kloxy.as_mut()) {
            (Back::Ewf(m), Some(s), _) => s.rewind(*m),
            (Back::Kloxy(m), _, Some(k)) => k.rewind(*m),
            _ => {}
        }
        self.touch_all();
        Some(gate)
    }
}
