//! The core's document: session, page caches, selection, undo and saving.
//! One owner of the state, without a UI.

use crate::base::symbols::{library_paths, SymbolBook};
use crate::draw::pagejob::{ItemsGen, PageJob, PageOut};
use crate::draw::tools::ToolState;
use kxewf::draw::Item;
use kxewf::session::{Delta, Session, Snapshot};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

const UNDO_LIMIT: usize = 80;

/// Arrow key steps closer together than this stay one undo step (held key).
pub const NUDGE_WINDOW: std::time::Duration = std::time::Duration::from_millis(800);

/// Parts of the sidecar that belong to an undo step (locks, page kinds, plant names, list pages
/// and the links of texts and data point marks with principle symbols; everything that hangs on page and object numbers).
#[derive(Clone)]
pub(crate) struct Side {
    locks: kxsdk::editing::locks::Locks,
    sheet_kinds: std::collections::BTreeMap<i64, kxsdk::project::sheetkind::SheetKind>,
    anlagen: std::collections::BTreeMap<String, String>,
    /// letter profile in the sidecar and the session
    tag_profile: String,
    profile_id: Option<String>,
    /// pages of the list pages per kind (`table_pages`)
    table_pages: std::collections::BTreeMap<String, Vec<i64>>,
    /// text groups at principle symbols (page, symbol number) and data point marks: hang on objects of the schematic
    princ_labels: Vec<kxsdk::principle::label::PrincipleLabel>,
    dp_marks: Vec<kxsdk::principle::marks::DpMarks>,
    /// reference texts at the electrical device into the principle (`kxsdk::principle::xrefs`)
    elec_refs: Vec<kxsdk::principle::label::PrincipleLabel>,
    /// tagging rule and tags fixed by hand
    tag_rule: String,
    tag_pattern: String,
    tag_opts: (bool, bool, bool),
    fixed_tags: Vec<kxmodel::DeviceId>,
    /// PLC hardware (stations, modules, channel assignment)
    plc: kxplc::PlcProject,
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
    before: Option<kxewf::session::Before>,
}

/// A step in the undo history: its parts (several if a command calls another with a step of its own),
/// if needed with the sidecar state before.
pub(crate) struct Step {
    id: u64,
    parts: Vec<Part>,
    side: Option<Side>,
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
    /// snap candidates per page and revision (see `draw::snap`)
    pub(crate) snap_cache: crate::draw::snap::SnapCache,
    /// wire geometry per page and revision (preview of the wire tool, hover; see `draw::linetool`)
    pub(crate) geom_cache: crate::draw::linetool::GeomCache,
    pub(crate) hover_cache: crate::draw::linetool::HoverCache,
    /// net graph of a page per revision (connection proposals, see `draw::autoconnect`)
    pub(crate) net_cache: std::cell::RefCell<Option<(i64, u64, Rc<kxewf::session::nets::PageGraph>)>>,
    /// anchor points of the selection per page, revision and selection (see `draw::feedback`)
    pub(crate) grip_cache: crate::draw::feedback::GripCache,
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
    /// history of visited references (Alt+←/→) and the jump request to the UI
    pub(crate) xnav: crate::draw::xlink::NavState,
    pub(crate) goto: Option<crate::draw::xlink::Goto>,
    /// page from which a reference with several targets is chosen
    pub(crate) xfrom: i64,
    /// last arrow key step: revision, page, selection after and time (held key = one undo step,
    /// but only within `NUDGE_WINDOW`)
    pub(crate) nudged: Option<(u64, i64, Vec<kxmodel::ElementId>, Instant)>,
    pub book: SymbolBook,
    pub ai: kxagents::runtime::AiRuntime,
    /// plant model from the sidecar (`<Name>.schemagpt.json`)
    pub kp: Option<kxsdk::project::sidecar::KProject>,
    pub(crate) nav_cache: Option<(u64, Vec<kxplant::lists::NavInfo>)>,
    pub(crate) io_cache: Option<(u64, Vec<kxplant::lists::IoRow>)>,
    pub(crate) problems_cache: Option<(u64, Vec<kxplant::lists::Problem>)>,
    /// revision for which a worker computes the three lists (`plant::project::ListsJob`)
    pub(crate) lists_sent: Option<u64>,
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

    // ---------------------------------------------------------------- Draw list

    /// The draw list of a page, from the cache while the page has not changed.
    pub fn page_items(&mut self, num: i64) -> Arc<Vec<Item>> {
        let job = self.page_job(num);
        let it = job.items();
        self.take_items(job.num, job.gen, it.clone());
        it
    }

    /// Draw list and its hit grid (`geometry::item_grid`), built once per draw list: hits and nearness
    /// search in buckets instead of all primitives of the page.
    pub(crate) fn page_hits(&mut self, num: i64) -> (Arc<Vec<Item>>, Rc<kxmodel::Grid>) {
        let items = self.page_items(num);
        if let Some((built, grid)) = self.hit_grids.get(&num) {
            if Arc::ptr_eq(built, &items) {
                return (items, grid.clone());
            }
        }
        let grid = Rc::new(crate::base::geometry::item_grid(&items));
        self.hit_grids.insert(num, (items.clone(), grid.clone()));
        (items, grid)
    }

    /// The picture of a page for the UI: draw list with hints, encoded, and the computing time (µs).
    pub fn page_bytes(&mut self, num: i64) -> (Vec<u8>, u64) {
        let out = self.page_job(num).run();
        self.take_page(&out);
        (out.bytes, out.us)
    }

    /// Job for the picture of a page: on a read copy, so it can be computed outside the core
    /// thread. The draw list from the cache goes along if it fits the revision.
    pub fn page_job(&self, num: i64) -> PageJob {
        let gen = self.items_gen(num);
        let items = self.items.get(&num).filter(|(g, _)| *g == gen).map(|(_, it)| it.clone());
        PageJob { view: self.session.as_ref().map(|s| s.read_view()), num, gen, items }
    }

    /// Result of a [`PageJob`]: the newly computed draw list goes into the cache if the page still has the
    /// revision of the job.
    pub fn take_page(&mut self, out: &PageOut) {
        if let Some(it) = &out.built {
            self.take_items(out.num, out.gen, it.clone());
        }
    }

    /// Revision a draw list is valid for (see `PageJob::gen`).
    fn items_gen(&self, num: i64) -> ItemsGen {
        (self.page_gen.get(&num).copied().unwrap_or(0), self.session.as_ref().and_then(|s| s.doc(num)).map_or(0, |d| d.gen()))
    }

    fn take_items(&mut self, num: i64, gen: ItemsGen, it: Arc<Vec<Item>>) {
        if self.items_gen(num) == gen {
            self.items.insert(num, (gen, it));
        }
    }

    // ---------------------------------------------------------------- Changes

    fn new_step(&mut self, snap: Snapshot) -> Step {
        self.step_seq += 1;
        Step { id: self.step_seq, parts: vec![Part::Open(snap)], side: None }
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
        let Some(s) = self.session.as_mut() else { return };
        for step in steps {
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

    /// An undo step before a change. Clears the redo list.
    pub fn checkpoint(&mut self) {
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
        self.undo.push(Step { id: self.step_seq, parts, side: None });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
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
            locks: self.locks.clone(),
            sheet_kinds: self.kp.as_ref().map(|k| k.sheet_kinds.clone()).unwrap_or_default(),
            anlagen: self.kp.as_ref().map(|k| k.anlagen.clone()).unwrap_or_default(),
            tag_profile: self.kp.as_ref().map(|k| k.tag_profile.clone()).unwrap_or_default(),
            profile_id: self.session.as_ref().map(|s| s.tag_profile.id().to_string()),
            table_pages: self.kp.as_ref().map(|k| k.table_pages.clone()).unwrap_or_default(),
            princ_labels: self.kp.as_ref().map(|k| k.plant.princ_labels.clone()).unwrap_or_default(),
            dp_marks: self.kp.as_ref().map(|k| k.plant.dp_marks.clone()).unwrap_or_default(),
            elec_refs: self.kp.as_ref().map(|k| k.plant.elec_refs.clone()).unwrap_or_default(),
            tag_rule: self.kp.as_ref().map(|k| k.tag_rule.clone()).unwrap_or_default(),
            tag_pattern: self.kp.as_ref().map(|k| k.tag_pattern.clone()).unwrap_or_default(),
            tag_opts: self.kp.as_ref().map(|k| (k.tag_reorder, k.tag_split_strips, k.tag_cables_serial)).unwrap_or_default(),
            fixed_tags: self.kp.as_ref().map(|k| k.fixed_tags.clone()).unwrap_or_default(),
            plc: self.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default(),
        }
    }

    /// The last step (after `checkpoint`) also changes locks, page kinds, plant names, list pages or principle labels: remember their state
    /// with the step, so undo and redo take them along. Call before the first change of these parts.
    pub(crate) fn mark_side(&mut self) {
        let side = self.capture_side();
        if let Some(step) = self.undo.last_mut() {
            if step.side.is_none() {
                step.side = Some(side);
            }
        }
    }

    /// Restores the sidecar parts of a step and writes the files again. Errors go into the message.
    fn restore_side(&mut self, side: Side) {
        self.locks = side.locks;
        *self.lock_cache.borrow_mut() = None;
        self.tool.locked_click = None;
        if let Some(kp) = self.kp.as_mut() {
            kp.sheet_kinds = side.sheet_kinds;
            kp.anlagen = side.anlagen;
            kp.tag_profile = side.tag_profile;
            kp.table_pages = side.table_pages;
            kp.plant.princ_labels = side.princ_labels;
            kp.plant.dp_marks = side.dp_marks;
            kp.plant.elec_refs = side.elec_refs;
            kp.tag_rule = side.tag_rule;
            kp.tag_pattern = side.tag_pattern;
            (kp.tag_reorder, kp.tag_split_strips, kp.tag_cables_serial) = side.tag_opts;
            kp.fixed_tags = side.fixed_tags;
            kp.plc = side.plc;
            self.nav_cache = None;
            self.io_cache = None;
            self.problems_cache = None;
            if let Some(s) = self.session.as_mut() {
                kxsdk::project::sheetkind::apply(kp, s);
            }
        }
        if let (Some(id), Some(s)) = (side.profile_id.as_deref(), self.session.as_mut()) {
            s.tag_profile = kxewf::session::designation::Profile::from_id(id);
        }
        let mut errs: Vec<String> = Vec::new();
        if let Err(e) = self.save_locks() {
            errs.push(format!("Sperren konnten nicht gespeichert werden: {e}"));
        }
        if let Err(e) = crate::docs::projdata::sidecar_save(self) {
            errs.push(e);
        }
        if !errs.is_empty() {
            self.message = errs.join(" ");
        }
    }

    /// An AI proposal is open. It lies next to the user's work: drawing and undo go on,
    /// saving and project-wide commands wait until it is accepted or discarded (`commands::exec_core`).
    pub fn proposal_open(&self) -> bool {
        self.ai.proposal.is_some()
    }

    /// Folds the last step into the one before: a command that calls another command with a step of its own stays
    /// one undo step (the older snapshot applies).
    pub(crate) fn fold_last_step(&mut self) {
        if self.undo.len() < 2 {
            return;
        }
        let last = self.undo.pop().expect("Länge geprüft");
        if let Some(prev) = self.undo.last_mut() {
            prev.parts.extend(last.parts);
            if prev.side.is_none() {
                prev.side = last.side;
            }
        }
    }

    /// The last step was no change after all: drop the snapshot again.
    pub fn drop_checkpoint(&mut self) {
        self.undo.pop();
        if let Some(r) = self.saved_redo.take() {
            self.redo = r;
        }
    }

    /// Page `num` changed: rebuild the draw list, the counter rises.
    pub fn touch(&mut self, num: i64) {
        self.gen += 1;
        self.page_gen.insert(num, self.gen);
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

    /// Test hook: the last arrow step is `age` old, whatever the machine took for the steps since.
    pub fn set_nudge_age(&mut self, age: std::time::Duration) {
        if let Some(n) = self.nudged.as_mut() {
            let now = Instant::now();
            n.3 = now.checked_sub(age).unwrap_or(now);
        }
    }

    /// AI command: the steps it created since `mark` merge into the open proposal (whose snapshot
    /// covers them). If one of them changed project data next to the schematic (locks, page kinds …), the proposal does not cover
    /// that on discard: then everything since `mark` is taken back and `false` returned.
    pub(crate) fn fold_steps_since(&mut self, mark: u64) -> bool {
        let mut popped: Vec<Step> = Vec::new();
        while self.undo.last().map(|s| s.id > mark).unwrap_or(false) {
            popped.extend(self.undo.pop());
        }
        self.saved_redo = None;
        if !popped.iter().any(|s| s.side.is_some()) {
            return true;
        }
        // the earliest remembered state of the project data (the oldest step is taken out last)
        let side = popped.iter_mut().rev().find_map(|s| s.side.take());
        // take back newest first: afterwards the state before the command applies
        self.unwind(popped);
        if let Some(side) = side {
            self.restore_side(side);
        }
        self.touch_all();
        false
    }

    /// Mark for `recover_after_panic`: number of the top undo step before a job.
    pub fn step_mark(&self) -> u64 {
        self.undo.last().map(|s| s.id).unwrap_or(0)
    }

    /// After a panic in the middle of a job: steps the job created since `mark` are taken back
    /// (the session goes to the state before, the redo list comes back), all pages are redrawn.
    /// Returns `true` if something was taken back.
    pub fn recover_after_panic(&mut self, mark: u64) -> bool {
        let rolled = self.take_back_since(mark);
        self.selection.clear();
        self.nav_cache = None;
        self.io_cache = None;
        self.problems_cache = None;
        rolled
    }

    /// Takes back the steps created after number `mark`: the session goes to the state before, the
    /// redo list comes back, all pages are redrawn. `true` if there were such steps.
    fn take_back_since(&mut self, mark: u64) -> bool {
        // newest first; the oldest has the state before
        let mut popped: Vec<Step> = Vec::new();
        while self.undo.last().map(|s| s.id > mark).unwrap_or(false) {
            popped.extend(self.undo.pop());
        }
        let rolled = !popped.is_empty();
        let side = popped.last_mut().and_then(|s| s.side.take());
        self.unwind(popped);
        if let Some(side) = side {
            self.restore_side(side);
        }
        if let Some(r) = self.saved_redo.take() {
            if self.redo.is_empty() {
                self.redo = r;
            }
        }
        self.touch_all();
        rolled
    }

    /// State before an input or command, for [`Workspace::enforce`]. Costs hardly anything (pointers to the pages).
    pub(crate) fn rule_guard(&self) -> Guard {
        Guard { seq: self.step_seq, made: self.checkpoints, before: self.session.as_ref().map(|s| s.before()) }
    }

    /// Rules in one place: if the input or command created a step since `g`,
    /// `kxsdk::rules` checks the new state. On a violation everything since `g` goes back; the domain message is returned.
    /// Undo and redo create no step: they restore states that were checked already.
    pub(crate) fn enforce(&mut self, g: Guard) -> Option<String> {
        if self.checkpoints == g.made {
            return None;
        }
        let before = g.before?;
        let refusal = kxsdk::rules::check(self.session.as_ref()?, &before, &self.locks).err()?;
        if !self.take_back_since(g.seq) {
            // the step is gone already, the change is not: only the pages back
            if let Some(s) = self.session.as_mut() {
                before.restore_pages(s);
            }
            self.touch_all();
        }
        Some(refusal.text)
    }

    /// Runs `f` and catches a panic: instead of crashing a message comes, the half done step is
    /// taken back (`recover_after_panic`).
    pub fn run_guarded<R>(&mut self, f: impl FnOnce(&mut Workspace) -> R) -> Result<R, String> {
        let mark = self.step_mark();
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

    /// Is there an undo step?
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub(crate) fn touch_all(&mut self) {
        self.gen += 1;
        let nums: Vec<i64> = self.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default();
        for n in nums {
            self.page_gen.insert(n, self.gen);
        }
    }

    pub fn undo(&mut self) -> bool {
        if self.session.is_none() {
            return false;
        }
        let Some(mut step) = self.undo.pop() else { return false };
        self.navs += 1;
        let cur_side = step.side.as_ref().map(|_| self.capture_side());
        // the step is done: take back its change, it moves into the redo list
        self.close_step(&mut step);
        let s = self.session.as_mut().expect("Schema offen: undo prüft session weiter oben");
        for part in step.parts.iter().rev() {
            if let Part::Closed(d) = part {
                d.revert(s);
            }
        }
        self.step_note = step_note(&step.parts);
        let side = std::mem::replace(&mut step.side, cur_side);
        self.redo.push(step);
        if let Some(side) = side {
            self.restore_side(side);
        }
        self.selection.clear();
        self.touch_all();
        true
    }

    /// What the last undo or redo step did, briefly ("Gerät -K1 verschoben"); empty if it was
    /// nothing on the schematic (only project data).
    pub fn take_step_note(&mut self) -> String {
        std::mem::take(&mut self.step_note)
    }

    /// Like `undo`, but the step does not go into the redo list (it was never wanted: the point of a double click).
    pub(crate) fn undo_discard(&mut self) -> bool {
        let done = self.undo();
        if done {
            self.redo.pop();
        }
        done
    }

    pub fn redo(&mut self) -> bool {
        if self.session.is_none() {
            return false;
        }
        let Some(mut step) = self.redo.pop() else { return false };
        self.navs += 1;
        let cur_side = step.side.as_ref().map(|_| self.capture_side());
        // the step before is done (its end is the current state)
        if let Some(snap) = self.session.as_ref().map(|s| s.snapshot()) {
            self.close_top(&snap);
        }
        let s = self.session.as_mut().expect("Schema offen: redo prüft session weiter oben");
        for part in step.parts.iter() {
            if let Part::Closed(d) = part {
                d.apply(s);
            }
        }
        self.step_note = step_note(&step.parts);
        let side = std::mem::replace(&mut step.side, cur_side);
        self.step_seq += 1;
        step.id = self.step_seq;
        self.undo.push(step);
        if let Some(side) = side {
            self.restore_side(side);
        }
        self.selection.clear();
        self.touch_all();
        true
    }

    /// Saves. Returns the path of the backup copy of the original if one was made.
    pub fn save(&mut self) -> Result<Option<PathBuf>, String> {
        let Some(s) = self.session.as_mut() else { return Err("Kein Schema geöffnet".into()) };
        let r = s.save().map_err(|e| e.to_string())?;
        // PLC data names symbols by their number: follow up after renumbering
        crate::plant::plcdraw::follow_renumbering(self);
        self.gen += 1;
        Ok(r)
    }

    /// Save as: copy of the schematic with plant model and locks at `target` (an `.ewf` folder, must not
    /// exist); afterwards the copy is the open schematic, the original stays unchanged.
    pub fn save_as(&mut self, target: &Path) -> Result<PathBuf, String> {
        let mut target = target.to_path_buf();
        if self.session.as_ref().map(|s| matches!(s.container, kxewf::session::Container::Project(_))).unwrap_or(false) && target.extension().map(|e| !e.eq_ignore_ascii_case("ewf")).unwrap_or(true) {
            let mut n = target.as_os_str().to_owned();
            n.push(".ewf");
            target = PathBuf::from(n);
        }
        let old = self.session.as_ref().and_then(kxsdk::project::sidecar::schema_path).ok_or("Kein Schema geöffnet")?;
        let s = self.session.as_mut().expect("Schema offen: schema_path weiter oben gelesen");
        s.save_as(&target).map_err(|e| e.to_string())?;
        crate::plant::plcdraw::follow_renumbering(self);
        // From here the copy is the open schematic: path, plant model and locks point to it first (what is in memory
        // rules); errors with the side data become a warning, not a failure.
        let old_key = self.path.as_ref().map(|p| p.to_string_lossy().to_string());
        self.path = Some(target.clone());
        self.lock_cache.replace(None);
        let mut warn: Vec<String> = Vec::new();
        // project agents (and their sessions) move with the schematic
        if let Some(old_key) = old_key {
            if let Err(e) = self.agents_follow_project(&old_key, &target.to_string_lossy()) {
                warn.push(e);
            }
        }
        // `<Name>.schemagpt.json` and `<Name>.schemagpt/` are shared by `.ewd` and `.ewf` of the same name: if the target already has
        // the other kind, its files stay untouched
        let shared = {
            let other = match target.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
                Some("ewf") => Some("ewd"),
                Some("ewd") => Some("ewf"),
                _ => None,
            };
            other.map(|o| target.with_extension(o).exists()).unwrap_or(false)
        };
        let (so, sn) = (kxsdk::project::sidecar::sidecar_path(&old), kxsdk::project::sidecar::sidecar_path(&target));
        let (od, nd) = (kxsdk::editing::locks::locks_path(&old).parent().map(|p| p.to_path_buf()), kxsdk::editing::locks::locks_path(&target).parent().map(|p| p.to_path_buf()));
        if shared {
            warn.push("Neben dem Ziel liegt ein gleichnamiges Schema der anderen Art (.ewd/.ewf): dessen Projektdatei und Sperren bleiben unverändert, die Kopie hat keine eigenen.".to_string());
        } else {
            let _ = std::fs::remove_file(&sn);
            if so.is_file() {
                if let Err(e) = std::fs::copy(&so, &sn) {
                    warn.push(format!("Anlagenmodell konnte nicht kopiert werden: {e}"));
                }
            }
            // the folder `<Name>.schemagpt/` (locks, project folders, …) belongs to it; leftovers at the target disappear
            if let (Some(od), Some(nd)) = (od, nd) {
                let _ = std::fs::remove_dir_all(&nd);
                if od.is_dir() {
                    if let Err(e) = kxewf::session::copy_dir(&od, &nd) {
                        warn.push(format!("Zusatzdaten konnten nicht kopiert werden: {e}"));
                    }
                }
            }
            // write plant model and locks from memory too (in case copying failed)
            if self.kp.is_some() {
                if let Err(e) = crate::docs::projdata::sidecar_save(self) {
                    warn.push(e);
                }
            }
            if let Err(e) = self.save_locks() {
                warn.push(format!("Sperren konnten nicht gespeichert werden: {e}"));
            }
        }
        crate::plant::structure::recent_add(&target);
        self.touch_all();
        if !warn.is_empty() {
            self.message = format!("Gespeichert, aber: {}", warn.join(" "));
        }
        Ok(target)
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

    /// Positions of the selection in the object list of `sel_page`, in selection order; what no longer exists is dropped.
    /// Only for tests that find objects through the object list; domain logic uses `sel_ids` (ratchet `raw_access.rs`).
    #[doc(hidden)]
    pub fn sel(&self) -> Vec<usize> {
        use kxewf::model::Slot;
        let Some(m) = self.session.as_ref().and_then(|s| s.model(self.sel_page)) else { return Vec::new() };
        self.selection.iter().filter(|id| m.has(**id)).map(|id| id.slot_in(&m)).collect()
    }

    /// Sets the selection on `sel_page` from positions of the object list (first `sel_page`, then this). Only for tests.
    #[doc(hidden)]
    pub fn set_sel(&mut self, slots: impl IntoIterator<Item = usize>) {
        use kxewf::model::Slot;
        let Some(m) = self.session.as_ref().and_then(|s| s.model(self.sel_page)) else {
            self.selection.clear();
            return;
        };
        self.selection = slots.into_iter().filter(|i| m.at_pos(*i).is_some()).map(|i| i.eid(&m)).collect();
    }

    /// Sets the selection on page `page` from positions. Only for tests; domain logic uses `select_ids`.
    #[doc(hidden)]
    pub fn select(&mut self, page: i64, slots: impl IntoIterator<Item = usize>) {
        self.sel_page = page;
        self.set_sel(slots);
    }

    /// Ids of the selection that still exist on `sel_page` (in selection order).
    pub fn sel_ids(&self) -> Vec<kxmodel::ElementId> {
        let Some(m) = self.session.as_ref().and_then(|s| s.model(self.sel_page)) else { return Vec::new() };
        self.selection.iter().copied().filter(|id| m.has(*id)).collect()
    }

    /// Sets the selection on page `page` from ids; what does not exist there is dropped.
    pub fn select_ids(&mut self, page: i64, ids: impl IntoIterator<Item = kxmodel::ElementId>) {
        self.sel_page = page;
        let m = self.session.as_ref().and_then(|s| s.model(page));
        let mut seen = std::collections::HashSet::new();
        self.selection = ids.into_iter().filter(|id| m.as_ref().is_some_and(|m| m.has(*id)) && seen.insert(*id)).collect();
    }

    /// Id of the object at position `slot` (tests that find objects through the object list).
    #[cfg(test)]
    pub(crate) fn id_at(&self, page: i64, slot: usize) -> kxmodel::ElementId {
        self.session.as_ref().and_then(|s| s.model(page)).and_then(|m| m.at_pos(slot)).expect("Objekt auf dem Blatt")
    }

    pub(crate) fn sel_units(&self) -> usize {
        let Some(m) = self.session.as_ref().and_then(|s| s.model(self.sel_page)) else { return self.selection.len() };
        let mut keys = std::collections::BTreeSet::new();
        for i in self.sel_ids() {
            keys.insert(m.group_of(i).map(|g| g.id).unwrap_or(i));
        }
        keys.len()
    }

    /// Draw list of a symbol (preview and ghost) in binary format; paper = frame of the symbol.
    pub fn symbol_bytes(&mut self, id: &str) -> Option<Vec<u8>> {
        let (items, frame) = self.book.items(id)?;
        let h = kxewf::doc::PageHeader { paper: frame, ..Default::default() };
        Some(kxrender::picture::encode_page(&h, &items))
    }

    /// Like `symbol_bytes`, rotated (quarters, 0 to 3) and optionally mirrored: the ghost of the symbol tool.
    pub fn symbol_bytes_rot(&mut self, id: &str, rot: u8, mirror: bool) -> Option<Vec<u8>> {
        let (items, frame) = self.book.items_ops(id, &kxewf::session::ops_of(rot, mirror))?;
        let h = kxewf::doc::PageHeader { paper: frame, ..Default::default() };
        Some(kxrender::picture::encode_page(&h, &items))
    }

    pub fn set_message(&mut self, m: impl Into<String>) {
        self.message = m.into();
    }

    pub fn take_message(&mut self) -> String {
        std::mem::take(&mut self.message)
    }
}
