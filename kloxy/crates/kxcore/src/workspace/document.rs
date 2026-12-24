//! The open document and what follows from it: the project, plant data, symbol book, change counters, undo
//! history and the caches derived from the document.

use super::LockCache;
use crate::base::symbols::SymbolBook;
use std::collections::HashMap;
use std::path::PathBuf;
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
    pub(crate) tag_passes: u64,
    /// the open project; `None` while no document is open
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
    pub(super) drawings: super::pages::Drawings,
    /// undo and redo on a kloxy project
    pub(super) kloxy_steps: super::edit::KloxySteps,
    /// tags (numbers of devices and cables) the next edit of the kloxy project marks as fixed before it runs, so the path
    /// rule leaves them (`Workspace::keeping_tags`)
    pub(super) keep_tags: Vec<i64>,
    /// rises with undo, redo and rollback (so the follow-up tells change from navigation)
    pub(crate) navs: u64,
    /// counter for the numbers of the undo steps (only rises)
    pub(super) step_seq: u64,
    /// what the last undo or redo step did (`take_step_note`)
    pub(super) step_note: String,
    /// follow-up after changes (`plant::follow`)
    pub(crate) follow: crate::plant::follow::FollowState,
    /// result of a follow-up after a job without the command registry, until the UI fetches it
    pub(crate) followed: Option<crate::plant::follow::FollowOut>,
    pub(crate) lock_cache: LockCache,
    pub book: SymbolBook,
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
    /// Explicitly reviewed examples live only as long as this document.
    pub(crate) observation: Option<crate::ai::review_examples::Observation>,
    pub corrections: kxagents::corrections::Examples,
    /// what agents' answers are read from (`project_revision`, `sheet_revision` …)
    pub(crate) revs: super::revision::Revisions,
}

/// What a worker thread reads from a kloxy document: a read copy of the project and the records beside it.
pub(crate) struct KloxyView {
    project: kxkxp::store::Project,
    gen: u64,
}

impl KloxyView {
    /// The document the copy is read through; made in the worker, since a document is not sent between threads.
    pub(crate) fn document(self) -> Document {
        Document { kloxy: Some(self.project), gen: self.gen, ..Document::default() }
    }
}

impl Document {
    /// Numbers of all pages of the project in page order (empty without a schematic).
    pub fn page_nums(&self) -> Vec<i64> {
        self.kloxy.as_ref().map(|k| k.folder.data.project.sheets.iter().map(|e| e.number).collect()).unwrap_or_default()
    }

    /// Numbers of the pages loaded, ascending (a kloxy project reads all when it opens).
    pub fn loaded_pages(&self) -> Vec<i64> {
        let mut n = self.page_nums();
        n.sort();
        n
    }

    /// A read copy of the open kloxy project for a worker thread; `None` without a document.
    pub(crate) fn kloxy_view(&self) -> Option<KloxyView> {
        let project = self.kloxy.as_ref()?.read_view();
        Some(KloxyView { project, gen: self.gen })
    }

    /// The open project as a book of sheets.
    pub fn book(&self) -> Option<&dyn kxmodel::edit::Book> {
        self.kloxy.as_ref().map(|k| k as &dyn kxmodel::edit::Book)
    }

    /// Runs `f` on the open schematic; not an undo step. `None` without a schematic.
    pub(crate) fn with_schematic<T>(&mut self, f: impl FnOnce(&mut dyn kxmodel::edit::Schematic) -> T) -> Option<T> {
        self.kloxy.as_mut().map(|k| f(k))
    }

    /// Does page `num` exist? It is read first when need be, so `model` and `header` find it.
    pub(crate) fn have_page(&mut self, num: i64) -> bool {
        self.with_schematic(|s| s.open_sheet(num).is_some()).unwrap_or(false)
    }

    /// The model of page `num`.
    pub fn model(&self, num: i64) -> Option<Arc<kxmodel::Sheet>> {
        let k = self.kloxy.as_ref()?;
        kxmodel::edit::Store::sheet(k, k.sheet_numbered(num)?)
    }

    /// The id of the sheet numbered `num`.
    pub fn sheet_id(&self, num: i64) -> Option<kxmodel::SheetId> {
        self.kloxy.as_ref()?.sheet_numbered(num)
    }

    /// Id, number and model of every sheet in page order (what the project-wide checks read).
    pub fn sheet_models(&self) -> Vec<SheetModel> {
        let Some(project) = &self.kloxy else { return Vec::new() };
        // The book already carries both keys. Avoid two linear lookups per page.
        project.sheet_keys().filter_map(|(id, number)| Some((id, number, kxmodel::edit::Store::sheet(project, id)?))).collect()
    }

    /// The devices and placements of the project.
    pub fn devices(&self) -> Arc<kxmodel::Devices> {
        self.book().map(|b| b.devices()).unwrap_or_default()
    }

    /// Is sheet `num` a principle diagram (pipes, no wires)?
    pub fn is_principle_sheet(&self, num: i64) -> bool {
        self.model(num).is_some_and(|m| m.kind.value == kxmodel::SheetKind::Principle)
    }

    /// The numbers of the principle diagrams in page order.
    pub fn principle_pages(&self) -> Vec<i64> {
        self.page_nums().into_iter().filter(|n| self.is_principle_sheet(*n)).collect()
    }

    /// How the elements of page `num` are drawn (stroke, fill, figure, text look), by id.
    pub fn appearances(&self, num: i64) -> HashMap<kxmodel::ElementId, kxmodel::edit::Appearance> {
        self.kloxy.as_ref().and_then(|k| Some(k.appearances(k.sheet_numbered(num)?))).unwrap_or_default()
    }

    /// What the user opened: the EWF project of a twin, else the file of the open schematic.
    pub fn project_path(&self) -> Option<&std::path::PathBuf> {
        self.twin.as_ref().map(|t| &t.ewf).or(self.path.as_ref())
    }

    /// A project with a device register is open.
    pub fn has_project(&self) -> bool {
        self.kloxy.is_some()
    }

    /// Plant and place of sheet `num` (without signs), empty when it has none.
    pub fn plant_and_place(&self, num: i64) -> (String, String) {
        let head = self.sheet_id(num).and_then(|id| self.book()?.head(id));
        head.map(|h| (h.plant, h.place)).unwrap_or_default()
    }

    /// Where the references of element `id` on page `num` lead (its coil, contacts, other views).
    pub fn link_targets(&self, num: i64, id: kxmodel::ElementId) -> Vec<kxmodel::links::LinkTarget> {
        let (Some(m), Some(book)) = (self.model(num), self.book()) else { return vec![] };
        let head = |page: i64| self.plant_and_place(page);
        let tag_text = |t: &str| self.tag_text(t);
        kxmodel::links::targets(&book.devices(), &m, id, &kxmodel::links::LabelRules { head: &head, tag_text: &tag_text })
    }

    /// The frame (x, y, width, height) of a rectangle, oval, arc or free text, which `Edit::Resize` changes.
    pub fn obj_rect(&self, num: i64, id: kxmodel::ElementId) -> Option<[f64; 4]> {
        let k = self.kloxy.as_ref()?;
        k.frame(k.sheet_numbered(num)?, id)
    }

    /// The tag text of `letter_and_num` (`K1`) as the schematic shows tags, with the sign `-`.
    pub fn tag_text(&self, letter_and_num: &str) -> String {
        format!("-{letter_and_num}")
    }

    /// The wire run line `id` belongs to (pieces joined at plain bends), in drawing order; empty for no line.
    pub fn wire_chain(&self, num: i64, id: kxmodel::ElementId) -> Vec<kxmodel::ElementId> {
        self.fabric(num).map(|f| f.chain(id)).unwrap_or_default()
    }

    /// The head of page `num` (paper, frame, paths, zero point, grid).
    pub fn header(&self, num: i64) -> Option<kxmodel::PageHeader> {
        self.model(num).map(|m| m.header.clone())
    }
}
