//! Project lists from a session and the plant model: navigator rows, findings and the I/O list. The core caches them
//! per state and computes them on a worker.

use kxewf::session::datapoints::DataPoint;
use kxewf::session::nets::Severity;
use kxewf::session::Session;
use kxsdk::plant::aggregates::PlantModel;
use kxsdk::plant::navigator;
use kxsdk::plant::reconcile;
use kxsdk::wiring::feeder;
use serde::Serialize;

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

/// Navigator rows from session and plant model.
pub fn nav(s: &mut Session, plant: &PlantModel) -> Vec<NavInfo> {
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
pub fn problems(s: &mut Session, plant: &PlantModel) -> Vec<Problem> {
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
pub fn io_rows(s: &mut Session, pats: &[String]) -> Vec<IoRow> {
    s.data_points(pats).map(|p| p.iter().map(IoRow::from).collect()).unwrap_or_default()
}
