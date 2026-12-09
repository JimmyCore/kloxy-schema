//! The core's document: session, page caches, selection, undo and saving.
//! One owner of the state, without a UI.

use crate::base::symbols::{library_paths, SymbolBook};
use crate::draw::pagejob::ItemsGen;
use crate::draw::tools::ToolState;
use kxewf::draw::Item;
use kxewf::session::Session;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

mod history;
mod pages;
mod saving;
mod selection;

use history::Step;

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
}

/// Cache of the locked objects of a page: page, revision, object set.
pub(crate) type LockCache = std::cell::RefCell<Option<(i64, u64, Rc<std::collections::HashSet<kxmodel::ElementId>>)>>;

#[derive(Default)]
pub struct Workspace {
    pub session: Option<Session>,
    pub path: Option<PathBuf>,
    pub open_ms: f64,
    pub error: Option<String>,
    /// change counter: rises with every change
    pub gen: u64,
    pub(crate) page_gen: HashMap<i64, u64>,
    items: HashMap<i64, (ItemsGen, Arc<Vec<Item>>)>,
    /// hit grid per page for the draw list it is built from (see `page_hits`)
    hit_grids: HashMap<i64, (Arc<Vec<Item>>, Rc<kxmodel::Grid>)>,
    /// caches of the drawing tools per page and revision
    pub(crate) caches: crate::draw::DrawCaches,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// rises with undo, redo and rollback (so the follow-up tells change from navigation)
    pub(crate) navs: u64,
    /// follow-up after changes (`plant::follow`)
    pub(crate) follow: crate::plant::follow::FollowState,
    /// result of a follow-up after a job without the command registry, until the UI fetches it
    pub(crate) followed: Option<crate::plant::follow::FollowOut>,
    /// counter for the numbers of the undo steps (only rises)
    step_seq: u64,
    /// number of new steps (`checkpoint`), unlike `step_seq` without redo: from it `enforce` sees whether an
    /// input or command changed something
    checkpoints: u64,
    /// what the last undo or redo step did (`take_step_note`)
    step_note: String,
    /// selection on `sel_page` as fixed ids: it stays valid when things before it are deleted or inserted.
    /// `sel()` gives positions for the session's write paths, `set_sel()` sets from positions.
    pub selection: Vec<kxmodel::ElementId>,
    pub sel_page: i64,
    pub(crate) tool: ToolState,
    /// redo list set aside by `checkpoint`, handed back by `drop_checkpoint`
    saved_redo: Option<Vec<Step>>,
    /// an AI command runs (`run_command`): it works in the open proposal instead of being blocked
    pub(crate) ai_command: bool,
    /// the page the interface shows (page-wide commands act on it)
    pub(crate) view_page: i64,
    /// the user's locks (`<Name>.schemagpt/sperren.json`)
    pub(crate) locks: kxsdk::editing::locks::Locks,
    pub(crate) lock_cache: LockCache,
    pub(crate) message: String,
    /// clipboard (copy, cut, paste)
    pub(crate) clip: Option<crate::draw::clipboard::ClipState>,
    /// jumping along references
    pub(crate) jumps: crate::draw::Jumps,
    /// last arrow key step: revision, page, selection after and time (held key = one undo step,
    /// but only within `NUDGE_WINDOW`)
    pub(crate) nudged: Option<(u64, i64, Vec<kxmodel::ElementId>, Instant)>,
    pub book: SymbolBook,
    pub ai: kxagents::runtime::AiRuntime,
    /// plant model from the sidecar (`<Name>.schemagpt.json`)
    pub kp: Option<kxsdk::project::sidecar::KProject>,
    /// navigator, findings and I/O list per revision
    pub(crate) lists: crate::plant::project::ListsCache,
    /// large fields of the last answer to an input (bridge, `draw::wire::InputSent`)
    pub(crate) input_sent: crate::draw::wire::InputSent,
    /// check, simulation and revision view
    pub(crate) chk: crate::check::checks::CheckRt,
    /// media table of the pipe tool: read again only when `Medien.json` changes (not on every mouse move)
    media_cache: std::cell::RefCell<Option<MediaCache>>,
    /// counter of the real reads of the media table (check hook for tests)
    media_loads: std::cell::Cell<u32>,
}

/// Read media table with the state of the file it comes from.
struct MediaCache {
    dir: PathBuf,
    stamp: Option<(std::time::SystemTime, u64)>,
    table: Rc<kxsdk::principle::media::MediaTable>,
}

impl Workspace {
    pub fn open(path: &Path) -> Workspace {
        let mut w = Workspace::default();
        let t = Instant::now();
        match Session::open(path) {
            Ok(mut s) => {
                // terminal plan by strip and number; the project file can choose EWF's order (`load_kproject`)
                s.terminal_order = kxewf::session::listrows::TerminalOrder::Strip;
                let nums: Vec<i64> = s.page_list().iter().map(|(n, _)| *n).collect();
                for n in nums {
                    if let Err(e) = s.ensure_loaded(n) {
                        w.error = Some(format!("Blatt {n}: {e}"));
                    }
                }
                // symbol libraries: drawings with lists and cabinet need them to render
                w.book = SymbolBook::load(&library_paths());
                let libs: Vec<kxewf::library::Library> = w.book.libraries().to_vec();
                s.symbol_lookup = Some(std::sync::Arc::new(move |id: &str| libs.iter().find_map(|l| l.find(id)).and_then(|p| kxewf::library::SymbolFile::load(&p).ok())));
                w.session = Some(s);
                w.path = Some(path.to_path_buf());
                w.load_kproject(path);
                w.load_locks();
                crate::plant::structure::recent_add(path);
            }
            Err(e) => w.error = Some(format!("{}: {e}", path.display())),
        }
        w.open_ms = t.elapsed().as_secs_f64() * 1000.0;
        w.gen = 1;
        w
    }

    /// Media table of the company folder `firma` (`None` = default folder), from the cache while `Medien.json`
    /// is unchanged (modification time and size). The pipe tool asks for it on every mouse move.
    pub(crate) fn media_table(&self, firma: Option<&Path>) -> Rc<kxsdk::principle::media::MediaTable> {
        let dir = firma.map(Path::to_path_buf).unwrap_or_else(crate::base::settings::media_dir);
        let stamp = std::fs::metadata(kxsdk::principle::media::table_path(&dir)).ok().and_then(|m| m.modified().ok().map(|t| (t, m.len())));
        if let Some(c) = self.media_cache.borrow().as_ref() {
            if c.dir == dir && c.stamp == stamp {
                return c.table.clone();
            }
        }
        self.media_loads.set(self.media_loads.get() + 1);
        let table = Rc::new(kxsdk::principle::media::MediaTable::load(&dir));
        *self.media_cache.borrow_mut() = Some(MediaCache { dir, stamp, table: table.clone() });
        table
    }

    /// How often the media table was really read from disk since the start (check hook for tests).
    #[doc(hidden)]
    pub fn media_loads(&self) -> u32 {
        self.media_loads.get()
    }

    pub fn is_open(&self) -> bool {
        self.session.is_some()
    }

    pub fn info(&self) -> WorkspaceInfo {
        let pages = match &self.session {
            Some(s) => s
                .page_list()
                .into_iter()
                .map(|(num, title)| {
                    let doc = s.doc(num);
                    let paper = doc.map(|d| d.header().paper).unwrap_or([0.0, 0.0, 1680.0, 1188.0]);
                    let list = s.model(num).is_some_and(|m| !m.tables.is_empty());
                    let kind = if s.is_principle_sheet(num) {
                        "prinzip"
                    } else if list {
                        "liste"
                    } else {
                        "elektro"
                    };
                    let columns = s.columns(num).map(|c| [c.0, c.1, c.2 as f64]);
                    PageInfo { num, title, paper, gen: self.page_gen.get(&num).copied().unwrap_or(0), kind, columns }
                })
                .collect(),
            None => vec![],
        };
        WorkspaceInfo {
            path: self.path.as_ref().map(|p| p.display().to_string()),
            pages,
            gen: self.gen,
            open_ms: self.open_ms,
            error: self.error.clone(),
            dirty: self.session.as_ref().map(|s| s.is_dirty()).unwrap_or(false),
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            flags: self.flags(),
        }
    }

    /// Reason why no other schematic may be opened now: an AI proposal is open or an AI request runs.
    /// Applies also if the user wants to discard unsaved changes.
    pub fn switch_blocker(&self) -> Option<String> {
        if self.proposal_open() {
            Some("Ein Vorschlag der KI ist noch offen: erst übernehmen oder verwerfen, dann das andere Schema öffnen.".into())
        } else if self.ai_busy() || self.ai.sessions.iter().any(|s| matches!(s.status, kxagents::agents::Status::Running | kxagents::agents::Status::Waiting)) {
            Some("Eine KI-Anfrage läuft noch: erst abwarten oder anhalten, dann das andere Schema öffnen.".into())
        } else {
            None
        }
    }

    /// Replaces this document with `new` (another schematic opened): the clipboard and the AI state (agents,
    /// settings, resting sessions) stay, everything that hung on the old schematic does not.
    pub fn replace_with(&mut self, mut new: Workspace) {
        new.clip = self.clip.take();
        let mut ai = std::mem::take(&mut self.ai);
        ai.changed_pages.clear();
        ai.proposal = None;
        ai.bump();
        new.ai = ai;
        *self = new;
    }

    /// The page the UI shows: commands without a selection act on it.
    pub fn set_view_page(&mut self, num: i64) {
        self.view_page = num;
        if self.selection.is_empty() && self.session.as_ref().and_then(|s| s.doc(num)).is_some() {
            self.sel_page = num;
        }
    }

    /// Whether an object may be selected: the form (frame, title block) is locked.
    pub fn selectable(&self, page: i64) -> impl Fn(kxmodel::ElementId) -> bool + '_ {
        let m = self.session.as_ref().and_then(|s| s.model(page));
        let locked = self.locked_set(page);
        move |o| m.as_ref().is_some_and(|m| m.has(o) && !m.is_form(o)) && !locked.contains(&o)
    }

    /// State for the ribbon: unsaved changes, undo and redo possible.
    pub fn flags(&self) -> Flags {
        Flags {
            dirty: self.session.as_ref().map(|s| s.is_dirty()).unwrap_or(false),
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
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
            tag_rule: self.tag_rule_on(),
            tag_pattern: self.tag_pattern(),
        }
    }

    pub fn set_message(&mut self, m: impl Into<String>) {
        self.message = m.into();
    }

    pub fn take_message(&mut self) -> String {
        std::mem::take(&mut self.message)
    }
}
