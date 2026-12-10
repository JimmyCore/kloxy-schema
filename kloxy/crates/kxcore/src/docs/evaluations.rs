//! Evaluations in the workspace: the tables come from `kxdocs::evaluations`; here the parts list becomes a table sheet
//! (one undo step) and the command `eval.list`.

use crate::base::args::parse_args;
use crate::docs::articles::ArtSources;
use crate::docs::lists::TableOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxdocs::evaluations::{self as ev, PartsOverview};
use kxdocs::lists::ListData;
use kxewf::session::tables::TableSpec;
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
        let s = self.session.as_mut().ok_or_else(|| ev::NOT_A_PROJECT.to_string())?;
        ev::eval_data(s, self.kp.as_ref(), id, &paths)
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
