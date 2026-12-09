//! Revisions on the sheet in the workspace: marks, comparison and the question on opening from `kxdocs::revview`,
//! the revision PDF with the sheets as drawn, SVG export per sheet, and the commands `out.svg` and `out.revpdf`.
//! Nothing here changes the schema or the undo history. The revision PDF refreshes the change list of the open revision
//! in `revisions.json`.

use crate::base::args::{get, parse_args};
use crate::out::out;
use crate::workspace::Workspace;
use kxdocs::revisions::{open_index, Revision};
use kxdocs::revview::{self as rv, RevCompare, RevMarks, RevOpenAsk};
use std::path::Path;

impl Workspace {
    /// The unpacked old state and the marks are stale (a state was replaced): load them again next time.
    pub(crate) fn rev_forget_old(&mut self) {
        self.chk.rev.forget();
    }

    /// Colour marks of the changes (see `RevView::marks`).
    pub fn rev_marks(&mut self, id: Option<&str>) -> RevMarks {
        let folder = self.rev_folder();
        let gen = self.gen;
        match self.session.as_mut() {
            Some(s) => self.chk.rev.marks(s, folder.as_ref(), id, gen),
            None => RevMarks::none(gen, "Kein Schema geöffnet."),
        }
    }

    /// Sheet `page` in the state of revision `id` as a draw list (like `page_bytes`, without the time at the end).
    pub fn rev_old_page_bytes(&mut self, id: &str, page: i64) -> Result<Vec<u8>, String> {
        let folder = self.rev_required()?;
        let (h, items) = self.chk.rev.old_page(&folder, id, page)?;
        Ok(kxrender::picture::encode_page(&h, &items))
    }

    /// Changes of sheet `page` between the state `id` and today.
    pub fn rev_compare(&mut self, id: &str, page: i64) -> Result<RevCompare, String> {
        let folder = self.rev_required()?;
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        self.chk.rev.compare(s, &folder, id, page)
    }

    /// Question when a released schema is opened (see `kxdocs::revview::open_ask`).
    pub fn rev_open_ask(&mut self) -> RevOpenAsk {
        let Some(folder) = self.rev_folder() else { return RevOpenAsk::default() };
        self.session.as_mut().map(|s| rv::open_ask(s, &folder)).unwrap_or_default()
    }

    /// Revision PDF: change list, then the sheets with changes, each change as a cloud with triangle and index.
    /// Without `id` the open revision (its change list is refreshed first), otherwise the last released.
    /// Returns the number of pages and the index.
    pub fn rev_pdf(&mut self, path: &Path, id: Option<&str>) -> Result<(usize, String), String> {
        if self.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        let folder = self.rev_required()?;
        let mut st = folder.store()?;
        if id.is_none() && open_index(&st).is_some() {
            self.rev_refresh_in(&mut st)?;
            folder.write(&st)?;
        }
        let i = rv::pick(&st, id).ok_or("Keine Revision vorhanden.")?;
        let rev: Revision = st.revisions[i].clone();
        let pages = rv::changed_pages(&rev);
        if pages.is_empty() {
            return Err("Keine Änderungen zum Ausgeben.".into());
        }
        let mut sheets: Vec<kxewf::pdf::PdfPage> = Vec::new();
        for n in &pages {
            if let Some(s) = self.session.as_mut() {
                if s.ensure_loaded(*n).is_err() {
                    continue;
                }
            }
            let mut items = self.page_items(*n).as_ref().clone();
            let Some(h) = self.session.as_ref().and_then(|s| s.doc(*n)).map(|d| d.header()) else { continue };
            rv::annotate(&mut items, &rev, *n);
            sheets.push(kxewf::pdf::PdfPage { width: h.paper[2], height: h.paper[3], items });
        }
        let project = self.session.as_ref().map(|s| s.title().trim_end_matches(".ewf").to_string()).unwrap_or_default();
        let mut all = rv::change_list_pages(&rev, &project);
        all.append(&mut sheets);
        std::fs::write(path, kxewf::pdf::to_pdf(&all)).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok((all.len(), rev.index))
    }

    /// File name proposed for the revision PDF.
    pub fn rev_pdf_name(&self, id: Option<&str>) -> String {
        let title = self.session.as_ref().map(|s| s.title()).unwrap_or_else(|| "Schema".into());
        let index = self.rev_folder().and_then(|f| f.read().ok().flatten()).and_then(|st| rv::pick(&st, id).map(|i| st.revisions[i].index.clone()));
        rv::pdf_name(&title, index.as_deref())
    }

    /// A sheet as SVG (lists with their content, cabinet and terminal views included).
    pub fn export_svg(&mut self, path: &Path, page: i64) -> Result<(), String> {
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        s.ensure_loaded(page).map_err(|e| format!("Blatt {page}: {e}"))?;
        let s = self.session.as_ref().expect("schema open: checked above");
        let doc = s.doc(page).ok_or("Blatt nicht gefunden.")?;
        let lists = s.model(page).is_some_and(|m| !m.tables.is_empty());
        let svg = match s.project() {
            Some(p) if lists => {
                let arts = kxdocs::articles::articles_data(&crate::docs::articles::default_paths());
                let lookup = |id: &str| s.symbol_lookup.as_ref().and_then(|f| f(id));
                kxewf::svg::to_svg_with(doc, &s.logos(), &kxewf::lists::ProjectLists::new(p, &arts).with_symbols(&lookup))
            }
            _ => kxewf::svg::to_svg(doc, &s.logos()),
        };
        std::fs::write(path, svg).map_err(|e| format!("{}: {e}", path.display()))
    }
}

// ------------------------------------------------------------------ commands

/// `out.svg`: writes a sheet as SVG. `arg`: `datei=<path>;blatt=<no>` (without a sheet the one shown last).
pub fn out_svg_cmd(w: &mut Workspace, arg: Option<&str>) -> crate::commands::CommandOut {
    if w.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let a = parse_args(arg);
    let Some(file) = get(&a, &["datei", "file", "pfad"]).filter(|f| !f.is_empty()) else { return out(w, false, "Keine Zieldatei angegeben (datei=…).", vec![]) };
    let page = match get(&a, &["blatt", "seite", "page"]) {
        Some(p) => match p.parse::<i64>() {
            Ok(n) => n,
            Err(_) => return out(w, false, format!("Blatt „{p}“ ist keine Zahl."), vec![]),
        },
        None => {
            if w.view_page != 0 {
                w.view_page
            } else {
                w.session.as_ref().and_then(|s| s.page_list().first().map(|p| p.0)).unwrap_or(0)
            }
        }
    };
    match w.export_svg(Path::new(file), page) {
        Ok(()) => out(w, true, format!("SVG gespeichert (Blatt {page}): {file}"), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `out.revpdf`: writes the revision PDF. `arg`: `datei=<path>;id=<revision>` (without an id the open one, otherwise the last).
pub fn out_revpdf_cmd(w: &mut Workspace, arg: Option<&str>) -> crate::commands::CommandOut {
    if w.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let a = parse_args(arg);
    let Some(file) = get(&a, &["datei", "file", "pfad"]).filter(|f| !f.is_empty()) else { return out(w, false, "Keine Zieldatei angegeben (datei=…).", vec![]) };
    match w.rev_pdf(Path::new(file), get(&a, &["id", "revision"]).filter(|i| !i.is_empty())) {
        Ok((n, index)) => out(w, true, format!("Revisions-PDF (Index {index}): {n} Seiten → {file}"), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}
