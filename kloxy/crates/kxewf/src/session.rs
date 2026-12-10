//! Editing session over a project (`.ewf`) or a single document.
//! All edits that need to keep `main.ewm` consistent go through here.

use crate::doc::{write_atomic, Doc, Obj};
use crate::draw::text_width;
use crate::library::SymbolFile;
use crate::num::{fmt_nums, key_nums, parse_nums};
use crate::project::{page_file_name, rec_index, Project};
use crate::raw::{Entry, Line, Record};
use crate::style::{self, Attr, Style};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub enum Container {
    Project(Project),
    Single(PathBuf),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    Rot90,
    Rot180,
    Rot270,
    FlipH,
    FlipV,
}

/// Copied objects with everything needed to insert them elsewhere.
#[derive(Clone, Debug)]
pub struct Clipboard {
    pub objs: Vec<Obj>,
    pub exts: HashMap<i64, Record>,
    pub syms: HashMap<i64, Record>,
    /// x0, y0, x1, y1
    pub bbox: [f64; 4],
}

/// Undo state.
pub struct Snapshot {
    main: Option<std::sync::Arc<crate::raw::RawFile>>,
    main_modified: bool,
    pages: Vec<(i64, std::sync::Arc<Doc>, bool)>,
    removed: BTreeSet<i64>,
    delete_files: BTreeSet<i64>,
}

/// A loaded sheet. The document is shared (`Arc`): a snapshot for undo copies only pointers, only
/// changing a sheet copies that one (`doc_mut`, copy-on-write). With 165 sheets otherwise ~80 ms per step.
pub struct PageState {
    pub doc: std::sync::Arc<Doc>,
    pub dirty: bool,
}

/// Project index and the sheets with their state it is built from.
type IndexStamp = (Vec<(i64, u64)>, std::sync::Arc<kxmodel::ProjectIndex>);

/// A cache a session shares with its read copies. The keys are states (sheet state, state of the project
/// file) that are unique over all sessions: what a copy computes holds in the original too.
type Shared<T> = std::sync::Arc<std::sync::Mutex<T>>;

/// Finds a library symbol by its id (`ETK003`).
pub type SymbolLookupFn = std::sync::Arc<dyn Fn(&str) -> Option<SymbolFile> + Send + Sync>;

/// State of the sheet, model and EWF page table, built from this state.
type CachedModel = (u64, std::sync::Arc<kxmodel::Sheet>, std::sync::Arc<crate::model::Ewf>);

/// State of the project file and the device directory from it.
type CachedDevices = (u64, std::sync::Arc<kxmodel::Devices>);

pub struct Session {
    pub container: Container,
    pub pages: BTreeMap<i64, PageState>,
    /// Sym ids removed since the last save (compacted on save).
    removed_syms: BTreeSet<i64>,
    /// Page files (by number) to delete on save (removed or moved pages).
    delete_files: BTreeSet<i64>,
    backup_done: bool,
    /// Finds a library symbol by its id (`ETK003`), set by the application.
    pub symbol_lookup: Option<SymbolLookupFn>,
    /// finds the ways of wires that follow a move ([`kxmodel::edit::Edit::Move`]); without one they take the plain L-shape
    pub router: Option<std::sync::Arc<dyn kxmodel::edit::Router>>,
    /// model per sheet with the state of the sheet it is built from (`Session::model`)
    model_cache: Shared<std::collections::HashMap<i64, CachedModel>>,
    /// device directory with the state of the project file it is built from (`Session::devices`)
    devices_cache: Shared<Option<CachedDevices>>,
    /// project index with the sheets and their states it is built from (`Session::index`)
    index_cache: Shared<Option<IndexStamp>>,
    /// sheet nets and potentials with their states (`Session::potentials`)
    pub(crate) nets_cache: Shared<nets::NetCache>,
    /// sheet facts per sheet state and the project view from them (`Session::page_facts`, `Session::sym_texts`)
    facts_cache: Shared<facts::FactsCache>,
    /// state of the project file: new on every access for changing (`project_mut`), unique over all sessions
    /// like the sheet state (the caches are shared with read copies, `read_view`)
    main_gen: u64,
    /// "Verbindungen nachziehen": wires follow moved devices.
    pub follow_wires: bool,
    /// Renew the embedded page previews (and QuickLook/Preview.pdf) on save.
    pub update_previews: bool,
    /// "Unterbrechen/Schliessen": wires are split under new devices and
    /// joined again when devices are deleted.
    pub auto_break: bool,
    /// How a terminal placed between two of its strip is numbered (company standard).
    pub terminal_insert: kxmodel::placing::TerminalInsert,
    /// The person's choice of the sheet kind by page number. A page that is not listed is estimated
    /// (`sheet_kind`). The application fills it from the project's sidecar file; it is not part of the .ewf.
    pub sheet_kind_override: BTreeMap<i64, kxmodel::SheetKind>,
    /// letters new device tags start with (DIN 40719 like EWF, IEC 81346-2)
    pub tag_profile: designation::Profile,
    /// Renumbering of Sym records by the last save (old → new); the application takes it to follow its own
    /// references (sidecar data that names symbols).
    pub sym_renumbered: Option<std::collections::HashMap<kxmodel::PlacementId, kxmodel::PlacementId>>,
    /// order of the terminals in terminal plans (`Kle` lists); the application sets it from the project file
    pub terminal_order: listrows::TerminalOrder,
    /// Sheet id of every page by the number it had when the project opened; never changed. A page that is not loaded
    /// still has that number (moved, new and copied pages stay loaded and carry their id in the document).
    opened_sheets: BTreeMap<i64, kxmodel::SheetId>,
    /// the last sheet id given; ids are never given again in a session
    last_sheet: u32,
}

mod clipboard;
mod delta;
mod merge;
mod objects;
mod pagenew;
pub mod pages;
pub(crate) mod rotate;
mod save;
pub mod store;
mod symbols;
mod textsearch;
mod tx;
mod undo;
pub use delta::Delta;
pub use rotate::{box_centre_ops, graphic_ops, ops_of, transform_point};
pub use tx::{Before, Tx};
pub mod pathtags;
mod tags;
mod wires;
pub use wires::{plan_break_wires, WireSplit};
mod attrs;
mod branding;
mod cabview_edit;
mod cabview_new;
mod cabview_update;
pub mod chantext;
pub mod datapoints;
pub mod designation;
pub mod facts;
pub mod formswap;
pub mod listobj;
pub mod listrows;
pub mod nav;
pub mod nets;
pub mod plcnative;
pub mod sim;
pub mod structure;
pub mod swap;
pub mod tables;
mod terminalnum;
mod terminals;
pub mod titleblock;
pub use cabview_edit::{CabGroup, CabMove, CabRail};
pub use cabview_update::CabinetUpdate;
pub mod cabinet;
pub mod objgeom;
pub mod tidy;
pub mod wireedit;
pub mod wirelist;
pub use attrs::{same_rect, FreeField};
pub use branding::TextLogo;
pub use terminals::TerminalLinks;
mod devlink;
pub mod sublink;
pub mod xref;
pub use pages::PageSettings;
pub use save::copy_dir;
pub use tags::TagFormat;

/// Today as `YYYY-MM-DD` (UTC, no external crates).
pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (y, m, d) = civil_from_days(secs.div_euclid(86400));
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn now_stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (y, m, d) = civil_from_days(secs.div_euclid(86400));
    let s = secs.rem_euclid(86400);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", s / 3600, (s / 60) % 60, s % 60)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Default style for new drawing objects.
pub fn default_line_style() -> Style {
    let mut s = Style::initial();
    s.set(Attr::Lcaps, "1");
    s.set(Attr::Ljoin, "1");
    s.set(Attr::Lsize, "1");
    s.set(Attr::Fkind, "0");
    s
}

pub fn default_text_style(size: f64) -> Style {
    let mut s = Style::initial();
    s.set(Attr::Tfont, "Helvetica");
    s.set(Attr::Tsize, &crate::num::fmt_num(size));
    s.set(Attr::Tline, "1");
    s
}

/// First letter after `_` of a kind (`MKon_K` -> 'K').
pub fn kind_letter(kind: &str) -> Option<char> {
    kind.rsplit('_').next().and_then(|s| s.chars().next()).filter(|c| c.is_ascii_alphabetic())
}

impl Session {
    /// Opens a `.ewf` folder (or its main.ewm) or a single `.ewd`/`.ewp`.
    pub fn open(path: &Path) -> std::io::Result<Session> {
        let dir = if path.is_dir() {
            Some(path.to_path_buf())
        } else if path.file_name().map(|n| n == "main.ewm").unwrap_or(false) {
            path.parent().map(|p| p.to_path_buf())
        } else {
            None
        };
        let mut s = match dir {
            Some(d) => {
                let p = Project::open(&d)?;
                // EWF stores no sheet ids: every page gets one in the order of its number
                let opened_sheets: BTreeMap<i64, kxmodel::SheetId> = p.pages.iter().zip(1..).map(|(pg, i)| (pg.num, kxmodel::SheetId::from_u32(i))).collect();
                let last_sheet = opened_sheets.len() as u32;
                Session {
                    container: Container::Project(p),
                    pages: BTreeMap::new(),
                    removed_syms: BTreeSet::new(),
                    delete_files: BTreeSet::new(),
                    backup_done: false,
                    symbol_lookup: None,
                    router: None,
                    model_cache: Default::default(),
                    devices_cache: Default::default(),
                    index_cache: Default::default(),
                    nets_cache: Default::default(),
                    facts_cache: Default::default(),
                    main_gen: crate::doc::next_gen(),
                    follow_wires: true,
                    auto_break: true,
                    terminal_insert: Default::default(),
                    sheet_kind_override: BTreeMap::new(),
                    update_previews: true,
                    tag_profile: Default::default(),
                    sym_renumbered: None,
                    terminal_order: Default::default(),
                    opened_sheets,
                    last_sheet,
                }
            }
            None => {
                let mut doc = Doc::load(path)?;
                doc.set_sheet_id(kxmodel::SheetId::from_u32(1));
                let mut pages = BTreeMap::new();
                pages.insert(0, PageState { doc: std::sync::Arc::new(doc), dirty: false });
                Session {
                    container: Container::Single(path.to_path_buf()),
                    pages,
                    removed_syms: BTreeSet::new(),
                    delete_files: BTreeSet::new(),
                    backup_done: false,
                    symbol_lookup: None,
                    router: None,
                    model_cache: Default::default(),
                    devices_cache: Default::default(),
                    index_cache: Default::default(),
                    nets_cache: Default::default(),
                    facts_cache: Default::default(),
                    main_gen: crate::doc::next_gen(),
                    follow_wires: true,
                    auto_break: true,
                    terminal_insert: Default::default(),
                    sheet_kind_override: BTreeMap::new(),
                    update_previews: true,
                    tag_profile: Default::default(),
                    sym_renumbered: None,
                    terminal_order: Default::default(),
                    opened_sheets: BTreeMap::from([(0, kxmodel::SheetId::from_u32(1))]),
                    last_sheet: 1,
                }
            }
        };
        if let Some(first) = s.page_list().first().map(|p| p.0) {
            let _ = s.ensure_loaded(first);
        }
        Ok(s)
    }

    /// Creates a new, empty project `target` (a `.ewf` folder) from the
    /// main.ewm of an existing project (header, logo, settings are kept,
    /// pages/symbols/tags/terminals are emptied) and adds the first page.
    pub fn new_project(template_ewf: &Path, target: &Path, form: &Path, first_page: i64, title: &str) -> std::io::Result<Session> {
        if target.exists() {
            return Err(std::io::Error::other(format!("{} existiert bereits", target.display())));
        }
        let data = std::fs::read(template_ewf.join("main.ewm"))?;
        let mut main = crate::raw::RawFile::parse(&data).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        main.clear_tail();
        for name in ["PAGES", "TYPES", "KENNZEICHEN", "SYMBOLS", "KLEMMEN", "CONNECT", "CABINET"] {
            if let Some(s) = main.section_mut(name) {
                s.entries.clear();
                s.set_count(0);
            }
        }
        let t = today();
        if let Some(h) = main.section_mut("HEADER") {
            h.set("create", &t);
            h.set("modify", &t);
            let name = target.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if h.get("tx1").is_some() {
                h.set("tx1", &name);
            }
        }
        std::fs::create_dir_all(target)?;
        write_atomic(&target.join("main.ewm"), &main.to_bytes())?;
        let mut s = Session::open(target)?;
        s.backup_done = true; // nothing to back up yet
        s.add_page(first_page, form, title)?;
        s.save()?;
        Ok(s)
    }

    pub fn project(&self) -> Option<&Project> {
        match &self.container {
            Container::Project(p) => Some(p),
            _ => None,
        }
    }

    /// A read copy for a worker thread: the same sheets (shared, `Arc`), a copy of the project file and the
    /// same caches. What the copy computes (nets, channel report, sheet facts, models) the original finds
    /// afterwards too, as long as it has the same state. With the same symbol lookup, without save state:
    /// for reading, not for changing or saving.
    pub fn read_view(&self) -> Session {
        Session {
            container: self.container.clone(),
            pages: self.pages.iter().map(|(n, p)| (*n, PageState { doc: p.doc.clone(), dirty: false })).collect(),
            removed_syms: BTreeSet::new(),
            delete_files: BTreeSet::new(),
            backup_done: true,
            symbol_lookup: self.symbol_lookup.clone(),
            router: self.router.clone(),
            model_cache: self.model_cache.clone(),
            devices_cache: self.devices_cache.clone(),
            index_cache: self.index_cache.clone(),
            nets_cache: self.nets_cache.clone(),
            facts_cache: self.facts_cache.clone(),
            main_gen: self.main_gen,
            follow_wires: self.follow_wires,
            update_previews: false,
            auto_break: self.auto_break,
            terminal_insert: self.terminal_insert,
            sheet_kind_override: self.sheet_kind_override.clone(),
            tag_profile: self.tag_profile,
            sym_renumbered: None,
            terminal_order: self.terminal_order,
            opened_sheets: self.opened_sheets.clone(),
            last_sheet: self.last_sheet,
        }
    }

    /// The project file for changing. Counts its state on (cache of the nets), even if the caller changes
    /// nothing in the end.
    pub fn project_mut(&mut self) -> Option<&mut Project> {
        self.main_gen = crate::doc::next_gen();
        match &mut self.container {
            Container::Project(p) => Some(p),
            _ => None,
        }
    }

    pub fn title(&self) -> String {
        match &self.container {
            Container::Project(p) => p.dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
            Container::Single(p) => p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
        }
    }

    /// (page num, label)
    pub fn page_list(&self) -> Vec<(i64, String)> {
        match &self.container {
            Container::Project(p) => p.pages.iter().map(|pg| (pg.num, pg.txt.clone())).collect(),
            Container::Single(_) => vec![(0, self.title())],
        }
    }

    /// Numbers of all sheets, in sheet order.
    pub fn page_nums(&self) -> Vec<i64> {
        self.page_list().into_iter().map(|p| p.0).collect()
    }

    pub fn ensure_loaded(&mut self, num: i64) -> std::io::Result<()> {
        if self.pages.contains_key(&num) {
            return Ok(());
        }
        if let Container::Project(p) = &self.container {
            let mut doc = p.load_page(num)?;
            let id = match self.opened_sheets.get(&num).copied() {
                Some(id) if !self.pages.values().any(|p| p.doc.sheet_id() == id) => id,
                _ => self.new_sheet_id(),
            };
            doc.set_sheet_id(id);
            self.pages.insert(num, PageState { doc: std::sync::Arc::new(doc), dirty: false });
        }
        Ok(())
    }

    /// A sheet id never given before in this session, for a new or copied page.
    pub(crate) fn new_sheet_id(&mut self) -> kxmodel::SheetId {
        self.last_sheet += 1;
        kxmodel::SheetId::from_u32(self.last_sheet)
    }

    /// Does the format store the attributes of the objects (potentials, signals, cross-sections)? EWF does not: it
    /// has only what the import estimates. The edge asks this before it offers a feature that needs them.
    pub fn stores_attributes(&self) -> bool {
        false
    }

    /// The id of sheet `num`. It stays with the sheet when the sheet gets another number, through undo and redo; a
    /// copy gets a new one. EWF stores none, so it holds while the project is open.
    pub fn sheet_id(&self, num: i64) -> Option<kxmodel::SheetId> {
        if let Some(p) = self.pages.get(&num) {
            return Some(p.doc.sheet_id());
        }
        self.page_list().iter().any(|p| p.0 == num).then(|| self.opened_sheets.get(&num).copied()).flatten()
    }

    /// The number sheet `id` has now.
    pub fn sheet_num(&self, id: kxmodel::SheetId) -> Option<i64> {
        if let Some((n, _)) = self.pages.iter().find(|(_, p)| p.doc.sheet_id() == id) {
            return Some(*n);
        }
        self.page_nums().into_iter().find(|n| !self.pages.contains_key(n) && self.opened_sheets.get(n) == Some(&id))
    }

    pub fn doc(&self, num: i64) -> Option<&Doc> {
        self.pages.get(&num).map(|p| &*p.doc)
    }

    /// Mutable access; marks the page as changed.
    pub fn doc_mut(&mut self, num: i64) -> Option<&mut Doc> {
        let st = self.pages.get_mut(&num)?;
        st.dirty = true;
        let d = crate::doc::edit_doc(&mut st.doc);
        d.touch();
        Some(d)
    }

    /// The model of a loaded sheet (`crate::model`), from the cache as long as the sheet has not changed. For
    /// snapping, preview and everything that often asks for the same sheet.
    pub fn model(&self, num: i64) -> Option<std::sync::Arc<kxmodel::Sheet>> {
        self.cached_model(num).map(|m| m.0)
    }

    /// The EWF page table of a loaded sheet (`crate::model::Ewf`), from the same cache as `model`.
    pub fn ewf(&self, num: i64) -> Option<std::sync::Arc<crate::model::Ewf>> {
        self.cached_model(num).map(|m| m.1)
    }

    /// Devices and placements of the project, from the cache as long as the project file has the same state
    /// (`main_gen`). Empty for a single sheet.
    pub fn devices(&self) -> std::sync::Arc<kxmodel::Devices> {
        let Some(p) = self.project() else { return Default::default() };
        if let Some((gen, d)) = self.devices_cache.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if *gen == self.main_gen {
                return d.clone();
            }
        }
        // compute outside the lock (shared with read copies, `read_view`)
        let d = std::sync::Arc::new(crate::devices::read(p));
        *self.devices_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((self.main_gen, d.clone()));
        d
    }

    fn cached_model(&self, num: i64) -> Option<(std::sync::Arc<kxmodel::Sheet>, std::sync::Arc<crate::model::Ewf>)> {
        let doc = self.doc(num)?;
        if let Some((gen, m, e)) = self.model_cache.lock().unwrap_or_else(|e| e.into_inner()).get(&num) {
            if *gen == doc.gen() {
                return Some((m.clone(), e.clone()));
            }
        }
        // compute outside the lock (shared with read copies, `read_view`)
        let (m, e) = crate::model::read(doc);
        let (m, e) = (std::sync::Arc::new(m), std::sync::Arc::new(e));
        self.model_cache.lock().unwrap_or_else(|e| e.into_inner()).insert(num, (doc.gen(), m.clone(), e.clone()));
        Some((m, e))
    }

    /// Index over all loaded sheets (`kxmodel::ProjectIndex`): where a device stands, what it shows. From the
    /// cache as long as no sheet has changed; otherwise new from the sheet models (only changed sheets are
    /// read again). Whoever looks up many devices takes it once.
    pub fn index(&self) -> std::sync::Arc<kxmodel::ProjectIndex> {
        let nums: Vec<i64> = match &self.container {
            Container::Project(p) => p.pages.iter().map(|pg| pg.num).collect(),
            Container::Single(_) => vec![0],
        };
        let stamp: Vec<(i64, u64)> = nums.into_iter().filter_map(|n| self.doc(n).map(|d| (n, d.gen()))).collect();
        if let Some((st, ix)) = self.index_cache.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if *st == stamp {
                return ix.clone();
            }
        }
        let sheets = stamp.iter().filter_map(|(n, _)| self.model(*n).map(|m| (*n, m))).collect();
        let ix = std::sync::Arc::new(kxmodel::ProjectIndex::build(sheets));
        *self.index_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((stamp, ix.clone()));
        ix
    }

    /// Consistency findings of the project including unsaved pages
    /// (empty for single documents).
    pub fn check(&self) -> Vec<String> {
        match self.project() {
            Some(p) => p.check_with(&|n| self.pages.get(&n).map(|st| std::borrow::Cow::Borrowed(&*st.doc)).or_else(|| p.load_page(n).ok().map(std::borrow::Cow::Owned))),
            None => Vec::new(),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.pages.values().any(|p| p.dirty) || self.project().map(|p| p.is_modified()).unwrap_or(false) || !self.removed_syms.is_empty()
    }

    /// Logo streams of the project (for drawing).
    pub fn logos(&self) -> Vec<Record> {
        self.project().and_then(|p| p.main.section("EXTENSION")).map(|s| s.records().cloned().collect()).unwrap_or_default()
    }

    fn pge_of(&self, num: i64) -> Option<(i64, String, String)> {
        let p = self.project()?;
        let info = p.page_by_num(num)?;
        let rec = p.main.section("PAGES")?.records().find(|r| rec_index(r) == info.index)?;
        Some((info.index, rec.get_str("anl").unwrap_or_default(), rec.get_str("ort").unwrap_or_default()))
    }
}

/// Fits the rect width of a text object to its text, keeping the
/// justified edge (left / centre / right) in place.
pub fn fit_rect(o: &mut Obj, text: &str) {
    let Some(r) = o.raw_nums("rect").filter(|r| r.len() >= 4) else { return };
    let size = o.style.tsize();
    let w = kxmodel::fitted_width(text, size);
    let x = match o.style.tjust() {
        1 => r[0] + r[2] / 2.0 - w / 2.0,
        2 => r[0] + r[2] - w,
        _ => r[0],
    };
    o.raw_set_nums("rect", &[x, r[1], w, r[3]]);
}

fn format_date(iso: &str, fmt: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    if p.len() != 3 {
        return iso.into();
    }
    let (y, m, d) = (p[0], p[1], p[2]);
    let mi: u32 = m.parse().unwrap_or(1);
    let di: u32 = d.parse().unwrap_or(1);
    fmt.replace("yyyy", y).replace("yy", y.get(2..).unwrap_or(y)).replace("dd", &format!("{di:02}")).replace("MM", &format!("{mi:02}")).replace('d', &di.to_string()).replace('M', &mi.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20404), (2025, 11, 12));
        assert_eq!(civil_from_days(19782), (2024, 2, 29));
        assert_eq!(format_date("2026-03-07", "dd.MM.yyyy"), "07.03.2026");
        assert_eq!(format_date("2026-03-07", "d.M.yy"), "7.3.26");
    }

    #[test]
    fn the_index_follows_the_sheets() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
        let mut s = Session::open(&p).expect("Beispielprojekt Mehrzweckhalle Nord");
        for (n, _) in s.page_list() {
            s.ensure_loaded(n).unwrap();
        }
        let ix = s.index();
        assert!(std::sync::Arc::ptr_eq(&ix, &s.index()), "unverändert: derselbe Index aus dem Zwischenspeicher");
        assert_eq!(ix.sheets().count(), s.page_list().len());
        let m = s.model(102).unwrap();
        let d = m.devices.iter().find(|d| d.tag() == "-102Q2").expect("Motorschutz -102Q2");
        let sym = d.placement.unwrap();
        assert_eq!((ix.page_of(sym), ix.text(sym, &kxmodel::Field::Tag).map(str::trim)), (Some(102), Some("-102Q2")));
        // the device deleted: the index follows without anyone dropping it
        s.delete_objects(102, &d.members);
        let after = s.index();
        assert!(!std::sync::Arc::ptr_eq(&ix, &after));
        assert_eq!(after.page_of(sym), None);
        assert_eq!(after.sheets().count(), ix.sheets().count());
    }
}
