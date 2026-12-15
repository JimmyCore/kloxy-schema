//! The core's document: session, page caches, selection, undo and saving.
//! One owner of the state, without a UI.

use crate::base::symbols::{library_paths, SymbolBook};
use crate::draw::tools::ToolState;
use kxewf::session::Session;
use serde::Serialize;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

mod document;
mod edit;
mod history;
mod pages;
pub(crate) mod potentials;
mod proposal_slot;
mod saving;
mod selection;
pub(crate) mod twin;
mod view;

pub use document::Document;
pub(crate) use document::KloxyView;
pub use proposal_slot::{ProposalSlot, PROPOSAL_OPEN};
pub use twin::TwinLink;
pub use view::View;

/// Arrow key steps closer together than this stay one undo step (held key).
pub const NUDGE_WINDOW: std::time::Duration = std::time::Duration::from_millis(800);

#[derive(Serialize, Clone)]
pub struct PageInfo {
    pub num: i64,
    pub title: String,
    pub paper: [f64; 4],
    pub gen: u64,
    /// "prinzip", "elektro" or "liste": decides the workspace area
    pub kind: &'static str,
    /// columns of the form (path layout): start, width, count; `None` without a page
    pub columns: Option<[f64; 3]>,
}

#[derive(Serialize)]
pub struct WorkspaceInfo {
    pub path: Option<String>,
    pub pages: Vec<PageInfo>,
    pub gen: u64,
    pub open_ms: f64,
    pub error: Option<String>,
    /// something to tell the user about how the document opened (not an error)
    pub notice: Option<String>,
    /// sheets changed in MacSchema and in kloxy that wait for a choice (`twin.resolve`)
    pub twin_conflicts: usize,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub flags: Flags,
}

/// What the UI must know after every input and command.
#[derive(Serialize, Clone, Debug)]
pub struct Flags {
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub grid_snap: bool,
    pub track: bool,
    pub show_grid: bool,
    pub line_mode: &'static str,
    pub tool: crate::draw::tools::Tool,
    /// selection in units: a device with all parts counts once
    pub sel_units: usize,
    /// tagging by page and path switched on
    pub tag_rule: bool,
    /// pattern of the path rule as it applies (default filled in)
    pub tag_pattern: String,
    /// the result of the last check run kept with the project
    pub check: Option<crate::check::pipeline::CheckState>,
}

/// Cache of the locked objects of a page: page, revision, object set.
pub(crate) type LockCache = std::cell::RefCell<Option<(i64, u64, Rc<std::collections::HashSet<kxmodel::ElementId>>)>>;

#[derive(Default)]
pub struct Workspace {
    /// the open document and what follows from it
    pub doc: Document,
    /// what the user looks at: selection, visible page, jumps, clipboard, message
    pub view: View,
    pub(crate) tool: ToolState,
    pub ai: kxagents::runtime::AiRuntime,
}

impl Workspace {
    pub fn open(path: &Path) -> Workspace {
        if kxadapter::ewf::is_kxs(path) {
            return Workspace::open_kxs(path);
        }
        if path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ewp")) {
            return Workspace::open_form_file(path);
        }
        // with the switch on an EWF project opens as its twin; when that cannot be, it opens as EWF and says why
        let mut twin_error = None;
        if crate::settings::work_on_kloxy() && path.is_dir() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ewf")) {
            match Workspace::open_twin(path) {
                Ok(w) => return w,
                Err(e) => twin_error = Some(format!("Der KXS-Zwilling liess sich nicht öffnen, das EWF-Schema ist direkt geöffnet: {e}")),
            }
        }
        Workspace::open_session(path, twin_error)
    }

    /// Opens what the path is, whatever the switch says: an EWF project or sheet as an EWF session, never as its twin.
    #[doc(hidden)]
    pub fn open_ewf(path: &Path) -> Workspace {
        if kxadapter::ewf::is_kxs(path) {
            return Workspace::open_kxs(path);
        }
        Workspace::open_session(path, None)
    }

    /// The document opened again from disk as the kind it is now: a twin stays a twin, an EWF project stays an EWF
    /// session whatever the switch says, a kloxy project stays one. For restoring versions and revisions.
    pub(crate) fn reopen(&self) -> Workspace {
        let Some(path) = self.doc.path.as_deref() else { return Workspace::default() };
        if let Some(f) = &self.doc.form_file {
            return Workspace::open_form_file(&f.path);
        }
        match (&self.doc.twin, self.doc.session.is_some()) {
            (Some(t), _) => Workspace::open_twin(&t.ewf).unwrap_or_else(|e| {
                let mut w = Workspace::default();
                w.doc.error = Some(e);
                w
            }),
            (None, true) => Workspace::open_session(path, None),
            (None, false) => Workspace::open(path),
        }
    }

    /// Opens the EWF project `path` as an EWF session; `notice` is what the user is told about how it opened.
    fn open_session(path: &Path, notice: Option<String>) -> Workspace {
        let mut w = Workspace::default();
        w.doc.open_notice = notice;
        let t = Instant::now();
        match Session::open(path) {
            Ok(mut s) => {
                // terminal plan by strip and number; the project file can choose EWF's order (`load_kproject`)
                s.terminal_order = kxewf::session::listrows::TerminalOrder::Strip;
                let nums: Vec<i64> = s.page_list().iter().map(|(n, _)| *n).collect();
                for n in nums {
                    if let Err(e) = s.ensure_loaded(n) {
                        w.doc.error = Some(format!("Blatt {n}: {e}"));
                    }
                }
                // symbol libraries: drawings with lists and cabinet need them to render
                w.doc.book = SymbolBook::load(&library_paths());
                s.symbol_lookup = Some(w.doc.book.lookup());
                s.router = Some(std::sync::Arc::new(kxsdk::wiring::follow::Routing));
                w.doc.session = Some(s);
                w.doc.path = Some(path.to_path_buf());
                w.doc.load_kproject(path);
                w.load_locks();
                w.link_project();
                crate::plant::structure::recent_add(path);
            }
            Err(e) => w.doc.error = Some(format!("{}: {e}", path.display())),
        }
        w.doc.open_ms = t.elapsed().as_secs_f64() * 1000.0;
        w.doc.gen = 1;
        w
    }

    /// Opens the kloxy schematic folder `path` (a `.kxs`): what needs the EWF session is not there on it.
    /// Opens the form file `path` (`.ewp`) in the form editor: as a KXS project of one sheet, its parts free.
    fn open_form_file(path: &Path) -> Workspace {
        let mut w = Workspace::default();
        let t = Instant::now();
        w.doc.book = SymbolBook::load(&library_paths());
        match kxadapter::ewf::open_form(path, Some(w.doc.book.lookup())) {
            Ok(f) => {
                w.doc.kloxy = Some(f.project);
                w.doc.path = Some(f.kxs);
                w.doc.form_file = Some(document::FormLink { path: path.to_path_buf(), read: f.read });
                crate::plant::structure::recent_add(path);
            }
            Err(e) => w.doc.error = Some(e),
        }
        w.doc.open_ms = t.elapsed().as_secs_f64() * 1000.0;
        w.doc.gen = 1;
        w
    }

    fn open_kxs(path: &Path) -> Workspace {
        let mut w = Workspace::default();
        let t = Instant::now();
        w.doc.book = SymbolBook::load(&library_paths());
        match kxadapter::ewf::open_kxs(path, Some(w.doc.book.lookup())) {
            Ok(p) => {
                w.doc.kloxy = Some(p);
                w.doc.path = Some(path.to_path_buf());
                w.link_project();
                crate::plant::structure::recent_add(path);
            }
            Err(e) => w.doc.error = Some(e),
        }
        w.doc.open_ms = t.elapsed().as_secs_f64() * 1000.0;
        w.doc.gen = 1;
        w
    }

    /// How often the media table was really read from disk since the start (check hook for tests).
    #[doc(hidden)]
    pub fn media_loads(&self) -> u32 {
        self.tool.media().loads()
    }

    pub fn info(&self) -> WorkspaceInfo {
        let sheets = self.doc.book().map(|b| b.sheets()).unwrap_or_default();
        let pages = sheets
            .into_iter()
            .map(|kxmodel::edit::SheetInfo { number: num, title }| {
                let header = self.doc.header(num);
                let model = self.doc.model(num);
                let kind = if self.doc.is_principle_sheet(num) {
                    "prinzip"
                } else if model.is_some_and(|m| !m.tables.is_empty()) {
                    "liste"
                } else {
                    "elektro"
                };
                let paper = header.as_ref().map(|h| h.paper).unwrap_or([0.0, 0.0, 1680.0, 1188.0]);
                let columns = header.map(|h| h.columns()).map(|c| [c.0, c.1, c.2 as f64]);
                PageInfo { num, title, paper, gen: self.doc.page_gen.get(&num).copied().unwrap_or(0), kind, columns }
            })
            .collect();
        WorkspaceInfo {
            // a twin shows as the EWF project the user opened
            path: self.doc.twin.as_ref().map(|t| &t.ewf).or(self.doc.path.as_ref()).map(|p| p.display().to_string()),
            pages,
            gen: self.doc.gen,
            open_ms: self.doc.open_ms,
            error: self.doc.error.clone(),
            notice: self.doc.open_notice.clone(),
            twin_conflicts: self.twin_conflicts().len(),
            dirty: self.doc.is_dirty(),
            can_undo: self.doc.can_undo(),
            can_redo: self.doc.can_redo(),
            flags: self.flags(),
        }
    }

    /// Reason why no other schematic may be opened now: an AI proposal is open or an AI request runs.
    /// Applies also if the user wants to discard unsaved changes.
    pub fn switch_blocker(&self) -> Option<String> {
        if self.proposal_open() {
            Some("Ein Vorschlag der KI ist noch offen: erst übernehmen oder verwerfen, dann das andere Schema öffnen.".into())
        } else if self.ai_busy() || self.ai.task_active() {
            Some("Eine KI-Anfrage läuft noch: erst abwarten oder anhalten, dann das andere Schema öffnen.".into())
        } else {
            None
        }
    }

    /// Replaces this document with `new` (another schematic opened): the clipboard and the AI state (agents,
    /// settings, resting sessions) stay, everything that hung on the old schematic does not.
    pub fn replace_with(&mut self, mut new: Workspace) {
        if let Some(c) = self.view.take_clip() {
            new.view.set_clip(c);
        }
        let mut ai = std::mem::take(&mut self.ai);
        ai.changed_pages.clear();
        ai.bump();
        new.ai = ai;
        *self = new;
    }

    /// The page the UI shows: commands without a selection act on it.
    pub fn set_view_page(&mut self, num: i64) {
        self.view.set_page(num);
        if self.view.selection().is_empty() && self.doc.page_nums().contains(&num) {
            self.view.set_sel_page(num);
        }
    }

    /// State for the ribbon: unsaved changes, undo and redo possible.
    pub fn flags(&self) -> Flags {
        Flags {
            dirty: self.doc.is_dirty(),
            can_undo: self.doc.can_undo(),
            can_redo: self.doc.can_redo(),
            grid_snap: self.grid_snap(),
            track: self.track(),
            show_grid: self.show_grid(),
            line_mode: match self.line_mode() {
                kxsdk::wiring::linemode::LineMode::Ortho => "90",
                kxsdk::wiring::linemode::LineMode::Auto => "auto",
                kxsdk::wiring::linemode::LineMode::Deg45 => "45",
                kxsdk::wiring::linemode::LineMode::Free => "frei",
            },
            tool: self.tool(),
            sel_units: self.sel_units(),
            tag_rule: self.doc.tag_rule_on(),
            tag_pattern: self.doc.tag_pattern(),
            check: self.doc.check_state(),
        }
    }

    pub fn set_message(&mut self, m: impl Into<String>) {
        self.view.set_message(m);
    }

    /// The message for the user, with the notes of the document after it.
    pub fn take_message(&mut self) -> String {
        let mut m = self.view.take_message();
        for n in self.doc.notes.drain(..) {
            if !m.is_empty() {
                m.push(' ');
            }
            m.push_str(&n);
        }
        m
    }
}

impl Document {
    /// Whether an object may be selected: the form (frame, title block) is locked.
    pub fn selectable(&self, page: i64) -> impl Fn(kxmodel::ElementId) -> bool + '_ {
        let m = self.model(page);
        let locked = self.locked_set(page);
        move |o| m.as_ref().is_some_and(|m| m.has(o) && !m.is_form(o)) && !locked.contains(&o)
    }

    pub fn is_open(&self) -> bool {
        self.session.is_some() || self.kloxy.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::Workspace;

    /// Notes of the document (side files that could not be written) follow the message of the view, once.
    #[test]
    fn take_message_hands_on_the_notes_of_the_document() {
        let mut w = Workspace::default();
        w.doc.notes.push("Sperren konnten nicht gespeichert werden: x".into());
        w.set_message("Fertig.");
        assert_eq!(w.take_message(), "Fertig. Sperren konnten nicht gespeichert werden: x");
        assert_eq!(w.take_message(), "");
        w.doc.notes.push("a".into());
        assert_eq!(w.take_message(), "a");
    }
}
