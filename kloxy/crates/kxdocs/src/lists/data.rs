//! The data of a list: header, widths, rows and what each row points at.

use super::def::{shipped_def, ListDef, Output, SheetColumn};
use super::edit::ListField;
use super::engine::{run, Record};
use super::kinds::{kind_by_id, NOT_A_PROJECT};
use super::records::{needs_potentials, records, Sources};
use crate::articles::ArtPaths;
use kxewf::session::Session;
use kxmodel::table::{TableOutput, TableSpec};
use kxmodel::{Devices, PlacementId, TagId};
use kxproject::fields::Subject;
use kxproject::Project;
use kxsdk::project::sidecar::KProject;
use serde::{Deserialize, Serialize};

/// Data of a list (header, relative column widths, rows) for display, CSV and table sheet.
#[derive(Serialize, Clone, Debug, Default)]
pub struct ListData {
    pub kind: String,
    pub title: String,
    pub headers: Vec<String>,
    pub widths: Vec<f64>,
    pub rows: Vec<Vec<String>>,
    /// per row the devices it points to (empty for lists without devices)
    pub refs: Vec<RowRef>,
    /// per column what can be edited in it (empty: nothing)
    pub edit: Vec<Option<ListField>>,
    /// how the rows go onto sheets, as the definition says
    #[serde(skip_serializing_if = "is_default_output")]
    pub output: Output,
    /// the rows (by place in `rows`) where a new sheet starts
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub page_breaks: Vec<usize>,
}

fn is_default_output(o: &Output) -> bool {
    *o == Output::default()
}

impl ListData {
    /// How the rows go onto sheets.
    pub fn table_output(&self) -> TableOutput {
        TableOutput { page_breaks: self.page_breaks.clone(), reserve_rows: self.output.reserve_rows, repeat_header: !self.output.header_once }
    }

    /// The list as a table of sheets: the columns the definition names for a sheet (else all), the rows, the page breaks.
    pub fn table_spec(&self) -> TableSpec {
        let cols: Vec<(usize, f64, String)> = if self.output.sheet_columns.is_empty() {
            (0..self.headers.len()).map(|c| (c, self.widths.get(c).copied().unwrap_or(1.0), self.headers[c].clone())).collect()
        } else {
            let named = |s: &SheetColumn| s.header.clone().unwrap_or_else(|| self.headers[s.column].clone());
            self.output.sheet_columns.iter().filter(|s| s.column < self.headers.len()).map(|s| (s.column, s.width, named(s))).collect()
        };
        let pick = |r: &Vec<String>| cols.iter().map(|(c, _, _)| r.get(*c).cloned().unwrap_or_default()).collect();
        TableSpec {
            title: self.title.clone(),
            headers: cols.iter().map(|(_, _, h)| h.clone()).collect(),
            widths: cols.iter().map(|(_, w, _)| *w).collect(),
            rows: self.rows.iter().map(pick).collect(),
            output: self.table_output(),
        }
    }
}

/// Where a row points: its devices (main device first) and the sheet of the first; the device or cable the row is,
/// drawn or not.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct RowRef {
    pub syms: Vec<PlacementId>,
    pub page: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<TagId>,
    /// the wire pieces of a connection, on sheet `page`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wires: Vec<kxmodel::ElementId>,
    /// the objects of the project file the row shows (project articles, data points)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<kxproject::ObjectId>,
}

/// Sheet of a placement (0 when the register does not know it).
pub(super) fn sym_page(devs: &Devices, sym: PlacementId) -> i64 {
    devs.placement(sym).map(|p| p.page).unwrap_or(0)
}

/// Reference designation with plant function and location from the plant model (==function =plant ++location +place
/// -tag).
pub fn designation(plant: Option<&KProject>, anl: &str, ort: &str, tag: &str) -> String {
    match plant {
        Some(k) => k.full_designation(anl, ort, tag),
        None => KProject::default().full_designation(anl, ort, tag),
    }
}

/// One data point of the I/O list.
#[derive(Clone, Debug, Default)]
pub struct IoEntry {
    pub anl: String,
    pub aggregate: String,
    pub code: String,
    pub function: String,
    pub device: String,
    pub channel: String,
    pub controller: String,
    pub page: i64,
}

impl From<&kxewf::session::datapoints::DataPoint> for IoEntry {
    fn from(p: &kxewf::session::datapoints::DataPoint) -> Self {
        IoEntry {
            anl: p.anl.clone(),
            aggregate: p.aggregate.clone(),
            code: p.code.clone(),
            function: p.function.to_string(),
            device: p.device.clone(),
            channel: p.channel.code().to_string(),
            controller: p.controller.clone(),
            page: p.page,
        }
    }
}

/// The I/O list from its data points.
pub fn io_data(plant: Option<&KProject>, points: &[IoEntry]) -> ListData {
    io_data_with(shipped_def("eingabe").expect("the I/O list is shipped"), plant, points)
}

/// A list over data points from data points already read (the I/O list of the project is cached).
pub fn io_data_with(def: &ListDef, plant: Option<&KProject>, points: &[IoEntry]) -> ListData {
    let recs: Vec<Record> = points.iter().map(|p| io_record(plant, p)).collect();
    run(def, &recs)
}

/// The record of a data point as the I/O list reads it.
pub(super) fn io_record(plant: Option<&KProject>, p: &IoEntry) -> Record {
    let mut r = Record::new(true);
    r.page = p.page;
    r.text("plant.code", &p.anl).text("aggregate", &p.aggregate).text("code", &p.code).text("function", &p.function).text("device.tag", &p.device);
    r.text("device.designation", designation(plant, &p.anl, "", &p.device)).text("sheet.number", p.page.to_string()).text("channel", &p.channel).text("controller_pin", &p.controller);
    r
}

/// Data of a list with a table (`geraete`, `stueck`, `klemmen`, `kabel`, `anlagen`, `eingabe`, `bauteile`) or of an
/// evaluation (`adern`, `verbindungen`, `datenpunkte`), from its shipped definition. Header in `headers`, rows without it.
pub fn data(s: &mut Session, plant: Option<&KProject>, kind: &str, src: &ArtPaths) -> Result<ListData, String> {
    data_of(s, Sources { plant, articles: src, project: None, channels: None, schematic: None }, data_def(kind)?)
}

/// The shipped definition of a list with a table or of an evaluation.
pub fn data_def(kind: &str) -> Result<&'static ListDef, String> {
    match kind_by_id(kind) {
        Some(k) => shipped_def(k.id).filter(|_| k.has_data).ok_or_else(|| format!("Für „{}“ gibt es keine Daten (Listenobjekt: die Zeilen folgen dem Projekt).", k.title)),
        None => shipped_def(kind.trim()).filter(|d| crate::evaluations::eval_kinds().iter().any(|k| k.id == d.id)).ok_or_else(|| format!("Listenart „{kind}“ gibt es nicht.")),
    }
}

/// Data of any list definition, shipped or not.
pub fn data_of(s: &mut Session, src: Sources, def: &ListDef) -> Result<ListData, String> {
    Ok(ewf_edit(run(def, &records_of(s, src, def)?)))
}

/// EWF keeps the data of a cable at its symbol and shows a core by its symbol: a list over the session does not edit
/// the columns of the cable's own record nor the core of a connection.
pub fn ewf_edit(mut d: ListData) -> ListData {
    for e in d.edit.iter_mut().filter(|e| e.is_some_and(|f| f.kloxy_only())) {
        *e = None;
    }
    d
}

/// The records a definition reads, with what its subject needs loaded first.
pub fn records_of(s: &mut Session, src: Sources, def: &ListDef) -> Result<Vec<Record>, String> {
    if s.project().is_none() {
        return Err(NOT_A_PROJECT.into());
    }
    let subject = def.subject().map_err(|e| e.to_string())?;
    if subject == Subject::Terminal {
        s.load_terminal_pages().map_err(|e| format!("Die Blätter mit Klemmen konnten nicht gelesen werden: {e}"))?;
    }
    let pot = if needs_potentials(subject) { Some(s.potentials().map_err(|e| format!("Die Netze konnten nicht gebildet werden: {e}"))?) } else { None };
    Ok(super::records::with_project_objects(def, src, records(s, pot.as_deref(), src, subject)?))
}

/// A definition run on the open project while it is edited: its rows, its problems and how many records have a value
/// in each field, so the field picker shows what the project fills.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Preview {
    pub data: ListData,
    /// records of the subject before the filter
    pub records: usize,
    /// per path the number of records with a value, most filled first
    pub filled: Vec<(String, usize)>,
    pub problems: Vec<String>,
}

/// What is wrong with a definition: its own problems and the attributes of the project it does not know.
pub fn preview_problems(def: &ListDef, project: Option<&Project>) -> Vec<String> {
    let mut problems = super::library::problems(def);
    problems.extend(super::library::unknown_attributes(def, project));
    problems
}

/// Whether a definition can run at all: it needs a subject that has records.
pub fn preview_runs(def: &ListDef, problems: &[String]) -> bool {
    def.subject().is_ok() && !problems.iter().any(|p| p.starts_with("Listen über"))
}

/// Runs `def` on the project. A definition with problems still runs: unknown fields stay empty.
pub fn preview(s: &mut Session, src: Sources, def: &ListDef) -> Result<Preview, String> {
    let problems = preview_problems(def, src.project);
    if !preview_runs(def, &problems) {
        return Ok(Preview { problems, ..Default::default() });
    }
    Ok(preview_of(def, records_of(s, src, def)?, problems))
}

/// [`preview`] on the records of the definition, read already.
pub fn preview_of(def: &ListDef, recs: Vec<Record>, problems: Vec<String>) -> Preview {
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for r in &recs {
        for p in r.paths() {
            *counts.entry(p).or_default() += 1;
        }
    }
    let mut filled: Vec<(String, usize)> = counts.into_iter().map(|(p, n)| (p.to_string(), n)).collect();
    filled.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Preview { data: ewf_edit(run(def, &recs)), records: recs.len(), filled, problems }
}
