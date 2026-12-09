//! Project view of the core: plant model from the sidecar, and the cached project lists (navigator, findings, I/O
//! list from `kxplant::lists`), computed on a worker after a change.

use crate::workspace::{Document, Workspace};
use kxewf::session::datapoints::{default_patterns, rows_for_csv, DataPoint};
use kxewf::session::Session;
use kxplant::lists::{self, FieldDevice, IoRow, NavInfo, Problem};
use kxsdk::plant::aggregates::PlantModel;
use kxsdk::project::sidecar::{sidecar_path, KProject};
use std::path::Path;

/// Navigator, findings and I/O list, each with the revision it was computed for.
#[derive(Default)]
pub(crate) struct ListsCache {
    pub(crate) nav: Option<(u64, Vec<NavInfo>)>,
    pub(crate) io: Option<(u64, Vec<IoRow>)>,
    pub(crate) problems: Option<(u64, Vec<Problem>)>,
    /// revision for which a worker computes the three lists (`ListsJob`)
    pub(crate) sent: Option<u64>,
}

impl ListsCache {
    /// Forgets the lists (the worker job sent stays).
    pub(crate) fn clear(&mut self) {
        self.nav = None;
        self.io = None;
        self.problems = None;
    }
}

/// Job for the worker: navigator, findings and I/O list on a read copy of the session, once
/// the follow-up is done. So the UI takes them from the cache after a change.
pub struct ListsJob {
    view: Session,
    plant: PlantModel,
    pats: Vec<String>,
    gen: u64,
}

/// The three lists with what they were computed from.
pub struct Lists {
    gen: u64,
    plant: PlantModel,
    pats: Vec<String>,
    nav: Vec<NavInfo>,
    problems: Vec<Problem>,
    io: Vec<IoRow>,
}

impl ListsJob {
    pub fn run(self) -> Lists {
        let mut s = self.view;
        Lists { gen: self.gen, nav: lists::nav(&mut s, &self.plant), problems: lists::problems(&mut s, &self.plant), io: lists::io_rows(&mut s, &self.pats), plant: self.plant, pats: self.pats }
    }
}

impl Workspace {
    /// For the core thread: the job for the worker, when no follow-up is pending and the lists of this state are missing.
    pub fn lists_job(&mut self) -> Option<ListsJob> {
        if self.doc.lists_ready() || self.doc.lists.sent == Some(self.doc.gen) || self.follow_due() {
            return None;
        }
        let s = self.doc.session.as_ref().filter(|s| s.project().is_some())?;
        let job = ListsJob { view: s.read_view(), plant: self.doc.plant(), pats: self.doc.patterns(), gen: self.doc.gen };
        self.doc.lists.sent = Some(self.doc.gen);
        Some(job)
    }

    /// Take the worker's lists when state, plant model and patterns are still the same.
    pub fn take_lists(&mut self, l: Lists) {
        if l.gen != self.doc.gen || l.plant != self.doc.plant() || l.pats != self.doc.patterns() {
            return;
        }
        // what the core thread already computed for this state stays
        let now = |c: Option<u64>| c == Some(l.gen);
        if !now(self.doc.lists.nav.as_ref().map(|c| c.0)) {
            self.doc.lists.nav = Some((l.gen, l.nav));
        }
        if !now(self.doc.lists.problems.as_ref().map(|c| c.0)) {
            self.doc.lists.problems = Some((l.gen, l.problems));
        }
        if !now(self.doc.lists.io.as_ref().map(|c| c.0)) {
            self.doc.lists.io = Some((l.gen, l.io));
        }
    }

    fn points(&mut self) -> Vec<DataPoint> {
        let pats = self.doc.patterns();
        match self.doc.session.as_mut().map(|s| s.data_points(&pats)) {
            Some(Ok(p)) => p,
            _ => vec![],
        }
    }

    /// I/O list of the project (data points by controller and channel). Cached per state.
    pub fn io_rows(&mut self) -> Vec<IoRow> {
        if let Some((g, rows)) = &self.doc.lists.io {
            if *g == self.doc.gen {
                return rows.clone();
            }
        }
        let pats = self.doc.patterns();
        let rows = self.doc.session.as_mut().map(|s| lists::io_rows(s, &pats)).unwrap_or_default();
        self.doc.lists.io = Some((self.doc.gen, rows.clone()));
        rows
    }

    /// Writes the I/O list as CSV (semicolon, with BOM, for Excel). Returns the number of data rows.
    pub fn io_export(&mut self, path: &Path) -> Result<usize, String> {
        let rows = rows_for_csv(&self.points());
        // Excel reads tags like `-K1` as a formula otherwise
        let esc = |s: &str| {
            let s = kxewf::pricelist::guard_cell(s);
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

    /// Navigator rows of the project. Single sheets have none.
    pub fn nav_rows(&mut self) -> Vec<NavInfo> {
        if let Some((g, rows)) = &self.doc.lists.nav {
            if *g == self.doc.gen {
                return rows.clone();
            }
        }
        let plant = self.doc.plant();
        let out = self.doc.session.as_mut().map(|s| lists::nav(s, &plant)).unwrap_or_default();
        self.doc.lists.nav = Some((self.doc.gen, out.clone()));
        out
    }

    /// All findings: connection check over all sheets, sheet layout, and the reconciliation of the plant model with the schematic.
    pub fn problems(&mut self) -> Vec<Problem> {
        if let Some((g, p)) = &self.doc.lists.problems {
            if *g == self.doc.gen {
                return p.clone();
            }
        }
        let plant = self.doc.plant();
        let out = self.doc.session.as_mut().map(|s| lists::problems(s, &plant)).unwrap_or_default();
        self.doc.lists.problems = Some((self.doc.gen, out.clone()));
        out
    }

    /// Field devices (motors, pumps, sensors, actuators) the field feeder can place.
    pub fn field_devices(&mut self) -> Vec<FieldDevice> {
        let idx = self.doc.book.index();
        kxsdk::wiring::feeder::field_devices(&idx).into_iter().map(|s| FieldDevice { name: s.name.trim().to_string(), pins: s.pins.len() }).collect()
    }
}

impl Document {
    /// Controller patterns for the I/O list: from the project, else the usual ones.
    fn patterns(&self) -> Vec<String> {
        match self.kp.as_ref().map(|k| k.controllers.clone()) {
            Some(c) if !c.is_empty() => c,
            _ => default_patterns(),
        }
    }

    /// Are navigator, findings and I/O list of the current state in the cache?
    pub fn lists_ready(&self) -> bool {
        let now = |c: Option<u64>| c == Some(self.gen);
        now(self.lists.nav.as_ref().map(|c| c.0)) && now(self.lists.problems.as_ref().map(|c| c.0)) && now(self.lists.io.as_ref().map(|c| c.0))
    }

    /// Reads the schematic's sidecar (`<Name>.schemagpt.json`); without one the model stays empty.
    pub(crate) fn load_kproject(&mut self, schema: &Path) {
        self.kp = KProject::load(&sidecar_path(schema));
        // the sheet kind the user chose applies right after opening
        if let (Some(kp), Some(s)) = (self.kp.as_ref(), self.session.as_mut()) {
            kxsdk::project::sheetkind::apply(kp, s);
        }
    }

    fn plant(&self) -> PlantModel {
        self.kp.as_ref().map(|k| k.plant.clone()).unwrap_or_default()
    }
}
