//! Evaluations in the workspace: the tables come from `kxdocs::evaluations`; here the parts list becomes a table sheet
//! (one undo step) and the command `eval.list`.

use crate::base::args::parse_args;
use crate::docs::articles::ArtSources;
use crate::docs::lists::TableOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxdocs::evaluations::{self as ev, PartsOverview};
use kxdocs::lists::{self, ListData};
use kxmodel::table::TableSpec;
use kxproject::fields::Subject;
use std::path::{Path, PathBuf};

impl Workspace {
    /// Writes the parts list as a table sheet into the schema (replaces the sheet of the last run). One undo step.
    pub fn parts_write_sheet(&mut self, src: &ArtSources) -> Result<TableOut, String> {
        let spec = self.doc.parts_table_spec(src)?;
        self.list_write_table("parts", &spec)
    }
}

impl Document {
    /// Parts per cabinet with prices (EWF article data and article master).
    pub fn parts_overview(&mut self, src: &ArtSources) -> Result<PartsOverview, String> {
        let recs = self.list_records(lists::shipped_def("bauteile").expect("the parts list is shipped"), &src.paths())?;
        Ok(ev::parts_overview_of(&recs, &src.paths()))
    }

    /// The types of the project the article master does not know yet become articles; returns how many.
    pub fn take_project_articles(&mut self, src: &ArtSources) -> Result<usize, String> {
        match self.session.as_ref() {
            Some(s) => kxdocs::articles::article_take_project(s, &src.paths()),
            None => kxdocs::articles::article_take_overview(&self.parts_overview(src)?, &src.paths()),
        }
    }

    /// How often the open project uses each article type: what deleting an article checks.
    pub fn used_article_types(&mut self, src: &ArtSources) -> kxdocs::articles::Used {
        self.parts_overview(src).map(|ov| kxdocs::articles::used_in(&ov)).unwrap_or_default()
    }

    /// Table sheet of the parts list (all cabinets one below the other).
    pub fn parts_table_spec(&mut self, src: &ArtSources) -> Result<TableSpec, String> {
        let d = self.list_data_of(lists::shipped_def("bauteile").expect("the parts list is shipped"), &src.paths())?;
        if d.rows.is_empty() {
            return Err("Keine Geräte im Projekt.".into());
        }
        Ok(d.table_spec())
    }

    /// Writes an evaluation as CSV (semicolon, UTF-8 with BOM). Returns the number of data rows.
    pub fn eval_export_csv(&mut self, id: &str, to: &Path, src: &ArtSources) -> Result<usize, String> {
        kxdocs::lists::write_csv(&self.eval_data(id, src)?, to)
    }

    /// One evaluation as a table (header and rows).
    pub fn eval_data(&mut self, id: &str, src: &ArtSources) -> Result<ListData, String> {
        if !ev::eval_kinds().iter().any(|k| k.id == id) {
            return Err(format!("Auswertung „{id}“ gibt es nicht."));
        }
        self.list_data_of(lists::data_def(id)?, &src.paths())
    }

    /// A list or evaluation on the open schematic, either store, with the project file and the channels its data
    /// points are bound to. An EWF schematic does not edit the columns it keeps at the symbols.
    pub(crate) fn list_data_of(&mut self, def: &lists::ListDef, paths: &kxdocs::articles::ArtPaths) -> Result<ListData, String> {
        let recs = self.list_records(def, paths)?;
        let d = lists::run(def, &recs);
        Ok(if self.session.is_some() { lists::ewf_edit(d) } else { d })
    }

    /// The records a definition reads from the open schematic, either store.
    pub(crate) fn list_records(&mut self, def: &lists::ListDef, paths: &kxdocs::articles::ArtPaths) -> Result<Vec<lists::Record>, String> {
        if self.session.is_none() {
            return self.model_records(def, paths);
        }
        let (kp, project, channels) = (self.kp.clone(), self.objects_project().map(|p| p.into_owned()), self.channels_for(def));
        let schematic = self.project.as_ref().map(|l| l.schematic);
        let src = lists::Sources { plant: kp.as_ref(), articles: paths, project: project.as_ref(), channels: Some(&channels), schematic };
        lists::records_of(self.session.as_mut().expect("checked above"), src, def)
    }

    /// The channels of the data points, for a definition over data points.
    fn channels_for(&self, def: &lists::ListDef) -> std::collections::BTreeMap<String, String> {
        match def.subject() {
            Ok(Subject::DataPoint) => self.point_channels(),
            _ => Default::default(),
        }
    }

    /// The records a definition reads from a kloxy schematic.
    pub(crate) fn model_records(&mut self, def: &lists::ListDef, paths: &kxdocs::articles::ArtPaths) -> Result<Vec<lists::Record>, String> {
        if !self.has_project() {
            return Err(ev::NOT_A_PROJECT.into());
        }
        let kp = self.kp.clone();
        let project = self.objects_project().map(|p| p.into_owned());
        let schematic = self.project.as_ref().map(|l| l.schematic);
        let channels = self.channels_for(def);
        let sources = lists::Sources { plant: kp.as_ref(), articles: paths, project: project.as_ref(), channels: Some(&channels), schematic };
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
                lists::core_records(&self.cable_cores(&self.core_overrides()), &typed, &assigned)
            }
            Subject::Conductor => lists::conductor_records(&self.connections()?),
            Subject::DataPoint => {
                let patterns = kxplant::io::patterns_of(&self.plc_record().controllers);
                lists::data_point_records(&self.data_points(&patterns)?, kp.as_ref())
            }
            Subject::Terminal => lists::terminal_records(self.store().ok_or(ev::NOT_A_PROJECT)?, kxewf::session::listrows::TerminalOrder::Strip),
            Subject::SheetFunction => lists::sheet_function_records(self.store().ok_or(ev::NOT_A_PROJECT)?, &self.level_names().anlagen),
            // without a project only its own project articles are there
            Subject::Object(k) if schematic.is_none() && k != kxproject::ObjectKind::ProjectArticle => return Err(lists::NO_PROJECT_FILE.into()),
            s @ (Subject::Object(_) | Subject::IssuedDoc | Subject::OfferPosition) if schematic.is_some() || matches!(s, Subject::Object(_)) => {
                let p = project.as_ref().ok_or(lists::NO_PROJECT_FILE)?;
                let mut recs = lists::project_subject_records(p, s)?;
                // project articles of a plant of another schematic are that schematic's
                recs.retain(|r| r.object.is_none_or(|o| p.belongs_to(o, schematic)));
                recs
            }
            Subject::IssuedDoc | Subject::OfferPosition => return Err(lists::NO_PROJECT_FILE.into()),
            other => return Err(format!("Listen über «{}» gibt es noch nicht.", other.label())),
        };
        Ok(lists::with_project_objects(def, sources, recs))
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
/// `art=<id>;csv=<file>` writes the CSV, `xlsx=<file>` the Excel file, `pdf=<file>` the PDF, `blatt=ja` the table sheet. Without arguments the kinds.
pub fn eval_command(w: &mut Workspace, arg: Option<&str>) -> crate::commands::CommandOut {
    let args = parse_args(arg);
    let get = |keys: &[&str]| args.iter().find(|(k, _)| keys.contains(&k.as_str())).map(|(_, v)| v.clone());
    let src = ArtSources { articles_dir: get(&["artikeldaten"]).map(Into::into), company_dir: get(&["firma"]).map(Into::into), catalog_dir: None };
    let Some(id) = get(&["art", "liste"]).or_else(|| args.iter().find(|(k, _)| k.is_empty()).map(|(_, v)| v.clone())) else {
        let list: Vec<String> = kxdocs::evaluations::eval_kinds().iter().map(|k| format!("{} ({})", k.title, k.id)).collect();
        return out(w, true, format!("Auswertungen: {}. Mit art=<Id>, dazu csv=<Datei>, xlsx=<Datei>, pdf=<Datei> oder blatt=ja.", list.join(", ")), vec![]);
    };
    let id = id.to_lowercase();
    // calls of the AI: files only in the allowed folders
    if crate::docs::projdata::ai_origin() {
        for key in ["pdf", "xlsx", "csv", "ziel", "datei", "form", "formular"] {
            if let Some(p) = get(&[key]).filter(|p| !p.trim().is_empty()) {
                if let Err(e) = crate::docs::projdata::path_allowed(w, Path::new(p.trim())) {
                    return out(w, false, e, vec![]);
                }
            }
        }
    }
    if get(&["blatt"]).map(|v| matches!(v.to_lowercase().as_str(), "ja" | "j" | "1" | "true")).unwrap_or(false) {
        if id == "bauteile" {
            return match w.parts_write_sheet(&src) {
                Ok(o) => out(w, true, o.message, o.changed),
                Err(e) => out(w, false, e, vec![]),
            };
        }
        return match w.list_write(&id) {
            Ok(o) => out(w, true, o.message, o.changed),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    let form = get(&["form", "formular"]).map(PathBuf::from);
    if let Some(to) = get(&["pdf"]) {
        return match w.doc.list_export_pdf(&id, Path::new(&to), form.as_deref()) {
            Ok(n) => out(w, true, format!("{n} Zeilen → {to}"), vec![]),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    if let Some(to) = get(&["xlsx"]) {
        return match w.doc.list_export_xlsx(std::slice::from_ref(&id), Path::new(&to)) {
            Ok(n) => out(w, true, format!("{n} Zeilen → {to}"), vec![]),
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
