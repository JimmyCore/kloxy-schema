//! What the user looks at: the selection and its page, the visible page, jumps, the last arrow key step,
//! the clipboard and the status message. Nothing here reads the document; checks against the sheet are on
//! `Workspace` (`sel_ids`, `select_ids`).

use crate::draw::clipboard::ClipState;
use crate::draw::xlink::{Goto, NavState};
use crate::draw::Jumps;
use kxmodel::ElementId;
use std::time::Instant;

/// The last arrow key step: revision, page, selection after it and time.
pub(crate) type Nudge = (u64, i64, Vec<ElementId>, Instant);

#[derive(Default)]
pub struct View {
    /// selection on `sel_page` as fixed ids: it stays valid when things before it are deleted or inserted
    selection: Vec<ElementId>,
    sel_page: i64,
    /// the page the UI shows (page-wide commands act on it)
    page: i64,
    jumps: Jumps,
    nudged: Option<Nudge>,
    clip: Option<ClipState>,
    message: String,
}

impl View {
    /// The page the selection is on; commands without a page act on it.
    pub fn sel_page(&self) -> i64 {
        self.sel_page
    }

    /// Moves the selection's page; the ids stay (`sel_ids` drops what does not exist there).
    pub fn set_sel_page(&mut self, page: i64) {
        self.sel_page = page;
    }

    /// The selected ids as set, also those that no longer exist (`Workspace::sel_ids` filters them).
    pub fn selection(&self) -> &[ElementId] {
        &self.selection
    }

    pub fn is_selected(&self, id: ElementId) -> bool {
        self.selection.contains(&id)
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    /// Sets page and ids as given; the caller has checked them against the sheet.
    pub(crate) fn set_selection(&mut self, page: i64, ids: Vec<ElementId>) {
        self.sel_page = page;
        self.selection = ids;
    }

    /// Takes the selection out (page and ids), to put it back with `set_selection`.
    pub(crate) fn take_selection(&mut self) -> (i64, Vec<ElementId>) {
        (self.sel_page, std::mem::take(&mut self.selection))
    }

    /// The page the UI shows.
    pub fn page(&self) -> i64 {
        self.page
    }

    pub(crate) fn set_page(&mut self, page: i64) {
        self.page = page;
    }

    pub fn set_message(&mut self, m: impl Into<String>) {
        self.message = m.into();
    }

    pub fn take_message(&mut self) -> String {
        std::mem::take(&mut self.message)
    }

    /// Asks the UI to jump.
    pub(crate) fn go_to(&mut self, goto: Goto) {
        self.jumps.goto = Some(goto);
    }

    pub(crate) fn take_goto(&mut self) -> Option<Goto> {
        self.jumps.goto.take()
    }

    /// Visited references (Alt+←/→).
    pub(crate) fn nav(&self) -> &NavState {
        &self.jumps.history
    }

    pub(crate) fn nav_mut(&mut self) -> &mut NavState {
        &mut self.jumps.history
    }

    /// Page from which a reference with several targets is chosen (0 = none).
    pub(crate) fn jump_from(&self) -> i64 {
        self.jumps.from
    }

    pub(crate) fn set_jump_from(&mut self, page: i64) {
        self.jumps.from = page;
    }

    pub(crate) fn nudged(&self) -> Option<&Nudge> {
        self.nudged.as_ref()
    }

    pub(crate) fn set_nudged(&mut self, n: Nudge) {
        self.nudged = Some(n);
    }

    /// Makes the last arrow key step `age` old.
    pub(crate) fn age_nudge(&mut self, age: std::time::Duration) {
        if let Some(n) = self.nudged.as_mut() {
            let now = Instant::now();
            n.3 = now.checked_sub(age).unwrap_or(now);
        }
    }

    pub(crate) fn clip(&self) -> Option<&ClipState> {
        self.clip.as_ref()
    }

    pub(crate) fn set_clip(&mut self, c: ClipState) {
        self.clip = Some(c);
    }

    pub(crate) fn take_clip(&mut self) -> Option<ClipState> {
        self.clip.take()
    }
}
