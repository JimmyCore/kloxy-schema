//! Evaluations in the workspace: the tables come from `kxdocs::evaluations`; here the parts list becomes a table sheet
//! (one undo step) and the command `eval.list`.

use crate::base::args::parse_args;
use crate::docs::articles::ArtSources;
use crate::docs::lists::TableOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxdocs::evaluations::{self as ev, PartsOverview};
use kxdocs::lists::{self, ListData};
use kxewf::session::tables::TableSpec;
use kxproject::fields::Subject;
use std::path::Path;

impl Workspace {
    /// Writes the parts list as a table sheet into the schema (replaces the sheet of the last run). One undo step.
    pub fn parts_write_sheet(&mut self, src: &ArtSources) -> Result<TableOut, String> {
        let spec = self.doc.parts_table_spec(src)?;
        self.list_write_table("parts", &spec)
    }
}

impl Document {
    /// Parts per cabinet with prices (EWF article data and article master).
    pub fn parts_overview(&self, src: &ArtSources) -> Result<PartsOverview, String> {
        ev::parts_overview(self.eval_session()?, &src.paths())
    }

    /// Table sheet of the parts list (all cabinets one below the other).
    pub fn parts_table_spec(&self, src: &ArtSources) -> Result<TableSpec, String> {
        ev::parts_table_spec(self.eval_session()?, self.kp.as_ref(), &src.paths())
    }

    /// Writes an evaluation as CSV (semicolon, UTF-8 with BOM). Returns the number of data rows.
    pub fn eval_export_csv(&mut self, id: &str, to: &Path, src: &ArtSources) -> Result<usize, String> {
        kxdocs::lists::write_csv(&self.eval_data(id, src)?, to)
    }

    fn eval_session(&self) -> Result<&kxewf::session::Session, String> {
        self.session.as_ref().ok_or_else(|| ev::NOT_A_PROJECT.to_string())
    }

    /// One evaluation as a table (header and rows).
    pub fn eval_data(&mut self, id: &str, src: &ArtSources) -> Result<ListData, String> {
        let paths = src.paths();
        if self.session.is_none() {
            return self.eval_data_model(id, &paths);
        }
        let s = self.session.as_mut().ok_or_else(|| ev::NOT_A_PROJECT.to_string())?;
        ev::eval_data(s, self.kp.as_ref(), id, &paths)
    }

    /// [`Document::eval_data`] on a kloxy schematic ([`Document::model_data`]).
    fn eval_data_model(&mut self, id: &str, paths: &kxdocs::articles::ArtPaths) -> Result<ListData, String> {
        if !ev::eval_kinds().iter().any(|k| k.id == id) {
            return Err(format!("Auswertung „{id}“ gibt es nicht."));
        }
        self.model_data(lists::data_def(id)?, paths)
    }

    /// A list or evaluation on a kloxy schematic: those over devices, cables, sheets, cable cores and connections read
    /// the model. Those over terminals, sheet functions and data points need the EWF session.
    pub(crate) fn model_data(&mut self, def: &lists::ListDef, paths: &kxdocs::articles::ArtPaths) -> Result<ListData, String> {
        if !self.has_project() {
            return Err(ev::NOT_A_PROJECT.into());
        }
        let kp = self.kp.clone();
        let sources = lists::Sources { plant: kp.as_ref(), articles: paths, project: None };
        let recs = match def.subject().map_err(|e| e.to_string())? {
            Subject::Device => {
                let index = kxmodel::ProjectIndex::build(self.sheet_models().into_iter().map(|(_, n, m)| (n, m)).collect());
                let places = self.page_nums().into_iter().map(|n| (n, self.plant_and_place(n).1)).collect();
                lists::device_records(&self.devices(), &index, &places, sources)
            }
            Subject::Cable => {
                let index = kxmodel::ProjectIndex::build(self.sheet_models().into_iter().map(|(_, n, m)| (n, m)).collect());
                lists::cable_records(&self.devices(), &index, sources)
            }
            Subject::Sheet => {
                let rows = self.page_nums().into_iter().filter_map(|n| {
                    let head = self.book()?.head(self.sheet_id(n)?)?;
                    Some(lists::SheetRow { number: n, title: head.title, revision: head.index, plant: head.plant, place: head.place })
                });
                lists::sheet_records(rows.collect::<Vec<_>>())
            }
            Subject::Core => {
                let typed = lists::typed_cables(&self.devices(), sources);
                let cons = self.connections()?;
                let assigned = self.assigned_cores(&cons);
                lists::core_records(&self.cable_cores(&kxsdk::project::sidecar::core_overrides(kp.as_ref())), &typed, &assigned)
            }
            Subject::Conductor => lists::conductor_records(&self.connections()?),
            _ => return Err(crate::commands::EWF_ONLY.into()),
        };
        Ok(lists::run(def, &recs))
    }

    /// The connections of the project, each with the cores it runs in, drawn or assigned.
    fn connections(&mut self) -> Result<Vec<kxmodel::wirelist::Connection>, String> {
        let pot = self.potentials()?;
        let mut cons = kxmodel::wirelist::connections(&pot, &|p, page| self.tag_of(p, page), &lists::numbering(self.kp.as_ref()));
        self.add_assigned_cores(&mut cons);
        Ok(cons)
    }
}

/// `eval.list` (evaluations, command line): `art=<id>` shows an evaluation as a message (row count, columns),
/// `art=<id>;csv=<file>` writes the CSV, `art=bauteile;blatt=ja` the table sheet. Without arguments the kinds.
pub fn eval_command(w: &mut Workspace, arg: Option<&str>) -> crate::commands::CommandOut {
    let args = parse_args(arg);
    let get = |keys: &[&str]| args.iter().find(|(k, _)| keys.contains(&k.as_str())).map(|(_, v)| v.clone());
    let src = ArtSources { articles_dir: get(&["artikeldaten"]).map(Into::into), company_dir: get(&["firma"]).map(Into::into), catalog_dir: None };
    let Some(id) = get(&["art", "liste"]).or_else(|| args.iter().find(|(k, _)| k.is_empty()).map(|(_, v)| v.clone())) else {
        let list: Vec<String> = kxdocs::evaluations::eval_kinds().iter().map(|k| format!("{} ({})", k.title, k.id)).collect();
        return out(w, true, format!("Auswertungen: {}. Mit art=<Id>, dazu csv=<Datei> oder (Bauteilliste) blatt=ja.", list.join(", ")), vec![]);
    };
    let id = id.to_lowercase();
    if get(&["blatt"]).map(|v| matches!(v.to_lowercase().as_str(), "ja" | "j" | "1" | "true")).unwrap_or(false) {
        if id != "bauteile" {
            return out(w, false, "Als Tabellenblatt lässt sich nur die Bauteilliste schreiben (art=bauteile).", vec![]);
        }
        if w.doc.session.is_none() {
            return out(w, false, crate::commands::EWF_ONLY, vec![]);
        }
        return match w.parts_write_sheet(&src) {
            Ok(o) => out(w, true, o.message, o.changed),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    if let Some(to) = get(&["csv", "ziel", "datei"]) {
        return match w.doc.eval_export_csv(&id, Path::new(&to), &src) {
            Ok(n) => out(w, true, format!("{n} Zeilen → {to}"), vec![]),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    match w.doc.eval_data(&id, &src) {
        Ok(d) => out(w, true, format!("{}: {} Zeilen ({})", d.title, d.rows.len(), d.headers.join(", ")), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}
