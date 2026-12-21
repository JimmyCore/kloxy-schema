//! Project view of the core: the plant model, and the cached project lists (navigator, findings, I/O
//! list from `kxplant::lists`), computed on a worker after a change.

use crate::workspace::{Document, Workspace};
use kxmodel::datapoints::{default_patterns, rows_for_csv, DataPoint};
use kxplant::lists::{self, FieldDevice, IoRow, NavInfo, Problem};
use kxsdk::api::plant::aggregates::PlantModel;
use std::path::Path;

pub(crate) type PdfLink = ([f64; 4], i64, kxmodel::PlacementId);

pub(crate) struct LinkEntry {
    pub revision: (kxmodel::SheetId, u64),
    pub targets: kxsdk::api::principle::xrefs::PageTargets,
    pub links: Vec<PdfLink>,
}
/// Navigator, findings and I/O list, each with the revision it was computed for.
#[derive(Default)]
pub(crate) struct ListsCache {
    /// Generations can repeat when the core opens another document, even at the same path.
    pub(crate) owner: std::sync::Arc<()>,
    pub(crate) offer_devices: Option<(u64, std::sync::Arc<kxmodel::Devices>)>,
    pub(crate) links: std::collections::HashMap<i64, LinkEntry>,
    pub(crate) link_reads: Vec<i64>,
    index_reads: Vec<i64>,
    index: std::sync::Arc<kxmodel::ProjectIndex>,
    pub(crate) nav: Option<(u64, Vec<NavInfo>)>,
    pub(crate) io: Option<(u64, Vec<IoRow>)>,
    pub(crate) problems: Option<(u64, Vec<Problem>)>,
    /// revision for which a worker computes the three lists (`ListsJob`)
    pub(crate) sent: Option<u64>,
}

impl ListsCache {
    /// Forgets the lists (the worker job sent stays).
    pub(crate) fn clear(&mut self) {
        self.offer_devices = None;
        self.links.clear();
        self.nav = None;
        self.io = None;
        self.problems = None;
    }
}

/// Job for the worker: navigator, findings and I/O list on a read copy of the project, once
/// the follow-up is done. So the UI takes them from the cache after a change.
pub struct ListsJob {
    owner: std::sync::Weak<()>,
    index: std::sync::Arc<kxmodel::ProjectIndex>,
    view: Box<crate::workspace::KloxyView>,
    plant: PlantModel,
    pats: Vec<String>,
    gen: u64,
}

/// The three lists with what they were computed from.
pub struct Lists {
    owner: std::sync::Weak<()>,
    index: std::sync::Arc<kxmodel::ProjectIndex>,
    gen: u64,
    plant: PlantModel,
    pats: Vec<String>,
    nav: Vec<NavInfo>,
    problems: Vec<Problem>,
    io: Vec<IoRow>,
}

impl ListsJob {
    pub fn run(self) -> Lists {
        self.compute(|| true).expect("unconditional list job")
    }

    /// Stop between independent reads when a newer revision has superseded this snapshot.
    pub fn run_while(self, current: impl Fn() -> bool) -> Option<Lists> {
        let owner = self.owner.clone();
        self.compute(|| owner.strong_count() != 0 && current())
    }
    fn compute(self, current: impl Fn() -> bool) -> Option<Lists> {
        if !current() {
            return None;
        }
        let mut d = self.view.document();
        d.lists.index = self.index;
        let nav = lists::nav_info(&d.nav_full());
        if !current() {
            return None;
        }
        let problems = d.problem_list(&self.plant);
        if !current() {
            return None;
        }
        let io = d.io_rows_of(&self.pats);
        current().then_some(Lists { owner: self.owner, index: d.lists.index, gen: self.gen, nav, problems, io, plant: self.plant, pats: self.pats })
    }
}

impl Workspace {
    /// For the core thread: the job for the worker, when no follow-up is pending and the lists of this state are missing.
    pub fn lists_job(&mut self) -> Option<ListsJob> {
        if self.doc.lists_ready() || self.doc.lists.sent == Some(self.doc.gen) || self.follow_due() {
            return None;
        }
        let view = Box::new(self.doc.kloxy_view()?);
        let job =
            ListsJob { owner: std::sync::Arc::downgrade(&self.doc.lists.owner), index: self.doc.lists.index.clone(), view, plant: self.doc.plant(), pats: self.doc.patterns(), gen: self.doc.gen };
        self.doc.lists.sent = Some(self.doc.gen);
        Some(job)
    }
}

impl Document {
    /// Writes the I/O list as CSV (semicolon, with BOM, for Excel). Returns the number of data rows.
    pub fn io_export(&mut self, path: &Path) -> Result<usize, String> {
        let rows = rows_for_csv(&self.points());
        // Excel reads tags like `-K1` as a formula otherwise
        let esc = |s: &str| {
            let s = kxcatalog::pricelist::guard_cell(s);
            if s.contains([';', '"', '\n']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s
            }
        };
        let mut out = String::from("\u{feff}");
        for r in &rows {
            out.push_str(&r.iter().map(|c| esc(c)).collect::<Vec<_>>().join(";"));
            out.push_str("\r\n");
        }
        std::fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(rows.len().saturating_sub(1))
    }

    /// Take the worker's lists when state, plant model and patterns are still the same.
    pub fn take_lists(&mut self, l: Lists) {
        if !l.owner.ptr_eq(&std::sync::Arc::downgrade(&self.lists.owner)) || l.gen != self.gen || l.plant != self.plant() || l.pats != self.patterns() {
            return;
        }
        // what the core thread already computed for this state stays
        self.publish_index(l.index);
        let now = |c: Option<u64>| c == Some(l.gen);
        if !now(self.lists.nav.as_ref().map(|c| c.0)) {
            self.lists.nav = Some((l.gen, l.nav));
        }
        if !now(self.lists.problems.as_ref().map(|c| c.0)) {
            self.lists.problems = Some((l.gen, l.problems));
        }
        if !now(self.lists.io.as_ref().map(|c| c.0)) {
            self.lists.io = Some((l.gen, l.io));
        }
    }

    fn points(&mut self) -> Vec<DataPoint> {
        let pats = self.patterns();
        self.data_points(&pats).unwrap_or_default()
    }

    /// I/O list of the project (data points by controller and channel). Cached per state.
    pub fn io_rows(&mut self) -> Vec<IoRow> {
        if let Some((g, rows)) = &self.lists.io {
            if *g == self.gen {
                return rows.clone();
            }
        }
        let pats = self.patterns();
        let rows = self.io_rows_of(&pats);
        self.lists.io = Some((self.gen, rows.clone()));
        rows
    }

    /// The I/O rows for the controller patterns `pats`, not cached.
    pub(crate) fn io_rows_of(&mut self, pats: &[String]) -> Vec<IoRow> {
        self.data_points(pats).map(|p| p.iter().map(IoRow::from).collect()).unwrap_or_default()
    }

    /// Navigator rows of the project. Single sheets have none.
    pub fn nav_rows(&mut self) -> Vec<NavInfo> {
        if let Some((g, rows)) = &self.lists.nav {
            if *g == self.gen {
                return rows.clone();
            }
        }
        let out = lists::nav_info(&self.nav_full());
        self.lists.nav = Some((self.gen, out.clone()));
        out
    }

    /// All findings: connection check over all sheets, sheet layout, and the reconciliation of the plant model with the schematic.
    pub fn problems(&mut self) -> Vec<Problem> {
        if let Some((g, p)) = &self.lists.problems {
            if *g == self.gen {
                return p.clone();
            }
        }
        let plant = self.plant();
        let out = self.problem_list(&plant);
        self.lists.problems = Some((self.gen, out.clone()));
        out
    }

    fn publish_index(&mut self, next: std::sync::Arc<kxmodel::ProjectIndex>) {
        self.lists.index_reads = next.sheets().filter_map(|(page, m)| (!self.lists.index.sheet(page).is_some_and(|old| std::ptr::eq(old, m))).then_some(page)).collect();
        self.lists.index = next;
    }
    pub fn derived_reads(&self) -> (&[i64], &[i64]) {
        (&self.lists.index_reads, &self.lists.link_reads)
    }
    pub(crate) fn project_index(&mut self) -> std::sync::Arc<kxmodel::ProjectIndex> {
        let sheets = self.sheet_models().into_iter().map(|(_, n, m)| (n, m)).collect();
        let next = self.lists.index.snapshot(sheets);
        self.publish_index(next);
        self.lists.index.clone()
    }

    /// The navigator picture of the project with device numbers. Empty without a project.
    pub(crate) fn nav_full(&mut self) -> Vec<kxsdk::api::plant::navigator::NavRow> {
        if !self.has_project() {
            return vec![];
        }
        let plant = self.plant();
        let Ok(chan) = self.chan_report() else { return vec![] };
        let index = self.project_index();
        let devices = self.devices();
        // the views of the project: which cabinet list holds a placement (or its main symbol)
        let views = self.with_schematic(|s| s.cabinets());
        let places: std::collections::HashMap<i64, String> = self.page_nums().into_iter().filter_map(|n| Some((n, self.book()?.head(self.sheet_id(n)?)?.place))).collect();
        let this = &*self;
        let listing = |sym: kxmodel::PlacementId| {
            let v = views.as_ref()?;
            let master = devices.placement(sym).and_then(|p| p.master).unwrap_or(sym);
            v.views.iter().find(|view| view.list.iter().any(|c| matches!(c, kxmodel::CabSlot::Device(id) if *id == sym || *id == master))).map(|view| view.place.clone())
        };
        let src = kxsdk::api::plant::navigator::NavSource {
            index: &index,
            devices: &devices,
            tag_of: Box::new(|sym, page| this.tag_in(&devices, sym, page)),
            cabinet_listing: Box::new(listing),
            page_place: Box::new(|page| places.get(&page).cloned()),
        };
        kxsdk::api::plant::navigator::build_from(&src, &plant, &chan, &[])
    }

    /// Findings of the project: connection check, sheet layout, plant model against the schematic.
    fn problem_list(&mut self, plant: &PlantModel) -> Vec<Problem> {
        let found = self.connection_findings().unwrap_or_default();
        let sheets = self.sheet_models();
        let refs: Vec<(i64, &kxmodel::Sheet)> = sheets.iter().map(|(_, n, m)| (*n, &**m)).collect();
        let store = if self.has_project() { self.store() } else { None };
        lists::problems_over(found, &refs, store, plant)
    }

    /// Field devices (motors, pumps, sensors, actuators) the field feeder can place.
    pub fn field_devices(&mut self) -> Vec<FieldDevice> {
        let idx = self.book.index();
        kxsdk::api::wiring::feeder::field_devices(&idx).into_iter().map(|s| FieldDevice { name: s.name.trim().to_string(), pins: s.pins.len() }).collect()
    }

    /// Controller patterns for the I/O list: from the project, else the usual ones.
    fn patterns(&self) -> Vec<String> {
        match self.plc_record().controllers {
            c if !c.is_empty() => c,
            _ => default_patterns(),
        }
    }

    /// Are navigator, findings and I/O list of the current state in the cache?
    pub fn lists_ready(&self) -> bool {
        let now = |c: Option<u64>| c == Some(self.gen);
        now(self.lists.nav.as_ref().map(|c| c.0)) && now(self.lists.problems.as_ref().map(|c| c.0)) && now(self.lists.io.as_ref().map(|c| c.0))
    }

    fn plant(&self) -> PlantModel {
        self.plant_model().map(std::borrow::Cow::into_owned).unwrap_or_default()
    }
}
