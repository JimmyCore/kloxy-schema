//! Project view of the core: plant model from the sidecar, navigator rows ("to place", aggregates),
//! findings (connections, sheet layout, model ↔ schematic reconciliation) and the field feeder.
//! Everything read only, except the field feeder (one undo step).

use crate::workspace::Workspace;
use kxewf::session::datapoints::{default_patterns, rows_for_csv, DataPoint};
use kxewf::session::nets::Severity;
use kxewf::session::Session;
use kxsdk::plant::aggregates::PlantModel;
use kxsdk::plant::navigator;
use kxsdk::plant::reconcile;
use kxsdk::project::sidecar::{sidecar_path, KProject};
use kxsdk::wiring::feeder;
use serde::Serialize;
use std::path::Path;

/// One navigator row: a device/aggregate with its representations in the schematic.
#[derive(Serialize, Clone, Debug)]
pub struct NavInfo {
    pub key: String,
    pub aks: String,
    pub title: String,
    /// "offen" (in the principle diagram, not yet in the wiring diagram), "platziert" or "abweichend" (wiring without principle)
    pub state: &'static str,
    pub principle_pages: Vec<i64>,
    pub electrical_pages: Vec<i64>,
    pub channels: usize,
    /// suggested AKS for an aggregate without a device
    pub suggest: String,
    pub anlage: String,
}

/// One finding of the check.
#[derive(Serialize, Clone, Debug)]
pub struct Problem {
    /// "Verbindung", "Blattaufbau" or "Abgleich"
    pub source: &'static str,
    /// "fehler", "warnung" or "hinweis"
    pub severity: &'static str,
    pub page: i64,
    pub objs: Vec<kxmodel::ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
}

/// Field devices the field feeder knows.
#[derive(Serialize, Clone, Debug)]
pub struct FieldDevice {
    pub name: String,
    pub pins: usize,
}

/// One row of the I/O list: a data point of a device on a channel of the controller.
#[derive(Serialize, Clone, Debug)]
pub struct IoRow {
    pub anl: String,
    pub aggregate: String,
    /// data point, e.g. "A01"
    pub code: String,
    pub function: &'static str,
    pub device: String,
    pub name: String,
    pub page: i64,
    /// "DI", "DO", "AI", "AO"
    pub channel: &'static str,
    /// controller and pin, e.g. "-A1:DI3"
    pub controller: String,
    pub terminals: String,
}

impl From<&DataPoint> for IoRow {
    fn from(p: &DataPoint) -> Self {
        IoRow {
            anl: p.anl.clone(),
            aggregate: p.aggregate.clone(),
            code: p.code.clone(),
            function: p.function,
            device: p.device.clone(),
            name: p.device_name.clone(),
            page: p.page,
            channel: p.channel.code(),
            controller: p.controller.clone(),
            terminals: p.terminals.join(", "),
        }
    }
}

/// Navigator rows from session and plant model (core thread and worker compute the same).
fn nav_of(s: &mut Session, plant: &PlantModel) -> Vec<NavInfo> {
    if s.project().is_none() {
        return vec![];
    }
    let Ok(chan) = s.channel_report() else { return vec![] };
    navigator::build(s, plant, &chan, &[])
        .iter()
        .map(|r| {
            let planned = r.has_principle() || r.aggregate.is_some();
            let state = if !r.has_electrical() {
                "offen"
            } else if planned {
                "platziert"
            } else {
                "abweichend"
            };
            let mut pp: Vec<i64> = r.principle.iter().map(|d| d.page).collect();
            pp.dedup();
            let mut ep: Vec<i64> = r.electrical.iter().map(|d| d.page).collect();
            ep.dedup();
            NavInfo {
                key: r.label(),
                aks: r.aks.clone(),
                title: r.title.clone(),
                state,
                principle_pages: pp,
                electrical_pages: ep,
                channels: r.channels.len(),
                suggest: r.suggest.clone(),
                anlage: r.anlage(),
            }
        })
        .collect()
}

/// Findings from session and plant model: connection check over all sheets, sheet layout, model ↔ schematic.
fn problems_of(s: &mut Session, plant: &PlantModel) -> Vec<Problem> {
    let mut out: Vec<Problem> = Vec::new();
    if let Ok(found) = s.check_connections() {
        for f in found {
            out.push(Problem {
                source: "Verbindung",
                severity: match f.severity {
                    Severity::Error => "fehler",
                    Severity::Warning => "warnung",
                    Severity::Info => "hinweis",
                },
                page: f.page,
                objs: f.objs,
                at: f.at,
                text: f.text,
            });
        }
    }
    // sheet layout from the index (the connection check above loaded every page)
    for (page, m) in s.index().sheets() {
        for f in feeder::above_terminal_line(m) {
            let name = if f.tag.is_empty() { "Ein Feldgerät".to_string() } else { format!("Feldgerät {}", f.tag) };
            out.push(Problem {
                source: "Blattaufbau",
                severity: "warnung",
                page,
                objs: vec![f.symbol],
                at: Some(f.at),
                text: format!("{name} steht über der Klemmenlinie (y {}): Feldgeräte gehören unter die Klemmen.", kxewf::num::fmt_num(f.line)),
            });
        }
    }
    if s.project().is_some() {
        for f in reconcile::reconcile(s, plant, None, None) {
            out.push(Problem { source: "Abgleich", severity: if f.severity == reconcile::Severity::Warning { "warnung" } else { "hinweis" }, page: 0, objs: vec![], at: None, text: f.text });
        }
    }
    out
}

/// I/O list from the session with the controller patterns.
fn io_of(s: &mut Session, pats: &[String]) -> Vec<IoRow> {
    s.data_points(pats).map(|p| p.iter().map(IoRow::from).collect()).unwrap_or_default()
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
        Lists { gen: self.gen, nav: nav_of(&mut s, &self.plant), problems: problems_of(&mut s, &self.plant), io: io_of(&mut s, &self.pats), plant: self.plant, pats: self.pats }
    }
}

impl Workspace {
    /// Controller patterns for the I/O list: from the project, else the usual ones.
    fn patterns(&self) -> Vec<String> {
        match self.kp.as_ref().map(|k| k.controllers.clone()) {
            Some(c) if !c.is_empty() => c,
            _ => default_patterns(),
        }
    }

    /// For the core thread: the job for the worker, when no follow-up is pending and the lists of this state are missing.
    pub fn lists_job(&mut self) -> Option<ListsJob> {
        if self.lists_ready() || self.lists_sent == Some(self.gen) || self.follow_due() {
            return None;
        }
        let s = self.session.as_ref().filter(|s| s.project().is_some())?;
        let job = ListsJob { view: s.read_view(), plant: self.plant(), pats: self.patterns(), gen: self.gen };
        self.lists_sent = Some(self.gen);
        Some(job)
    }

    /// Are navigator, findings and I/O list of the current state in the cache?
    pub fn lists_ready(&self) -> bool {
        let now = |c: Option<u64>| c == Some(self.gen);
        now(self.nav_cache.as_ref().map(|c| c.0)) && now(self.problems_cache.as_ref().map(|c| c.0)) && now(self.io_cache.as_ref().map(|c| c.0))
    }

    /// Take the worker's lists when state, plant model and patterns are still the same.
    pub fn take_lists(&mut self, l: Lists) {
        if l.gen != self.gen || l.plant != self.plant() || l.pats != self.patterns() {
            return;
        }
        // what the core thread already computed for this state stays
        let now = |c: Option<u64>| c == Some(l.gen);
        if !now(self.nav_cache.as_ref().map(|c| c.0)) {
            self.nav_cache = Some((l.gen, l.nav));
        }
        if !now(self.problems_cache.as_ref().map(|c| c.0)) {
            self.problems_cache = Some((l.gen, l.problems));
        }
        if !now(self.io_cache.as_ref().map(|c| c.0)) {
            self.io_cache = Some((l.gen, l.io));
        }
    }

    fn points(&mut self) -> Vec<DataPoint> {
        let pats = self.patterns();
        match self.session.as_mut().map(|s| s.data_points(&pats)) {
            Some(Ok(p)) => p,
            _ => vec![],
        }
    }

    /// I/O list of the project (data points by controller and channel). Cached per state.
    pub fn io_rows(&mut self) -> Vec<IoRow> {
        if let Some((g, rows)) = &self.io_cache {
            if *g == self.gen {
                return rows.clone();
            }
        }
        let pats = self.patterns();
        let rows = self.session.as_mut().map(|s| io_of(s, &pats)).unwrap_or_default();
        self.io_cache = Some((self.gen, rows.clone()));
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

    /// Navigator rows of the project. Single sheets have none.
    pub fn nav_rows(&mut self) -> Vec<NavInfo> {
        if let Some((g, rows)) = &self.nav_cache {
            if *g == self.gen {
                return rows.clone();
            }
        }
        let plant = self.plant();
        let out = self.session.as_mut().map(|s| nav_of(s, &plant)).unwrap_or_default();
        self.nav_cache = Some((self.gen, out.clone()));
        out
    }

    /// All findings: connection check over all sheets, sheet layout, and the reconciliation of the plant model with the schematic.
    pub fn problems(&mut self) -> Vec<Problem> {
        if let Some((g, p)) = &self.problems_cache {
            if *g == self.gen {
                return p.clone();
            }
        }
        let plant = self.plant();
        let out = self.session.as_mut().map(|s| problems_of(s, &plant)).unwrap_or_default();
        self.problems_cache = Some((self.gen, out.clone()));
        out
    }

    /// Field devices (motors, pumps, sensors, actuators) the field feeder can place.
    pub fn field_devices(&mut self) -> Vec<FieldDevice> {
        let idx = self.book.index();
        kxsdk::wiring::feeder::field_devices(&idx).into_iter().map(|s| FieldDevice { name: s.name.trim().to_string(), pins: s.pins.len() }).collect()
    }
}
