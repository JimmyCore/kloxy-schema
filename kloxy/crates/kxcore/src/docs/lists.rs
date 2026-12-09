//! Lists in the workspace: list sheets as undo steps (table sheets, list sheets, rebuilding the rows) and the command
//! `lists`. What the lists contain is `kxdocs::lists`.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::docs::articles::{default_paths, ArtSources};
use crate::docs::projdata::sidecar_save;
pub use crate::docs::revisions::revision;
use crate::out::{all_pages, out};
use crate::workspace::{Document, Workspace};
use kxdocs::lists::{self as li, kind_by_id, IoEntry, ListData, ListOverview, SheetSource};
use kxewf::session::tables::TableSpec;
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
    /// One undo step; the sheet numbers go into the sidecar.
    pub fn list_write_table(&mut self, key: &str, spec: &TableSpec) -> Result<TableOut, String> {
        if self.doc.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Listenblätter gibt es nur in Projekten (.ewf).".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let form = self.default_form().ok_or("Kein Formular gefunden (Ordner „Formulare“ neben den Symbolen).")?;
        let existing = self.doc.kp.as_ref().and_then(|k| k.table_pages.get(key).cloned()).unwrap_or_default();
        let first = self.doc.next_page_num();
        // without a plant model one is made from the defaults now, BEFORE the step records its state: otherwise the step
        // would record empty sheet kinds/plants/tag profiles, and undo would empty the new model's defaults
        let kp_was_none = self.doc.kp.is_none();
        let sidecar_file = self.doc.path.as_ref().map(|p| kxsdk::project::sidecar::sidecar_path(p));
        let sidecar_existed = sidecar_file.as_ref().map(|p| p.exists()).unwrap_or(false);
        if kp_was_none {
            crate::docs::projdata::ensure_kp(self);
        }
        self.doc.checkpoint();
        // the sheet numbers of the list sheets (`table_pages`) belong to the step
        self.doc.mark_side();
        match self.doc.session.as_mut().expect("project open: checked above").write_table_pages(first, &existing, spec, &form) {
            Ok(pages) => {
                self.doc.touch_all();
                if let Some(kp) = self.doc.kp.as_mut() {
                    kp.table_pages.insert(key.to_string(), pages.clone());
                }
                // the sheets are written: if only the project file fails, that is a warning, not a failure
                // (the step stays, undo takes back sheets and entry together)
                let warn = match sidecar_save(self) {
                    Ok(()) => String::new(),
                    Err(e) => format!(" Warnung: {e}. Die Blätter sind geschrieben, die Blattnummern fehlen noch in der Projektdatei – erneut ausführen schreibt sie nach."),
                };
                let list = pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
                let message = format!("{} auf Blatt {list} geschrieben ({} Zeilen). Erneut ausführen ersetzt das Blatt.{warn}", spec.title, spec.rows.len());
                Ok(TableOut { message, rows: spec.rows.len(), changed: all_pages(self), pages, info: self.info() })
            }
            Err(e) => {
                self.rollback();
                // remove the plant model made only for this attempt (with the file the rollback wrote)
                if kp_was_none {
                    self.doc.kp = None;
                    if !sidecar_existed {
                        if let Some(p) = &sidecar_file {
                            let _ = std::fs::remove_file(p);
                        }
                    }
                }
                Err(format!("Blatt konnte nicht geschrieben werden: {e}"))
            }
        }
    }

    /// Writes the device list or I/O list as a table sheet (`geraete`, `eingabe`).
    pub fn list_write(&mut self, kind: &str) -> Result<TableOut, String> {
        let k = kind_by_id(kind).ok_or_else(|| format!("Listenart „{kind}“ gibt es nicht."))?;
        let spec = self.doc.list_table_spec(k.id)?;
        self.list_write_table(k.table_key, &spec)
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
        if self.doc.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Listenblätter gibt es nur in Projekten (.ewf).".into());
        }
        if self.project_work_waits() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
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
                None => (SheetSource::Own(self.default_form().ok_or("Kein Formular gefunden.")?), k.title.to_string()),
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
                Ok(SheetOut { message: format!("{} als Blatt {num} angelegt{first}.", k.title), page: num, changed: all_pages(self), info: self.info() })
            }
            Err(e) => {
                self.rollback();
                Err(format!("Nicht möglich: {e}"))
            }
        }
    }

    /// Rebuilds the rows of all list objects (bill of materials, terminal plan, cable list follow the project) and tells
    /// whether the rows suffice. If nothing changes, no undo step stays.
    pub fn list_rebuild(&mut self) -> Result<(usize, ListOverview), String> {
        if self.doc.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
            return Err("Listen gibt es nur in Projekten (.ewf).".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        self.doc.checkpoint();
        match self.doc.session.as_mut().expect("project open: checked above").refresh_lists() {
            Ok(0) => {
                self.doc.drop_checkpoint();
                Ok((0, self.doc.list_overview()))
            }
            Ok(n) => {
                self.doc.touch_all();
                Ok((n, self.doc.list_overview()))
            }
            Err(e) => {
                self.rollback();
                Err(format!("Listen konnten nicht aufgebaut werden: {e}"))
            }
        }
    }
}

impl Document {
    /// Writes a list as CSV (semicolon, UTF-8 with BOM, for Excel). Returns the number of data rows.
    pub fn list_export_csv(&mut self, kind: &str, to: &Path) -> Result<usize, String> {
        li::write_csv(&self.table_data(kind)?, to)
    }

    /// A list or evaluation as a table (tab «Listen», CSV, Excel): the kinds of lists, and the evaluations without a list
    /// sheet (cores, connections, data points).
    pub fn table_data(&mut self, kind: &str) -> Result<ListData, String> {
        if kind_by_id(kind).is_some() {
            self.list_data(kind)
        } else {
            self.eval_data(kind.trim(), &ArtSources::default())
        }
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
        if kind_by_id(kind).is_some_and(|k| k.id == "eingabe") && self.session.as_ref().is_some_and(|s| s.project().is_some()) {
            // the I/O list of this state is cached
            let points: Vec<IoEntry> = self.io_rows().iter().map(io_entry).collect();
            return Ok(li::io_data(self.kp.as_ref(), &points));
        }
        let Some(s) = self.session.as_mut() else {
            kind_by_id(kind).ok_or_else(|| format!("Listenart „{kind}“ gibt es nicht."))?;
            return Err(li::NOT_A_PROJECT.into());
        };
        li::data(s, self.kp.as_ref(), kind, &default_paths())
    }

    /// All list sheets of the schema and whether their rows suffice.
    pub fn list_overview(&self) -> ListOverview {
        match self.session.as_ref() {
            Some(s) => li::overview(s, self.kp.as_ref()),
            None => ListOverview { sheets: vec![], stats: vec![] },
        }
    }

    /// Possible templates for a list sheet of the family (see `kxdocs::lists::templates`).
    pub fn list_templates(&self, family: &str) -> Vec<PathBuf> {
        li::templates(self.path.as_deref(), &crate::docs::projdata::company_dir(), family)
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

/// Lists as a command (command line, AI). `arg`: without argument the list sheets and whether the rows suffice;
/// `aufbauen` (rebuild the rows of the list objects); `ergänzen` (add list sheets until the rows suffice); `neu=<kind>` (add a list sheet: `inhalt`, `stueck`, `klemmen`,
/// `kabel`; with `blatt=<no>;titel=<text>;vorlage=<project>`); `schreiben=<kind>` (table sheet `geraete` or
/// `eingabe`); `csv=<kind>;ziel=<file>` (list as CSV).
pub fn lists(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.doc.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    // calls of the AI: template and CSV target only in the allowed folders
    if crate::docs::projdata::ai_origin() {
        for (k, p) in &args {
            if ["vorlage", "template", "ziel", "datei"].contains(&k.as_str()) && !p.trim().is_empty() {
                if let Err(e) = crate::docs::projdata::path_allowed(w, Path::new(p.trim())) {
                    return out(w, false, e, vec![]);
                }
            }
        }
    }
    let bare = args.iter().find(|(k, _)| k.is_empty()).map(|(_, v)| v.to_lowercase()).unwrap_or_default();
    if let Some(kind) = get(&args, &["neu", "anlegen"]) {
        let num = match get(&args, &["blatt", "nr", "num"]).map(|v| v.parse::<i64>()) {
            Some(Ok(n)) => Some(n),
            Some(Err(_)) => return out(w, false, "Blatt: eine Zahl.", vec![]),
            None => None,
        };
        let tpl = get(&args, &["vorlage", "template"]).map(PathBuf::from);
        let r = w.list_add_sheet(kind, num, get(&args, &["titel", "title"]), tpl.as_deref());
        return match r {
            Ok(o) => out(w, true, o.message, o.changed),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    if let Some(kind) = get(&args, &["schreiben", "tabelle"]) {
        return match w.list_write(kind) {
            Ok(o) => out(w, true, o.message, o.changed),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    if let Some(kind) = get(&args, &["csv"]) {
        let Some(to) = get(&args, &["ziel", "datei"]) else { return out(w, false, "Für die CSV fehlt „ziel=<Datei>“.", vec![]) };
        return match w.doc.list_export_csv(kind, Path::new(to)) {
            Ok(n) => out(w, true, format!("{n} Zeilen → {to}"), vec![]),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    if bare == "ergänzen" || bare == "ergaenzen" {
        return match w.list_fill(None) {
            Ok(o) => out(w, true, o.message, o.changed),
            Err(e) => out(w, false, e, vec![]),
        };
    }
    if bare == "aufbauen" || bare == "neuaufbau" {
        return match w.list_rebuild() {
            Ok((0, ov)) => out(w, true, format!("Listen sind schon aktuell.{}", ov.overflow_note()), vec![]),
            Ok((n, ov)) => {
                let ch = all_pages(w);
                out(w, true, format!("{n} Listen neu aufgebaut.{}", ov.overflow_note()), ch)
            }
            Err(e) => out(w, false, e, vec![]),
        };
    }
    let ov = w.doc.list_overview();
    if ov.sheets.is_empty() {
        return out(w, true, "Keine Listenblätter im Projekt.", vec![]);
    }
    let sheets: Vec<String> = ov.sheets.iter().map(|s| format!("{} (Blatt {})", s.kind_title, s.page)).collect();
    out(w, true, format!("Listenblätter: {}.{}", sheets.join(", "), ov.overflow_note()), vec![])
}
