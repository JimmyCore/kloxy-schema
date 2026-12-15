//! Lists in the workspace: list sheets as undo steps (table sheets, list sheets, rebuilding the rows). What the lists contain is `kxdocs::lists`.

use crate::docs::articles::{default_paths, ArtSources};
use crate::docs::projdata::sidecar_changed;
pub use crate::docs::revisions::revision;
use crate::workspace::{Document, Workspace};
use kxdocs::lists::{self as li, kind_by_id, IoEntry, ListData, ListOverview, SheetSource};
use kxmodel::form::SheetType;
use kxmodel::table::TableSpec;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Result of writing a table sheet.
#[derive(Serialize)]
pub struct TableOut {
    pub message: String,
    pub pages: Vec<i64>,
    pub rows: usize,
    pub changed: Vec<i64>,
    pub info: crate::workspace::WorkspaceInfo,
}

/// Result of adding a list sheet.
#[derive(Serialize)]
pub struct SheetOut {
    pub message: String,
    pub page: i64,
    pub changed: Vec<i64>,
    pub info: crate::workspace::WorkspaceInfo,
}

impl Workspace {
    /// Writes or replaces a table sheet: the sheets of the last run (`table_pages[key]`) are reused, extra ones
    /// removed, new ones added after the last sheet. `key`: `devices`, `io`, `parts`.
    /// One undo step; the sheet numbers are kept with the project (the sidecar of an EWF project, the project record of a
    /// kloxy project).
    pub fn list_write_table(&mut self, key: &str, spec: &TableSpec) -> Result<TableOut, String> {
        if !self.doc.has_project() {
            return Err("Listenblätter gibt es nur in einem Schema, nicht im Einzelblatt.".into());
        }
        self.doc.proposal.guard()?;
        let form = self.doc.form_for(SheetType::List).ok_or("Kein Formular gefunden (Ordner „Formulare“ neben den Symbolen).")?;
        self.write_table_on(key, spec, &form, None)
    }

    /// [`Workspace::list_write_table`] on the form file `form`; `first`: the first number for new sheets (default: the
    /// highest plus one).
    pub(crate) fn write_table_on(&mut self, key: &str, spec: &TableSpec, form_path: &Path, first: Option<i64>) -> Result<TableOut, String> {
        let form = kxplant::structure::read_form(form_path)?;
        let first = first.unwrap_or_else(|| self.doc.next_page_num());
        // without a plant model one is made from the defaults now, BEFORE the step records its state: otherwise the step
        // would record empty sheet kinds/plants/tag profiles, and undo would empty the new model's defaults
        let kp_was_none = self.doc.session.is_some() && self.doc.kp.is_none();
        if kp_was_none {
            self.doc.ensure_kp();
        }
        let area = kxsdk::standard::forms::FormExtras::load(form_path)?.area_for(key);
        match self.doc.edit_tables(key, |s, existing| li::write_table_sheets(s, first, existing, spec, &form, area)) {
            Ok(done) => {
                self.doc.touch_all();
                sidecar_changed(&self.doc);
                let pages = done.value;
                let list = pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
                let message = format!("{} auf Blatt {list} geschrieben ({} Zeilen). Erneut ausführen ersetzt das Blatt.", spec.title, spec.rows.len());
                Ok(TableOut { message, rows: spec.rows.len(), changed: self.doc.page_nums(), pages, info: self.info() })
            }
            Err(e) => {
                // remove the plant model made only for this attempt
                if kp_was_none {
                    self.doc.kp = None;
                }
                Err(format!("Blatt konnte nicht geschrieben werden: {e}"))
            }
        }
    }

    /// Writes a list as a table sheet: the device, I/O and parts list, and every other list of a definition (an
    /// evaluation, a list of the company). The lists that are list objects in EWF (contents, parts, terminal plan, cable
    /// list) are added with `list_add_sheet` instead.
    pub fn list_write(&mut self, kind: &str) -> Result<TableOut, String> {
        let (key, spec) = self.doc.list_sheet_spec(kind)?;
        self.list_write_table(&key, &spec)
    }

    /// Adds a list sheet of a kind (`inhalt`, `stueck`, `klemmen`, `kabel`): the page with the list object comes from a
    /// project (`template`; default: the first of `list_templates`), without one it is built on the company form. If the
    /// project has sheets of this kind already, the new list shows the next entries. `num`: sheet number (default: the
    /// next free one), `title`: default that of the template. One undo step.
    pub fn list_add_sheet(&mut self, kind: &str, num: Option<i64>, title: Option<&str>, template: Option<&Path>) -> Result<SheetOut, String> {
        let k = kind_by_id(kind).ok_or_else(|| format!("Listenart „{kind}“ gibt es nicht."))?;
        if k.how != "objekt" || !k.can_create {
            return Err(match k.id {
                "schrank" => "Die Schaltschrank-Ansicht legt „Schaltschrank-Ansicht anlegen“ an (braucht Ort und Gehäuse), nicht ein Listenblatt.".to_string(),
                _ => format!("„{}“ ist kein Listenobjekt; Tabellenblätter schreibt list_write.", k.title),
            });
        }
        if self.doc.session.is_none() {
            // a kloxy schematic has no list objects: the list becomes table sheets with the rows of its definition
            self.doc.proposal.project_guard()?;
            let spec = self.doc.table_data(k.id)?.table_spec();
            // the form the company gives this kind of sheet
            let form = self.doc.form_for(SheetType::of(kxmodel::SheetKind::List, Some(k.id))).ok_or("Kein Formular gefunden (Ordner „Formulare“ neben den Symbolen).")?;
            let done = self.write_table_on(k.id, &spec, &form, None)?;
            return Ok(SheetOut { message: done.message, page: done.pages.first().copied().unwrap_or(0), changed: done.changed, info: done.info });
        }
        if self.doc.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Listenblätter gibt es nur in einem Schema, nicht im Einzelblatt.".into());
        }
        self.doc.proposal.project_guard()?;
        let (src, tpl_title) = match template {
            Some(t) => {
                let (n, tt) = li::template_page(t, k.family).ok_or_else(|| format!("{} enthält kein Blatt mit einer {}.", t.display(), k.title))?;
                (SheetSource::Page(t.to_path_buf(), n), tt)
            }
            None => match self.doc.list_templates(k.family).into_iter().next() {
                Some(t) => {
                    // read the template again: it may have changed between finding and opening
                    let (n, tt) = li::template_page(&t, k.family).ok_or_else(|| format!("{} enthält kein Blatt mit einer {} mehr.", t.display(), k.title))?;
                    (SheetSource::Page(t, n), tt)
                }
                None => (SheetSource::Own(self.doc.form_for(SheetType::of(kxmodel::SheetKind::List, Some(k.id))).ok_or("Kein Formular gefunden.")?), k.title.to_string()),
            },
        };
        let taken = self.doc.list_overview().taken(k.id);
        let num = num.unwrap_or_else(|| self.doc.next_page_num());
        let title = title.map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).unwrap_or(tpl_title);
        self.doc.checkpoint();
        let s = self.doc.session.as_mut().expect("project open: checked above");
        match li::add_sheet(s, k.family, num, &title, &src, taken) {
            Ok(()) => {
                self.doc.touch_all();
                self.view.clear_selection();
                let first = if taken > 0 { format!(", beginnt bei Eintrag {}", taken + 1) } else { String::new() };
                Ok(SheetOut { message: format!("{} als Blatt {num} angelegt{first}.", k.title), page: num, changed: self.doc.page_nums(), info: self.info() })
            }
            Err(e) => {
                self.rollback();
                Err(format!("Nicht möglich: {e}"))
            }
        }
    }
}

impl Document {
    /// What the title block of the sheets of a list shows when they are written into this project now.
    fn pdf_sheets(&mut self) -> li::PdfSheets {
        let nums = self.page_nums();
        let (plant, place) = nums.last().map(|n| self.plant_and_place(*n)).unwrap_or_default();
        let (project, logo) = match (&self.kloxy, self.session.as_mut()) {
            (Some(k), None) => (k.project_texts().clone(), k.logo().and_then(kxadapter::ewf::logo_of)),
            (_, Some(s)) => (s.project_header(), s.logo()),
            _ => Default::default(),
        };
        li::PdfSheets { first: self.next_page_num(), book: nums, plant, place, project, day: kxmodel::form::today(), logo }
    }

    /// Writes a list as CSV (semicolon, UTF-8 with BOM, for Excel). Returns the number of data rows.
    pub fn list_export_csv(&mut self, kind: &str, to: &Path) -> Result<usize, String> {
        li::write_csv(&self.table_data(kind)?, to)
    }

    /// A list or evaluation as a table (tab «Listen», CSV, Excel): the kinds of lists, the evaluations without a list
    /// sheet (cores, connections, data points) and the lists of the company and the project, each by the definition the
    /// project sees.
    pub fn table_data(&mut self, kind: &str) -> Result<ListData, String> {
        if let Some(own) = self.own_list_data(kind.trim()) {
            return own;
        }
        if kind_by_id(kind).is_some() {
            self.list_data(kind)
        } else {
            self.eval_data(kind.trim(), &ArtSources::default())
        }
    }

    /// The table of list `kind` and the key its sheets are kept under: the table kinds by their key, other lists by
    /// their id. The kinds that are list objects have none.
    pub fn list_sheet_spec(&mut self, kind: &str) -> Result<(String, TableSpec), String> {
        let id = kind.trim();
        if let Some(k) = kind_by_id(id) {
            if k.how == "objekt" {
                return Err(format!("„{}“ ist ein Listenobjekt; Tabellenblätter schreibt list_write.", k.title));
            }
            if !k.table_key.is_empty() {
                return Ok((k.table_key.to_string(), self.list_table_spec(k.id)?));
            }
        }
        let d = self.table_data(id)?;
        if d.rows.is_empty() {
            return Err(format!("Die Liste „{}“ hat keine Zeilen.", d.title));
        }
        Ok((d.kind.clone(), d.table_spec()))
    }

    /// Writes a list as a PDF on the form `form` (the company form by default): the sheets a table sheet would have, rows
    /// and page breaks as the definition says. Returns the number of rows.
    pub fn list_export_pdf(&mut self, kind: &str, to: &Path, form: Option<&Path>) -> Result<usize, String> {
        let (pages, rows) = self.list_pdf_pages(kind, form)?;
        std::fs::write(to, kxewf::pdf::to_pdf(&pages)).map_err(|e| format!("{}: {e}", to.display()))?;
        Ok(rows)
    }

    /// The pages of the PDF of a list and the number of its rows: what [`Workspace::list_write`] would write, with the
    /// title block it would show.
    pub fn list_pdf_pages(&mut self, kind: &str, form: Option<&Path>) -> Result<(Vec<kxewf::pdf::PdfPage>, usize), String> {
        // the table the sheets get; a list object has no table sheets, its data is laid out the same way
        let spec = match self.list_sheet_spec(kind) {
            Ok((_, spec)) => spec,
            Err(_) => self.table_data(kind)?.table_spec(),
        };
        let form =
            form.map(Path::to_path_buf).or_else(|| self.form_for(SheetType::of(kxmodel::SheetKind::List, Some(kind)))).ok_or("Kein Formular gefunden (Ordner „Formulare“ neben den Symbolen).")?;
        let bytes = std::fs::read(&form).map_err(|e| format!("Das Formular {} lässt sich nicht lesen: {e}", form.display()))?;
        let area = kxsdk::standard::forms::FormExtras::load(&form)?.area_for(kind);
        Ok((li::table_pages(&spec, &bytes, &self.pdf_sheets(), area)?, spec.rows.len()))
    }

    /// Table for a table sheet: `geraete`, `eingabe` or `bauteile`.
    pub fn list_table_spec(&mut self, kind: &str) -> Result<TableSpec, String> {
        let k = kind_by_id(kind).ok_or_else(|| format!("Listenart „{kind}“ gibt es nicht."))?;
        match k.id {
            "geraete" => {
                let d = self.list_data("geraete")?;
                Ok(li::device_spec(&d, self.kp.as_ref()))
            }
            "eingabe" => li::io_spec(self.list_data("eingabe")?),
            "bauteile" => self.parts_table_spec(&ArtSources::default()),
            _ => Err(format!("„{}“ ist kein Tabellenblatt, das der Kern selbst füllt (Zeilen mit list_write_table übergeben).", k.title)),
        }
    }

    /// Data of a list: `geraete`, `stueck`, `klemmen`, `kabel`, `anlagen`, `eingabe` (I/O list), `bauteile`.
    pub fn list_data(&mut self, kind: &str) -> Result<ListData, String> {
        if kind_by_id(kind).is_some_and(|k| k.id == "eingabe") && self.has_project() {
            // the I/O list of this state is cached
            let points: Vec<IoEntry> = self.io_rows().iter().map(io_entry).collect();
            return Ok(li::io_data(self.kp.as_ref(), &points));
        }
        let Some(s) = self.session.as_mut() else {
            kind_by_id(kind).ok_or_else(|| format!("Listenart „{kind}“ gibt es nicht."))?;
            return self.model_data(li::data_def(kind)?, &default_paths());
        };
        li::data(s, self.kp.as_ref(), kind, &default_paths())
    }

    /// All list sheets of the schema and whether their rows suffice.
    pub fn list_overview(&self) -> ListOverview {
        match (&self.session, &self.kloxy) {
            (Some(s), _) => li::overview(s, self.kp.as_ref()),
            (None, Some(_)) => self.table_overview(),
            _ => ListOverview { sheets: vec![], stats: vec![] },
        }
    }

    /// The list sheets of a kloxy project: every table sheet by the list it was written for.
    fn table_overview(&self) -> ListOverview {
        let (Some(k), Some(book)) = (self.kloxy.as_ref(), self.book()) else { return ListOverview { sheets: vec![], stats: vec![] } };
        let titles: std::collections::HashMap<i64, String> = book.sheets().into_iter().map(|s| (s.number, s.title)).collect();
        let kinds = li::list_kinds();
        let mut sheets = Vec::new();
        for key in k.folder.data.project.tables.keys() {
            let kind = kinds.iter().find(|x| x.table_key == key || x.id == key);
            for id in k.table_sheets(key) {
                let Some(page) = self.page_nums().into_iter().find(|n| self.sheet_id(*n) == Some(id)) else { continue };
                sheets.push(li::ListSheet {
                    page,
                    title: titles.get(&page).cloned().unwrap_or_default(),
                    kind: kind.map(|x| x.id.to_string()).unwrap_or_else(|| key.clone()),
                    kind_title: kind.map(|x| x.title.to_string()).unwrap_or_else(|| key.clone()),
                    how: "tabelle",
                    lists: vec![],
                });
            }
        }
        sheets.sort_by_key(|s| s.page);
        ListOverview { sheets, stats: vec![] }
    }

    /// Possible templates for a list sheet of the family (see `kxdocs::lists::templates`).
    pub fn list_templates(&self, family: &str) -> Vec<PathBuf> {
        li::templates(self.path.as_deref(), &crate::docs::projdata::company_dir(), family)
    }

    /// Rebuilds the rows of all list objects (bill of materials, terminal plan, cable list follow the project) and tells
    /// whether the rows suffice. If nothing changes, no undo step stays.
    pub fn list_rebuild(&mut self) -> Result<(usize, ListOverview), String> {
        if self.kloxy.is_some() {
            return Err("Die Listenblätter eines KXS-Schemas folgen dem Projekt nicht von selbst: die Liste noch einmal auf ein Blatt schreiben ersetzt das Blatt.".into());
        }
        if self.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Listen gibt es nur in einem Schema, nicht im Einzelblatt.".into());
        }
        self.proposal.guard()?;
        self.checkpoint();
        match self.session.as_mut().expect("project open: checked above").refresh_lists() {
            Ok(0) => {
                self.drop_checkpoint();
                Ok((0, self.list_overview()))
            }
            Ok(n) => {
                self.touch_all();
                Ok((n, self.list_overview()))
            }
            Err(e) => {
                self.rollback();
                Err(format!("Listen konnten nicht aufgebaut werden: {e}"))
            }
        }
    }
}

fn io_entry(r: &kxplant::lists::IoRow) -> IoEntry {
    IoEntry {
        anl: r.anl.clone(),
        aggregate: r.aggregate.clone(),
        code: r.code.clone(),
        function: r.function.to_string(),
        device: r.device.clone(),
        channel: r.channel.to_string(),
        controller: r.controller.clone(),
        page: r.page,
    }
}
