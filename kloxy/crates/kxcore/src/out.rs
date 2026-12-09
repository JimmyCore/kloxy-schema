//! Results of the commands (`CommandOut`) and their shared helpers.

use crate::workspace::Workspace;
use serde::Serialize;

/// Result of a command (goes to the UI as the answer).
#[derive(Serialize, Default)]
pub struct CommandOut {
    pub ok: bool,
    pub message: String,
    /// state after the command (the UI fetches changed pages)
    pub gen: u64,
    /// pages that changed
    pub changed: Vec<i64>,
    pub selection: Vec<kxmodel::ElementId>,
    pub flags: Option<crate::workspace::Flags>,
    /// symbol id for the ghost image of the tool (field feeder: the field device)
    pub ghost: Option<String>,
    /// open connection proposals (page, wires): Enter draws them (`auto.accept`)
    pub auto_links: Option<(i64, Vec<[f64; 4]>)>,
}

/// Result with a message and the changed pages; state and selection come from the workspace.
pub(crate) fn out(w: &Workspace, ok: bool, message: impl Into<String>, changed: Vec<i64>) -> CommandOut {
    CommandOut { ok, message: message.into(), gen: w.doc.gen, changed, selection: w.sel_ids(), flags: Some(w.flags()), ghost: None, auto_links: w.auto_links() }
}

/// Like [`out`], but without changed pages.
pub(crate) fn out_plain(w: &Workspace, ok: bool, message: impl Into<String>) -> CommandOut {
    out(w, ok, message, vec![])
}

/// Success with the changed pages.
pub(crate) fn ok(w: &Workspace, message: impl Into<String>, changed: Vec<i64>) -> CommandOut {
    out(w, true, message, changed)
}

/// Failure (nothing changed).
pub(crate) fn no(w: &Workspace, message: impl Into<String>) -> CommandOut {
    out(w, false, message, vec![])
}

/// The page a command without a page refers to: the shown one, otherwise that of the selection, otherwise the first.
pub(crate) fn current_page(w: &Workspace) -> i64 {
    [w.view.page(), w.view.sel_page()].into_iter().find(|n| *n > 0).or_else(|| w.doc.session.as_ref().and_then(|s| s.page_list().first().map(|p| p.0))).unwrap_or(0)
}
