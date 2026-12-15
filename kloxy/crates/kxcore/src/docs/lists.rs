//! Lists in the workspace: list sheets as undo steps (table sheets, list sheets, rebuilding the rows). What the lists contain is `kxdocs::lists`.

use crate::docs::articles::{default_paths, ArtSources};
use crate::docs::projdata::sidecar_changed;
pub use crate::docs::revisions::revision;
use crate::workspace::{Document, Workspace};
use kxdocs::lists::{self as li, kind_by_id, IoEntry, ListData, ListOverview, SheetSource};
use kxmodel::edit::Book;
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
    /// next free one), `title`: default that of the template. One undo step. A kloxy schematic has no list objects: the
    /// list becomes sheets with all its rows on the company form (a repeated call replaces them, `title` and `template`
    /// do not apply).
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
            if template.is_some() {
                return Err("In einem KXS-Schema gibt das Formular des Firmenstandards das Aussehen der Listenblätter vor, eine Vorlage lässt sich nicht wählen.".into());
            }
            if let Some(n) = num.filter(|n| self.doc.page_nums().contains(n) && !self.doc.table_pages(k.id).contains(n)) {
                return Err(format!("Blatt {n} gibt es schon."));
            }
            let spec = self.doc.table_data(k.id)?.table_spec();
            // the form the company gives this kind of sheet
            let form = self.doc.form_for(SheetType::of(kxmodel::SheetKind::List, Some(k.id))).ok_or("Kein Formular gefunden (Ordner „Formulare“ neben den Symbolen).")?;
            let done = self.write_table_on(k.id, &spec, &form, num)?;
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

    /// The list sheets of a kloxy project: its list objects and cabinet views, and every table sheet by the list it was
    /// written for. How many entries a family needs is known for the contents only: the other lists are written as
    /// table sheets that take as many rows as they need.
    fn table_overview(&self) -> ListOverview {
        let sheets = self.page_nums().into_iter().filter_map(|n| Some((n, self.book()?.head(self.sheet_id(n)?)?.title, self.model(n)?))).collect();
        let tables = self.all_table_pages();
        let pages = self.page_nums().len();
        li::overview_of(&li::OverviewSource { sheets, tables: &tables, needed: &|family| (family == "Pge").then_some(pages) })
    }

    /// Possible templates for a list sheet of the family (see `kxdocs::lists::templates`). A KXS schema takes the look of
    /// its list sheets from the form its company standard gives them: it has no templates to choose from.
    pub fn list_templates(&self, family: &str) -> Vec<PathBuf> {
        if self.kloxy.is_some() {
            return Vec::new();
        }
        li::templates(self.path.as_deref(), &crate::docs::projdata::company_dir(), family)
    }

    /// Rebuilds the rows of all list objects (bill of materials, terminal plan, cable list follow the project) and tells
    /// whether the rows suffice. If nothing changes, no undo step stays.
    pub fn list_rebuild(&mut self) -> Result<(usize, ListOverview), String> {
        if self.kloxy.is_some() {
            return self.list_rebuild_kloxy();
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

/// A list that was written on table sheets, laid out again from the data it has now.
struct TableJob {
    key: String,
    spec: TableSpec,
    form: std::sync::Arc<kxmodel::edit::FormDef>,
    area: Option<kxmodel::form::layout::ListArea>,
}

impl Document {
    /// [`Document::list_rebuild`] on a kloxy schematic: its list sheets are table sheets, which show the rows of the
    /// moment they were written. Every list that has table sheets is laid out again from the data it has now, the ones
    /// whose sheets differ in one undo step; the number says how many lists changed.
    fn list_rebuild_kloxy(&mut self) -> Result<(usize, ListOverview), String> {
        if !self.has_project() {
            return Err("Listen gibt es nur in einem Schema, nicht im Einzelblatt.".into());
        }
        self.proposal.guard()?;
        let mut stale: Vec<TableJob> = Vec::new();
        for key in self.all_table_pages().into_keys() {
            let job = self.table_job(&key).map_err(|e| format!("Die Liste «{key}» liess sich nicht aufbauen: {e}"))?;
            if !self.table_is_current(&job) {
                stale.push(job);
            }
        }
        if stale.is_empty() {
            return Ok((0, self.list_overview()));
        }
        let done = self.edit_kloxy(0, false, |k| {
            for job in &stale {
                let first = Book::sheets(k).iter().map(|i| i.number).max().unwrap_or(0) + 1;
                let used = li::write_table_sheets(k, first, &k.table_sheets(&job.key), &job.spec, &job.form, job.area)?;
                k.set_table_sheets(&job.key, &used);
            }
            Ok(())
        });
        if let Err(e) = done {
            return Err(format!("Listen konnten nicht aufgebaut werden: {e}"));
        }
        self.touch_all();
        Ok((stale.len(), self.list_overview()))
    }

    /// The table, form and area the list kept under `key` is written with now.
    fn table_job(&mut self, key: &str) -> Result<TableJob, String> {
        let kind = li::list_kinds().into_iter().find(|k| k.table_key == key || k.id == key);
        let (spec, sheet_type) = match kind.as_ref().filter(|k| k.how == "objekt") {
            Some(k) => (self.table_data(k.id)?.table_spec(), SheetType::of(kxmodel::SheetKind::List, Some(k.id))),
            None => (self.list_sheet_spec(key)?.1, SheetType::List),
        };
        let path = self.form_for(sheet_type).ok_or("Kein Formular gefunden (Ordner „Formulare“ neben den Symbolen).")?;
        let form = kxplant::structure::read_form(&path)?;
        let area = kxsdk::standard::forms::FormExtras::load(&path)?.area_for(key);
        Ok(TableJob { key: key.to_string(), spec, form, area })
    }

    /// Do the sheets of the list show what writing it now would put there (title and texts of every sheet)?
    fn table_is_current(&self, job: &TableJob) -> bool {
        let Some(area) = job.area.or_else(|| self.table_sheets_area(&job.key)) else { return false };
        let pages = kxmodel::table::layout(&job.spec, &area);
        let sheets: Vec<i64> = self.table_pages(&job.key);
        if sheets.len() != pages.len() {
            return false;
        }
        sheets.iter().zip(&pages).all(|(num, page)| {
            let Some(m) = self.model(*num) else { return false };
            let title = self.book().and_then(|b| b.head(self.sheet_id(*num)?)).map(|h| h.title);
            let mut shown: Vec<&str> = m.texts.iter().map(|t| t.text.as_str()).chain(m.loose_texts.iter().map(|t| t.text.as_str())).collect();
            let mut want: Vec<&str> = page.texts.iter().map(|t| t.text.as_str()).collect();
            shown.sort_unstable();
            want.sort_unstable();
            title.as_deref() == Some(page.title.as_str()) && shown == want
        })
    }

    /// The list area of the first sheet of a list that has sheets already, when the form names none for it.
    fn table_sheets_area(&self, key: &str) -> Option<kxmodel::form::layout::ListArea> {
        let first = self.table_pages(key).first().copied()?;
        let id = self.sheet_id(first)?;
        self.book()?.form(id).and_then(|f| f.list_areas.first().copied())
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
