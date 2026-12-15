//! Workspace side of revisions: the guard, undo steps, saving and the answer to the UI around
//! `kxdocs::revisions`, and the `revision` command. Releasing is in `revrelease.rs`. They work on an EWF project and on
//! a kloxy schematic alike.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxdocs::revisions::{self as rev, open_index, ChangeRec, RevEdit, RevInfo, RevOut, RevSettings, RevisionFolder, Store, NOT_A_PROJECT};
use kxmodel::edit::{EditError, Looks, Schematic};
use kxmodel::form::SheetType;
use std::path::PathBuf;

impl Workspace {
    /// First revision: today's state becomes the base state. Saves the schema first (the state is taken from disk).
    pub fn rev_start(&mut self) -> Result<RevOut, String> {
        let f = self.doc.rev_guard()?;
        if f.read()?.is_some() {
            return Err("Die Revisionsverwaltung läuft schon.".into());
        }
        self.save()?;
        f.start_with(&self.doc.rev_project_dir()?, crate::base::settings::revision_defaults())?;
        Ok(self.doc.rev_out("Revisionsverwaltung gestartet: der aktuelle Stand ist der Ausgangsstand.", vec![]))
    }
}

impl Document {
    /// The revision folder, once a revision command may run: a schema is open, no AI proposal waits, it is a project.
    pub(crate) fn rev_guard(&self) -> Result<RevisionFolder, String> {
        if !self.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        self.proposal.guard()?;
        self.rev_required()
    }

    pub(crate) fn rev_out(&self, message: impl Into<String>, changed: Vec<i64>) -> RevOut {
        RevOut { message: message.into(), changed, info: self.revisions() }
    }

    /// Records the changes of the open revision in `st` again (compares the open schema with the last released state).
    pub(crate) fn rev_refresh_in(&mut self, st: &mut Store) -> Result<usize, String> {
        let f = self.rev_required()?;
        match (self.session.as_mut(), self.kloxy.as_ref()) {
            (Some(s), _) => f.refresh_in(s, st),
            (None, Some(k)) => f.refresh_in_kloxy(k, st, &|dir| kxadapter::ewf::open_kxs(dir, Some(self.book.lookup()))),
            (None, None) => Err("Kein Schema geöffnet.".into()),
        }
    }

    /// The revision folder, or the answer that revisions need a project.
    pub(crate) fn rev_required(&self) -> Result<RevisionFolder, String> {
        self.rev_folder().ok_or_else(|| NOT_A_PROJECT.to_string())
    }

    /// Folder `<name>.kx` beside the schema (projects only).
    pub(crate) fn rev_dir(&self) -> Option<PathBuf> {
        self.rev_folder().map(|f| f.dir().to_path_buf())
    }

    /// State of the revisions (reads `revisions.json`); a store that cannot be read shows as not started.
    pub fn revisions(&self) -> RevInfo {
        let mut info = self.rev_folder().map(|f| f.info()).unwrap_or_else(RevInfo::unavailable);
        // before revisions start, the settings show what they will start with
        if !info.tracking {
            info.settings = crate::base::settings::revision_defaults();
        }
        info
    }

    /// Entries of one revision (list "Änderungen").
    pub fn rev_entries(&self, id: &str) -> Vec<ChangeRec> {
        self.rev_folder().map(|f| f.entries(id)).unwrap_or_default()
    }

    /// The revision folder of the open project or kloxy schematic; `None` without a schema or for a single sheet.
    pub(crate) fn rev_folder(&self) -> Option<RevisionFolder> {
        let path = self.path.as_ref()?;
        match (&self.session, &self.kloxy) {
            (Some(s), _) => {
                s.project()?;
                RevisionFolder::beside(path)
            }
            (None, Some(_)) => RevisionFolder::beside(path).map(RevisionFolder::kloxy),
            (None, None) => None,
        }
    }

    /// Folder of the project's files on disk.
    pub(crate) fn rev_project_dir(&self) -> Result<PathBuf, String> {
        match (&self.session, &self.kloxy) {
            (Some(s), _) => s.project().map(|p| p.dir.clone()),
            (None, Some(_)) => self.path.clone(),
            (None, None) => None,
        }
        .ok_or_else(|| NOT_A_PROJECT.to_string())
    }

    /// The form a new sheet of type `sheet` takes, read from its file.
    pub fn form_def_for(&self, sheet: SheetType) -> Result<std::sync::Arc<kxmodel::edit::FormDef>, String> {
        let path = self.form_for(sheet).ok_or(rev::NO_FORM)?;
        kxplant::structure::read_form(&path)
    }

    /// The form a new sheet of type `sheet` takes: the one the company standard gives the type, else
    /// [`Document::default_form`].
    pub fn form_for(&self, sheet: SheetType) -> Option<PathBuf> {
        self.assigned_forms().into_iter().find(|(t, _)| *t == sheet).map(|(_, f)| f).or_else(|| self.default_form())
    }

    /// The forms the company standard gives types of sheets, those whose file is there.
    pub fn assigned_forms(&self) -> Vec<(SheetType, PathBuf)> {
        crate::base::settings::assigned_forms(self)
    }

    /// The form for new sheets: the company's form, else the first `.ewp` of the forms.
    pub fn default_form(&self) -> Option<PathBuf> {
        if let Some(f) = Some(crate::base::settings::SHEETS_FORM.value()).filter(|f| f.exists()) {
            return Some(f);
        }
        crate::plant::pages::forms()
            .into_iter()
            .map(|f| PathBuf::from(f.path))
            .find(|p| p.extension().map(|e| e.eq_ignore_ascii_case("ewp")).unwrap_or(false))
            // without a forms folder (e.g. without base symbols) the own form in the company folder
            .or_else(|| kxsdk::standard::forms::ensure_default(&crate::docs::projdata::company_dir().join("Formulare")).ok())
    }

    /// Begins a new revision with text (shown on the change sheet and in the title block), date (default today,
    /// `YYYY-MM-DD`) and name (default from the settings). From now on changes are recorded.
    pub fn rev_new(&mut self, title: &str, date: Option<&str>, author: Option<&str>) -> Result<RevOut, String> {
        let index = self.rev_guard()?.begin(title, date, author)?;
        Ok(self.rev_out(format!("Revision {index} gestartet. Änderungen werden ab jetzt erfasst."), vec![]))
    }

    /// Next stage of the open revision (In Arbeit → Zur Prüfung …). The last stage releases: `rev_release`.
    pub fn rev_advance(&mut self) -> Result<RevOut, String> {
        let (index, status) = self.rev_guard()?.advance()?;
        Ok(self.rev_out(format!("Revision {index}: {status}."), vec![]))
    }

    /// Saves the revision settings (procedure, stages, change sheet, title block, clouds, name).
    pub fn rev_settings_set(&mut self, settings: RevSettings) -> Result<RevOut, String> {
        self.rev_guard()?.set_settings(settings)?;
        Ok(self.rev_out("Einstellungen der Revisionen gespeichert.", vec![]))
    }

    /// Updates the change list of the open revision.
    pub fn rev_refresh(&mut self) -> Result<RevOut, String> {
        let f = self.rev_guard()?;
        let mut st = f.store()?;
        let n = self.rev_refresh_in(&mut st)?;
        f.write(&st)?;
        Ok(self.rev_out(format!("{n} Änderungen erfasst."), vec![]))
    }

    /// Opens the last released revision again.
    pub fn rev_reopen(&mut self) -> Result<RevOut, String> {
        let index = self.rev_guard()?.reopen()?;
        Ok(self.rev_out(format!("Revision {index} wieder geöffnet: weiterarbeiten, dann erneut freigeben."), vec![]))
    }

    /// Adds a change by hand (sheet 0 = general), optionally with an area on the sheet.
    pub fn rev_add_manual(&mut self, page: i64, text: &str, bbox: Option<[f64; 4]>) -> Result<RevOut, String> {
        let f = self.rev_guard()?;
        let pages = self.page_nums();
        f.add_manual_if(|n| pages.contains(&n), page, text, bbox)?;
        Ok(self.rev_out(format!("Änderung eingetragen{}.", if page > 0 { format!(" (Blatt {page})") } else { String::new() }), vec![]))
    }

    /// Changes a revision (text, date, name, entries), also a released one. With a change sheet, it is written again
    /// together with the title block rows (one undo step).
    pub fn rev_edit(&mut self, id: &str, edit: RevEdit) -> Result<RevOut, String> {
        let f = self.rev_guard()?;
        let mut st = f.store()?;
        rev::apply_edit(&mut st, id, edit)?;
        // first the schema in memory, then the store once: a failure in between leaves both as they were
        let form = if st.settings.sheet_enabled && st.settings.sheet_page.is_some() { Some(self.form_def_for(SheetType::Revisions)?) } else { None };
        if self.session.is_some() {
            self.checkpoint();
        }
        let touched = if let Some(s) = self.session.as_mut() {
            match rewrite_marks(s, &mut st, form.as_ref()).and_then(|t| f.write(&st).map(|_| t)) {
                Ok(t) => t,
                Err(e) => {
                    self.rollback();
                    return Err(e);
                }
            }
        } else {
            let mark = self.kloxy_mark();
            let first = self.page_nums().first().copied().unwrap_or(0);
            let done = self.edit_kloxy(first, false, |k| rewrite_marks(k, &mut st, form.as_ref()).map_err(EditError::Refused)).map_err(|e| e.to_string()).and_then(|e| f.write(&st).map(|_| e.value));
            match done {
                Ok(t) => t,
                Err(e) => {
                    if self.kloxy_mark() != mark {
                        self.rollback_kloxy();
                    }
                    return Err(e);
                }
            }
        };
        if touched {
            self.touch_all();
        } else if self.session.is_some() {
            self.drop_checkpoint();
        }
        let ch = if touched { self.page_nums() } else { vec![] };
        Ok(self.rev_out("Revision geändert, Änderungsblatt und Schriftfeld erneuert.", ch))
    }

    /// Title block: writes the changes of each sheet into its rows "Änderung / Datum / Visum" (all released revisions,
    /// with `include_open` also the open one with what it recorded so far). One undo step.
    pub fn rev_write_fields(&mut self, include_open: bool) -> Result<RevOut, String> {
        let f = self.rev_guard()?;
        let mut st = f.store()?;
        if include_open && open_index(&st).is_some() {
            self.rev_refresh_in(&mut st)?;
            f.write(&st)?;
        }
        let cur = if include_open { open_index(&st).map(|i| st.revisions[i].clone()) } else { None };
        let first = self.page_nums().first().copied().unwrap_or(0);
        // the number of sheets written; a sheet that already shows its rows counts too, as on every store
        if self.session.is_some() {
            self.checkpoint();
        }
        let n = if let Some(s) = self.session.as_mut() {
            match rev::write_title_blocks_forced(s, &st, cur.as_ref()) {
                Ok(n) => (n, s.is_dirty()),
                Err(e) => {
                    self.rollback();
                    return Err(e);
                }
            }
        } else {
            let done = self.edit_kloxy(first, false, |k| rev::write_title_blocks_forced(k, &st, cur.as_ref()).map_err(EditError::Refused));
            match done {
                Ok(e) => (e.value, e.changed > 0),
                Err(e) => return Err(e.to_string()),
            }
        };
        match n {
            (0, _) => {
                if self.session.is_some() {
                    self.drop_checkpoint();
                }
                Ok(self.rev_out("Schriftfeld: nichts einzutragen (keine Änderungen oder das Formular hat keine Änderungstabelle).", vec![]))
            }
            (n, _) => {
                self.touch_all();
                let ch = self.page_nums();
                Ok(self.rev_out(format!("Schriftfeld: Änderungen auf {n} Blättern eingetragen."), ch))
            }
        }
    }
}

/// Writes the change sheet (when there is a form for it) and the change rows of the title block again; whether the
/// schematic was touched.
fn rewrite_marks<S: Schematic + Looks + ?Sized>(s: &mut S, st: &mut Store, form: Option<&std::sync::Arc<kxmodel::edit::FormDef>>) -> Result<bool, String> {
    let mut touched = false;
    if let Some(form) = form {
        rev::regen_sheet(s, st, None, form)?;
        touched = true;
    }
    if rev::write_title_blocks(s, st, None)? > 0 {
        touched = true;
    }
    Ok(touched)
}

fn rev_result(w: &Workspace, r: Result<RevOut, String>) -> CommandOut {
    match r {
        Ok(o) => out(w, true, o.message, o.changed),
        Err(e) => out(w, false, e, vec![]),
    }
}

/// Revisions as a command (command line, AI; no ribbon command). `arg`: `aktion` (or the first part without `=`):
/// without an action the list as a message; `wiederherstellen` (take back an interrupted release); `start` (begin
/// the management); `neu` with `text=…;datum=JJJJ-MM-TT;name=…` (starts the management when needed);
/// `aktualisieren`; `weiter` (next stage); `freigeben`; `öffnen` (reopen the last one); `schriftfeld` (changes into
/// the title block, `offen=ja` with the open revision); `manuell` with `blatt=12;text=…`; `ändern` with
/// `id=r002;text=…;datum=…;name=…`.
pub fn revision(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).map(str::to_lowercase).or_else(|| args.iter().find(|(k, _)| k.is_empty()).map(|(_, v)| v.to_lowercase())).unwrap_or_default();
    let text = get(&args, &["text", "titel", "beschreibung"]).unwrap_or("");
    let date = get(&args, &["datum", "date"]);
    let name = get(&args, &["name", "bearbeiter", "autor"]);
    match action.as_str() {
        "" | "lesen" | "liste" => {
            let i = w.doc.revisions();
            if !i.available {
                return out(w, false, "Revisionen gibt es nur in einem Schema, nicht im Einzelblatt.", vec![]);
            }
            if !i.tracking {
                return out(w, true, "Revisionsverwaltung läuft noch nicht (Aktion „start“ oder „neu“).", vec![]);
            }
            let list: Vec<String> = i
                .revisions
                .iter()
                .rev()
                .take(6)
                .map(|r| {
                    format!(
                        "{} {} {}{}{}",
                        r.index,
                        r.date,
                        r.author,
                        if r.title.is_empty() { String::new() } else { format!(" „{}“", r.title) },
                        if r.frozen { String::new() } else { format!(" [{}, {} Änderungen]", r.status, r.changes) }
                    )
                })
                .collect();
            let hint = if i.interrupted { ". ACHTUNG: eine Freigabe wurde unterbrochen, Stand wiederherstellen mit „revision aktion=wiederherstellen“" } else { "" };
            out(w, true, format!("Revisionen (Stand {}): {}{hint}", if i.current_index.is_empty() { "-" } else { &i.current_index }, list.join("; ")), vec![])
        }
        "start" => {
            let r = w.rev_start();
            rev_result(w, r)
        }
        "neu" | "new" => {
            let started = w.doc.rev_folder().and_then(|f| f.read().ok().flatten()).is_none();
            if started {
                if let Err(e) = w.rev_start() {
                    return out(w, false, e, vec![]);
                }
            }
            let r = w.doc.rev_new(text, date, name);
            let mut o = rev_result(w, r);
            if started && o.ok {
                o.message = format!("Revisionsverwaltung gestartet (Schema gespeichert, Ausgangsstand gesichert). {}", o.message);
            }
            o
        }
        "aktualisieren" | "refresh" => {
            let r = w.doc.rev_refresh();
            rev_result(w, r)
        }
        "weiter" | "stufe" => {
            let r = w.doc.rev_advance();
            rev_result(w, r)
        }
        "freigeben" | "release" => {
            let r = w.rev_release();
            rev_result(w, r)
        }
        "wiederherstellen" | "recover" => {
            let r = w.rev_recover();
            rev_result(w, r)
        }
        "öffnen" | "oeffnen" | "reopen" => {
            let r = w.doc.rev_reopen();
            rev_result(w, r)
        }
        "schriftfeld" | "schriftfelder" => {
            let open = get(&args, &["offen", "mit_offener"]).map(|v| matches!(v.to_lowercase().as_str(), "ja" | "j" | "1" | "true")).unwrap_or(false);
            let r = w.doc.rev_write_fields(open);
            rev_result(w, r)
        }
        "manuell" | "eintrag" => {
            let page = match get(&args, &["blatt", "seite", "page"]).map(|b| b.parse::<i64>()) {
                Some(Ok(n)) => n,
                Some(Err(_)) => return out(w, false, "Blatt: eine Zahl.", vec![]),
                None => 0,
            };
            let r = w.doc.rev_add_manual(page, text, None);
            rev_result(w, r)
        }
        "ändern" | "aendern" | "edit" => {
            let id = match get(&args, &["id"]) {
                Some(i) => i.to_string(),
                None => match w.doc.rev_folder().and_then(|f| f.read().ok().flatten()).and_then(|s| s.revisions.last().map(|r| r.id.clone())) {
                    Some(i) => i,
                    None => return out(w, false, "Keine Revision.", vec![]),
                },
            };
            let edit = RevEdit { title: get(&args, &["text", "titel", "beschreibung"]).map(str::to_string), date: date.map(str::to_string), author: name.map(str::to_string), entries: None };
            let r = w.doc.rev_edit(&id, edit);
            rev_result(w, r)
        }
        other => out(w, false, format!("Unbekannte Revisions-Aktion „{other}“: start, neu, aktualisieren, weiter, freigeben, wiederherstellen, öffnen, schriftfeld, manuell, ändern."), vec![]),
    }
}
