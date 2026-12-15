//! The open document and what follows from it: session, plant data, symbol book, change counters, undo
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

/// A sheet as the project-wide checks read it: id, number and model.
pub type SheetModel = (kxmodel::SheetId, i64, Arc<kxmodel::Sheet>);

/// Number of an open document, unique in the process: a draw list of another document never fits (a kloxy project has no
/// revision counter of its own like the EWF sheets have).
pub(crate) struct DocUid(pub(crate) u64);

impl Default for DocUid {
    fn default() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        DocUid(u64::MAX - NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

/// A form file open in the form editor: where it is, and what it was read as.
pub struct FormLink {
    pub path: PathBuf,
    pub read: kxadapter::ewf::FormRead,
}

#[derive(Default)]
pub struct Document {
    /// the open EWF project; `None` on a kloxy project
    pub session: Option<Session>,
    /// the open kloxy project; `None` on an EWF project
    pub kloxy: Option<kxkxp::store::Project>,
    pub path: Option<PathBuf>,
    /// the EWF project the open kloxy project is the twin of (saving writes it back)
    pub twin: Option<super::twin::TwinLink>,
    /// the form file the open kloxy project is the form of (saving writes it back)
    pub form_file: Option<FormLink>,
    /// what the user should read when the document opened (`WorkspaceInfo::notice`)
    pub open_notice: Option<String>,
    pub open_ms: f64,
    pub error: Option<String>,
    /// change counter: rises with every change
    pub gen: u64,
    pub(crate) uid: DocUid,
    pub(crate) page_gen: HashMap<i64, u64>,
    pub(super) items: HashMap<i64, (ItemsGen, Arc<Vec<Item>>)>,
    /// hit grid per page for the draw list it is built from (see `page_hits`)
    pub(super) hit_grids: HashMap<i64, (Arc<Vec<Item>>, Rc<kxmodel::Grid>)>,
    pub(super) undo: Vec<Step>,
    pub(super) redo: Vec<Step>,
    /// undo and redo on a kloxy project
    pub(super) kloxy_steps: super::edit::KloxySteps,
    /// redo list set aside by `checkpoint`, handed back by `drop_checkpoint`
    pub(super) saved_redo: Option<Vec<Step>>,
    /// rises with undo, redo and rollback (so the follow-up tells change from navigation)
    pub(crate) navs: u64,
    /// counter for the numbers of the undo steps (only rises)
    pub(super) step_seq: u64,
    /// number of new steps (`checkpoint`), unlike `step_seq` without redo: from it `enforce` sees whether an
    /// input or command changed something
    pub(super) checkpoints: u64,
    /// number of changes joined into the last step without a new one (a key held down): `enforce` checks them too
    pub(crate) joins: u64,
    /// what the last undo or redo step did (`take_step_note`)
    pub(super) step_note: String,
    /// follow-up after changes (`plant::follow`)
    pub(crate) follow: crate::plant::follow::FollowState,
    /// result of a follow-up after a job without the command registry, until the UI fetches it
    pub(crate) followed: Option<crate::plant::follow::FollowOut>,
    pub(crate) lock_cache: LockCache,
    pub book: SymbolBook,
    /// plant model from the sidecar (`<Name>.kx.json`)
    pub kp: Option<kxsdk::project::sidecar::KProject>,
    /// the last undo step the project records were saved with (steps after it that hold records are unsaved changes)
    pub(crate) records_saved_step: std::cell::Cell<u64>,
    /// the project records changed outside an undo step (settings, marks) and are not in the project file yet
    pub(crate) kp_unsaved: std::cell::Cell<bool>,
    /// the project the schematic belongs to (`<Name>.kxp`, found upward from it)
    pub project: Option<crate::docs::solution::ProjectLink>,
    /// a project file on the way that could not be read
    pub(crate) project_error: Option<String>,
    /// the project the schematic left by undoing its joining; redo joins it again
    pub(crate) project_left: Option<crate::docs::solution::ProjectLink>,
    /// project files whose creation was undone: deleted at the next save, like the file of a sheet that left the book
    pub(crate) project_files_gone: Vec<PathBuf>,
    /// project values taken over when the schematic opened
    pub(crate) project_taken: usize,
    /// the tags of the devices at the last look (`follow_device_scopes`)
    pub(crate) seen_tags: Option<crate::docs::devicescopes::SeenTags>,
    /// the devices of the other schematics of the project by file, for the quantities of offers
    pub(crate) side_devices: HashMap<PathBuf, crate::docs::offerdevices::SideDevices>,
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

/// What a worker thread reads from a kloxy document: a read copy of the project and the records beside it.
pub(crate) struct KloxyView {
    project: kxkxp::store::Project,
    kp: Option<kxsdk::project::sidecar::KProject>,
    gen: u64,
}

impl KloxyView {
    /// The document the copy is read through; made in the worker, since a document is not sent between threads.
    pub(crate) fn document(self) -> Document {
        Document { kloxy: Some(self.project), kp: self.kp, gen: self.gen, ..Document::default() }
    }
}

impl Document {
    /// Numbers of all pages of the project in page order (empty without a schematic).
    pub fn page_nums(&self) -> Vec<i64> {
        match (&self.session, &self.kloxy) {
            (Some(s), _) => s.page_nums(),
            (None, Some(k)) => k.folder.data.project.sheets.iter().map(|e| e.number).collect(),
            _ => Vec::new(),
        }
    }

    /// Numbers of the pages loaded, ascending (a kloxy project reads all when it opens).
    pub fn loaded_pages(&self) -> Vec<i64> {
        match (&self.session, &self.kloxy) {
            (Some(s), _) => s.pages.keys().copied().collect(),
            (None, Some(_)) => {
                let mut n = self.page_nums();
                n.sort();
                n
            }
            _ => Vec::new(),
        }
    }

    /// A read copy of the open kloxy project for a worker thread; `None` on an EWF project.
    pub(crate) fn kloxy_view(&self) -> Option<KloxyView> {
        let project = self.kloxy.as_ref()?.read_view();
        Some(KloxyView { project, kp: self.kp.clone(), gen: self.gen })
    }

    /// The open project as a book of sheets, on either store.
    pub fn book(&self) -> Option<&dyn kxmodel::edit::Book> {
        match (&self.session, &self.kloxy) {
            (Some(s), _) => Some(s),
            (None, Some(k)) => Some(k),
            _ => None,
        }
    }

    /// Runs `f` on the open schematic, on either store; not an undo step. `None` without a schematic.
    pub(crate) fn with_schematic<T>(&mut self, f: impl FnOnce(&mut dyn kxmodel::edit::Schematic) -> T) -> Option<T> {
        match (self.session.as_mut(), self.kloxy.as_mut()) {
            (Some(s), _) => Some(f(s)),
            (None, Some(k)) => Some(f(k)),
            _ => None,
        }
    }

    /// Does page `num` exist? It is read first when need be, so `model` and `header` find it.
    pub(crate) fn have_page(&mut self, num: i64) -> bool {
        self.with_schematic(|s| s.open_sheet(num).is_some()).unwrap_or(false)
    }

    /// The model of page `num`, on either store.
    pub fn model(&self, num: i64) -> Option<Arc<kxmodel::Sheet>> {
        match (&self.session, &self.kloxy) {
            (Some(s), _) => s.model(num),
            (None, Some(k)) => kxmodel::edit::Store::sheet(k, k.sheet_numbered(num)?),
            _ => None,
        }
    }

    /// The id of the sheet numbered `num`, on either store.
    pub fn sheet_id(&self, num: i64) -> Option<kxmodel::SheetId> {
        match (&self.session, &self.kloxy) {
            (Some(s), _) => s.sheet_id(num),
            (None, Some(k)) => k.sheet_numbered(num),
            _ => None,
        }
    }

    /// Id, number and model of every sheet in page order, on either store (what the project-wide checks read).
    pub fn sheet_models(&self) -> Vec<SheetModel> {
        self.page_nums().into_iter().filter_map(|n| Some((self.sheet_id(n)?, n, self.model(n)?))).collect()
    }

    /// The devices and placements of the project; empty for a single EWF sheet.
    pub fn devices(&self) -> Arc<kxmodel::Devices> {
        self.book().map(|b| b.devices()).unwrap_or_default()
    }

    /// Is sheet `num` a principle diagram (pipes, no wires)? On an EWF project the user's choice counts.
    pub fn is_principle_sheet(&self, num: i64) -> bool {
        match &self.session {
            Some(s) => s.is_principle_sheet(num),
            None => self.model(num).is_some_and(|m| m.kind.value == kxmodel::SheetKind::Principle),
        }
    }

    /// The numbers of the principle diagrams in page order.
    pub fn principle_pages(&self) -> Vec<i64> {
        self.page_nums().into_iter().filter(|n| self.is_principle_sheet(*n)).collect()
    }

    /// Does the format of the open schematic store the typed attributes of its objects (potentials, signals)? EWF
    /// does not.
    pub fn stores_attributes(&self) -> bool {
        match &self.session {
            Some(s) => s.stores_attributes(),
            None => self.kloxy.is_some(),
        }
    }

    /// How the elements of page `num` are drawn (stroke, fill, figure, text look), by id, on either store.
    pub fn appearances(&self, num: i64) -> HashMap<kxmodel::ElementId, kxmodel::edit::Appearance> {
        match (&self.session, &self.kloxy) {
            (Some(s), _) => s.appearances(num),
            (None, Some(k)) => k.sheet_numbered(num).map(|id| k.appearances(id)).unwrap_or_default(),
            _ => HashMap::new(),
        }
    }

    /// What the user opened: the EWF project of a twin, else the file of the open schematic.
    pub fn project_path(&self) -> Option<&std::path::PathBuf> {
        self.twin.as_ref().map(|t| &t.ewf).or(self.path.as_ref())
    }

    /// A project with a device register is open: an EWF schematic with its project file, or a kloxy project.
    pub fn has_project(&self) -> bool {
        match &self.session {
            Some(s) => s.project().is_some(),
            None => self.kloxy.is_some(),
        }
    }

    /// Plant and place of sheet `num` (without signs), empty when it has none.
    pub fn plant_and_place(&self, num: i64) -> (String, String) {
        let head = self.sheet_id(num).and_then(|id| self.book()?.head(id));
        head.map(|h| (h.plant, h.place)).unwrap_or_default()
    }

    /// Where the references of element `id` on page `num` lead (its coil, contacts, other views), on either store.
    pub fn link_targets(&self, num: i64, id: kxmodel::ElementId) -> Vec<kxmodel::links::LinkTarget> {
        let (Some(m), Some(book)) = (self.model(num), self.book()) else { return vec![] };
        let head = |page: i64| self.plant_and_place(page);
        let tag_text = |t: &str| self.tag_text(t);
        kxmodel::links::targets(&book.devices(), &m, id, &kxmodel::links::LabelRules { head: &head, tag_text: &tag_text })
    }

    /// The frame (x, y, width, height) of a rectangle, oval, arc or free text, which `Edit::Resize` changes; on either
    /// store.
    pub fn obj_rect(&self, num: i64, id: kxmodel::ElementId) -> Option<[f64; 4]> {
        match (&self.session, &self.kloxy) {
            (Some(s), _) => s.obj_rect(num, id),
            (None, Some(k)) => k.frame(k.sheet_numbered(num)?, id),
            _ => None,
        }
    }

    /// The tag text of `letter_and_num` (`K1`) as the schematic shows tags: with the sign `-` unless an EWF project
    /// writes tags without it.
    pub fn tag_text(&self, letter_and_num: &str) -> String {
        match &self.session {
            Some(s) => s.tag_text(letter_and_num),
            None => format!("-{letter_and_num}"),
        }
    }

    /// The wire run line `id` belongs to (pieces joined at plain bends), in drawing order; empty for no line.
    pub fn wire_chain(&self, num: i64, id: kxmodel::ElementId) -> Vec<kxmodel::ElementId> {
        self.fabric(num).map(|f| f.chain(id)).unwrap_or_default()
    }

    /// The head of page `num` (paper, frame, paths, zero point, grid), on either store.
    pub fn header(&self, num: i64) -> Option<kxmodel::PageHeader> {
        match &self.session {
            Some(s) => s.doc(num).map(|d| d.header()),
            None => self.model(num).map(|m| m.header.clone()),
        }
    }
}
