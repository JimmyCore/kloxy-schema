//! The record of an AI proposal on either store: the state before it and one change per AI tool, by id.
//!
//! The proposal lies next to the user's work. What the user does in between does not belong to it: discarding takes back
//! only the AI's own changes (`Undo::revert` merges), and the counts and the green show only what the AI touched.
//! Both stores keep their history through [`History`]; the record is the same for them.

use crate::edit::{History, Schematic, Undo};
use crate::op::{self, Change, Count};
use crate::{ElementId, Sheet};
use std::collections::{HashMap, HashSet};

/// The state before a proposal and the change of every AI tool since.
pub struct Ledger<S: History> {
    start: S::Mark,
    ai: Vec<S::Step>,
    /// the state after the AI's last tool: if the state differs from it, the user has worked since
    last: Option<S::Mark>,
    /// the user worked between two AI tools
    user_worked: bool,
}

impl<S: History + Schematic> Ledger<S> {
    /// A record from the state of `s`.
    pub fn new(s: &S) -> Self {
        Ledger { start: s.mark(), ai: Vec::new(), last: None, user_worked: false }
    }

    /// An AI tool ran, `from` is the state it started in: what it did belongs to the proposal. If the state at its start
    /// was no longer the one after the AI's last tool, the user worked in between. `true` when the tool changed something
    /// (it is a step of the record).
    pub fn record(&mut self, from: &S::Mark, s: &S) -> bool {
        if self.last.as_ref().is_some_and(|l| !S::same_state(l, from)) {
            self.user_worked = true;
        }
        let step = s.since(from);
        let changed = !step.is_empty();
        if changed {
            self.ai.push(step);
        }
        self.last = Some(s.mark());
        changed
    }

    /// Did the user work next to the proposal (between the AI tools or since the last one)?
    pub fn user_worked(&self, s: &S) -> bool {
        self.user_worked || self.last.as_ref().is_some_and(|l| !S::same_state(l, &s.mark()))
    }

    /// The changes of the AI tools, oldest first.
    pub fn steps(&self) -> &[S::Step] {
        &self.ai
    }

    /// The changes of the AI tools, oldest first, handed on (accepting).
    pub fn into_steps(self) -> Vec<S::Step> {
        self.ai
    }

    /// Did sheet `page` exist when the proposal began?
    pub fn had_page(&self, page: i64) -> bool {
        S::sheets_at(&self.start).iter().any(|p| p.0 == page)
    }

    /// The numbers of the sheets when the proposal began.
    pub fn base_pages(&self) -> Vec<i64> {
        S::sheets_at(&self.start).into_iter().map(|p| p.0).collect()
    }

    /// What the AI touched, per sheet.
    pub fn touched(&self) -> HashMap<i64, HashSet<ElementId>> {
        let mut m: HashMap<i64, HashSet<ElementId>> = HashMap::new();
        for (page, id) in self.ai.iter().flat_map(|d| d.touched()) {
            m.entry(page).or_default().insert(id);
        }
        m
    }

    /// What the AI changed so far, as operations (what the user did next to it is not part of it). An element counts as
    /// the AI's when it or, for a device, one of its parts was touched by an AI tool.
    pub fn changes(&self, s: &S) -> Vec<Change> {
        let mine = self.touched();
        let none = HashSet::new();
        s.changes_since(&self.start)
            .into_iter()
            .filter_map(|c| match c {
                Change::Page { page, ops } => {
                    let set = mine.get(&page).unwrap_or(&none);
                    let now = s.sheet_of(page).and_then(|id| s.sheet(id));
                    let part_of = |id: ElementId| now.as_ref().and_then(|m| m.devices.iter().find(|d| d.id == id)).is_some_and(|d| d.members.iter().any(|x| set.contains(x)));
                    let ops: Vec<op::Op> = ops.into_iter().filter(|o| set.contains(&o.id) || part_of(o.id)).collect();
                    (!ops.is_empty()).then_some(Change::Page { page, ops })
                }
                other => Some(other),
            })
            .collect()
    }

    /// New, deleted and changed elements (a device counts once), new or deleted sheets.
    pub fn count(&self, s: &S) -> Count {
        op::count(&self.changes(s))
    }

    /// From this id on, everything on `page` is new (on a new sheet: everything).
    pub fn new_from(&self, s: &S, page: i64) -> ElementId {
        s.model_at(&self.start, page).map(|m| m.next_id).unwrap_or(ElementId::from_u32(0))
    }

    /// What the AI placed new on `page` and is still there (draw green); the user's new things do not belong to it.
    pub fn new_ids(&self, s: &S, page: i64) -> Vec<ElementId> {
        let from = self.new_from(s, page);
        let mine = self.touched();
        let Some(set) = mine.get(&page) else { return Vec::new() };
        let now: Option<std::sync::Arc<Sheet>> = s.sheet_of(page).and_then(|id| s.sheet(id));
        now.map(|m| m.order.iter().copied().filter(|i| *i >= from && set.contains(i)).collect()).unwrap_or_default()
    }

    /// The AI's changes taken back, newest first; what the user did next to them stays. Gives the state before, to
    /// rewind to it once the caller has looked at the state without the AI.
    pub fn take_back(&self, s: &mut S) -> S::Mark {
        let now = s.mark();
        for d in self.ai.iter().rev() {
            d.revert(s);
        }
        now
    }

    /// Discard: takes back the AI's changes, newest first; what the user did next to them stays. Returns how many pieces
    /// the user changed after the AI (they stay as the user left them).
    pub fn discard(self, s: &mut S) -> usize {
        let kept = self.ai.iter().rev().map(|d| d.revert(s)).sum();
        s.settle(&self.start);
        kept
    }

    /// Takes everything since the proposal began back, as if it never was (nothing else can have changed since: the proposal
    /// was only just created by a tool that failed).
    pub fn rollback(self, s: &mut S) {
        s.rewind(self.start);
    }
}
