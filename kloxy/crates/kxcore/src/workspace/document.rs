//! The open document and what follows from it: session, plant data, symbol book, locks, change counters, undo
//! history and the caches derived from the document.

use super::history::Step;
use super::LockCache;
use crate::base::symbols::SymbolBook;
use crate::draw::pagejob::ItemsGen;
use kxewf::draw::Item;
use kxewf::session::Session;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Default)]
pub struct Document {
    pub session: Option<Session>,
    pub path: Option<PathBuf>,
    pub open_ms: f64,
    pub error: Option<String>,
    /// change counter: rises with every change
    pub gen: u64,
    pub(crate) page_gen: HashMap<i64, u64>,
    pub(super) items: HashMap<i64, (ItemsGen, Arc<Vec<Item>>)>,
    /// hit grid per page for the draw list it is built from (see `page_hits`)
    pub(super) hit_grids: HashMap<i64, (Arc<Vec<Item>>, Rc<kxmodel::Grid>)>,
    pub(super) undo: Vec<Step>,
    pub(super) redo: Vec<Step>,
    /// redo list set aside by `checkpoint`, handed back by `drop_checkpoint`
    pub(super) saved_redo: Option<Vec<Step>>,
    /// rises with undo, redo and rollback (so the follow-up tells change from navigation)
    pub(crate) navs: u64,
    /// counter for the numbers of the undo steps (only rises)
    pub(super) step_seq: u64,
    /// number of new steps (`checkpoint`), unlike `step_seq` without redo: from it `enforce` sees whether an
    /// input or command changed something
    pub(super) checkpoints: u64,
    /// what the last undo or redo step did (`take_step_note`)
    pub(super) step_note: String,
    /// follow-up after changes (`plant::follow`)
    pub(crate) follow: crate::plant::follow::FollowState,
    /// result of a follow-up after a job without the command registry, until the UI fetches it
    pub(crate) followed: Option<crate::plant::follow::FollowOut>,
    /// the user's locks (`<Name>.schemagpt/sperren.json`)
    pub(crate) locks: kxsdk::editing::locks::Locks,
    pub(crate) lock_cache: LockCache,
    pub book: SymbolBook,
    /// plant model from the sidecar (`<Name>.schemagpt.json`)
    pub kp: Option<kxsdk::project::sidecar::KProject>,
    /// navigator, findings and I/O list per revision
    pub(crate) lists: crate::plant::project::ListsCache,
    /// check, simulation and revision view
    pub(crate) chk: crate::check::checks::CheckRt,
    /// messages of work on the document for the user (side files that could not be written); `Workspace::take_message`
    /// hands them on
    pub(crate) notes: Vec<String>,
    /// the open AI proposal and the guard for project-wide work
    pub proposal: super::proposal_slot::ProposalSlot,
}

impl Document {
    /// Numbers of all pages of the project in page order (empty without a schematic).
    pub fn page_nums(&self) -> Vec<i64> {
        self.session.as_ref().map(|s| s.page_nums()).unwrap_or_default()
    }

    /// Numbers of the pages loaded in the session, ascending.
    pub fn loaded_pages(&self) -> Vec<i64> {
        self.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default()
    }
}
