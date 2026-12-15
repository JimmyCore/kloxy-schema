//! Page management: new page, move a page (new number), remove, insert from another schematic,
//! new project. Every change is one undo step; if it fails, everything stays as it was.

use crate::base::symbols::library_paths;
use crate::workspace::Document;
use crate::workspace::{Workspace, WorkspaceInfo};
use kxewf::session::pages::{compact_pages, copy_targets, plant_pages_of, plants_of};
use kxewf::session::Session;
use kxmodel::edit::{EditError, SheetEdit};
use kxmodel::words::swap_words;
use kxmodel::PlantModel;
use kxplant::structure::{forms_in, FormInfo};
use kxsdk::sync::SyncStore;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// What drawing sheets on another form would do.
#[derive(Serialize)]
pub struct FormPreview {
    pub form: String,
    pub sheets: Vec<kxmodel::form::swap::SwapEffect>,
}

/// The sheet of a form file and its layout.
fn form_layout(def: &kxmodel::edit::FormDef) -> Result<(kxmodel::Sheet, kxmodel::form::layout::Form), String> {
    let bytes = def.body.ewf().ok_or_else(|| format!("Das Formular «{}» ist kein EWF-Formular.", def.name))?;
    let doc = kxewf::doc::Doc::parse(bytes).map_err(|e| format!("Das Formular «{}» ist nicht lesbar: {e}", def.name))?;
    let sheet = kxewf::model::sheet(&doc);
    let layout = kxmodel::form::layout::Form::of(&def.name, &sheet);
    Ok((sheet, layout))
}

/// Result of a page change: new page list and message.
#[derive(Serialize)]
pub struct PageOut {
    pub message: String,
    pub info: WorkspaceInfo,
}

impl Workspace {
    /// Runs `f` as one undo step. Error: state back, message.
    pub(crate) fn page_op(&mut self, ok_msg: String, f: impl FnOnce(&mut Session) -> std::io::Result<()>) -> Result<PageOut, String> {
        if self.doc.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        self.doc.proposal.guard()?;
        self.doc.checkpoint();
        let r = f(self.doc.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft"));
        match r {
            Ok(()) => {
                self.view.clear_selection();
                self.doc.touch_all();
                Ok(PageOut { message: ok_msg, info: self.info() })
            }
            Err(e) => {
                // take back partial changes
                self.rollback();
                Err(format!("Nicht möglich: {e}"))
            }
        }
    }

    /// Runs `f` on the book of the open schematic and its plant model, either store, as one undo step; `page` is the sheet
    /// the step is for.
    pub(crate) fn book_op(&mut self, page: i64, ok_msg: String, f: impl FnOnce(&mut dyn SyncStore, &mut PlantModel) -> Result<(), EditError>) -> Result<PageOut, String> {
        if !self.doc.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        self.doc.proposal.guard()?;
        match self.doc.edit_plant(page, false, f) {
            Ok(_) => {
                self.view.clear_selection();
                self.doc.touch_all();
                Ok(PageOut { message: ok_msg, info: self.info() })
            }
            Err(e) => Err(format!("Nicht möglich: {}", String::from(e))),
        }
    }

    pub fn page_new(&mut self, num: i64, title: &str, form: &str) -> Result<PageOut, String> {
        let form = kxplant::structure::read_form(Path::new(form))?;
        let title = title.to_string();
        self.book_op(num, format!("Blatt {num} erstellt."), move |s, _| s.apply_sheet(&SheetEdit::Add { number: num, title, form }).map(|_| ()))
    }

    /// What drawing `pages` on the form file `form` would do to each of them, without doing it.
    pub fn page_form_preview(&self, pages: &[i64], form: &str) -> Result<FormPreview, String> {
        let def = kxplant::structure::read_form(Path::new(form))?;
        let (form_sheet, layout) = form_layout(&def)?;
        let devices = self.doc.devices();
        let mut sheets = Vec::new();
        for page in pages {
            let m = self.doc.model(*page).ok_or_else(|| format!("Blatt {page} gibt es nicht."))?;
            sheets.push(kxmodel::form::swap::effect(*page, &m, &devices, &form_sheet, &layout));
        }
        Ok(FormPreview { form: def.name.clone(), sheets })
    }

    /// Draws `pages` on the form file `form`, as one undo step: frame and title block of the form, its paper and paths;
    /// the devices take their new paths and what shows their place follows.
    pub fn page_set_form(&mut self, pages: &[i64], form: &str) -> Result<PageOut, String> {
        let def = kxplant::structure::read_form(Path::new(form))?;
        let first = *pages.first().ok_or("Kein Blatt gewählt.")?;
        let (pages, name) = (pages.to_vec(), def.name.clone());
        let msg = match pages.len() {
            1 => format!("Blatt {first} auf Formular «{name}»."),
            n => format!("{n} Blätter auf Formular «{name}»."),
        };
        self.book_op(first, msg, move |s, _| {
            for p in pages {
                let sheet = s.open_sheet(p).ok_or_else(|| EditError::Refused(format!("Blatt {p} gibt es nicht.")))?;
                s.apply_sheet(&SheetEdit::SetForm { sheet, form: def.clone() })?;
            }
            Ok(())
        })
    }

    pub fn page_move(&mut self, from: i64, to: i64) -> Result<PageOut, String> {
        let r = self.book_op(to, format!("Blatt {from} → {to} verschoben."), move |s, plant| {
            let sheet = s.open_sheet(from).ok_or_else(|| EditError::Refused(format!("Blatt {from} gibt es nicht.")))?;
            s.apply_sheet(&SheetEdit::Renumber { sheet, number: to })?;
            // the labels and data point marks of the principle diagram on the sheet go with it
            kxplant::structure::plant_pages_follow(plant, from, Some(to));
            Ok(())
        })?;
        self.doc.mark_side();
        self.doc.sheet_kind_follow(from, Some(to));
        self.doc.plant_pages_follow(from, Some(to));
        // tags by path (if switched on): the sheet's devices follow its number, a principle sheet is left out
        if self.doc.apply_tag_rule().is_some() {
            self.doc.touch_all();
        }
        Ok(PageOut { message: r.message, info: self.info() })
    }

    pub fn page_remove(&mut self, num: i64) -> Result<PageOut, String> {
        self.pages_remove(&[num])
    }

    /// Removes several pages at once (one undo step).
    pub fn pages_remove(&mut self, nums: &[i64]) -> Result<PageOut, String> {
        let mut list: Vec<i64> = nums.to_vec();
        list.sort();
        list.dedup();
        if list.is_empty() {
            return Err("Keine Blätter angegeben.".into());
        }
        let have: Vec<i64> = self.doc.page_nums();
        let missing: Vec<String> = list.iter().filter(|n| !have.contains(n)).map(|n| n.to_string()).collect();
        if !missing.is_empty() {
            return Err(format!("Blatt {} gibt es nicht.", missing.join(", ")));
        }
        if list.len() == have.len() {
            return Err("Das letzte Blatt bleibt: ein Schema braucht mindestens ein Blatt.".into());
        }
        let msg = if list.len() == 1 { format!("Blatt {} entfernt.", list[0]) } else { format!("{} Blätter entfernt ({}).", list.len(), compact_pages(&list)) };
        // the step is for a sheet that stays
        let stays = have.iter().copied().find(|n| !list.contains(n)).unwrap_or(1);
        let l2 = list.clone();
        let r = self.book_op(stays, msg, move |s, plant| {
            for n in l2.iter().rev() {
                let sheet = s.open_sheet(*n).ok_or_else(|| EditError::Refused(format!("Blatt {n} gibt es nicht.")))?;
                s.apply_sheet(&SheetEdit::Delete { sheet })?;
                // the labels and data point marks of the principle diagram on the sheet go with it
                kxplant::structure::plant_pages_follow(plant, *n, None);
            }
            Ok(())
        })?;
        self.doc.mark_side();
        for n in &list {
            self.doc.sheet_kind_follow(*n, None);
            self.doc.plant_pages_follow(*n, None);
        }
        Ok(PageOut { message: r.message, info: self.info() })
    }

    /// Copies pages of this schematic (one undo step). `start`: number of the first new page (the gaps
    /// stay); without: the next free block of ten. `swaps` replace whole words in titles and texts (`H12` → `H13`).
    /// Result: message and the mapping old → new.
    pub fn pages_copy(&mut self, src: &[i64], start: Option<i64>, swaps: &[(String, String)]) -> Result<(PageOut, Vec<(i64, i64)>), String> {
        let titles = self.doc.book_pages();
        let have: Vec<i64> = titles.iter().map(|p| p.0).collect();
        let map = copy_targets(&have, src, start)?;
        let (m2, sw) = (map.clone(), swaps.to_vec());
        let olds: Vec<i64> = map.iter().map(|m| m.0).collect();
        let news: Vec<i64> = map.iter().map(|m| m.1).collect();
        let msg = if map.len() == 1 {
            format!("Blatt {} kopiert als Blatt {}.", map[0].0, map[0].1)
        } else {
            format!("{} Blätter kopiert: {} → {}.", map.len(), compact_pages(&olds), compact_pages(&news))
        };
        let r = self.book_op(map[0].0, msg, move |s, _| {
            for (old, new) in &m2 {
                let sheet = s.open_sheet(*old).ok_or_else(|| EditError::Refused(format!("Blatt {old} gibt es nicht.")))?;
                let title = swap_words(titles.iter().find(|p| p.0 == *old).map(|p| p.1.as_str()).unwrap_or(""), &sw);
                s.apply_sheet(&SheetEdit::Copy { sheet, number: *new, title, swaps: sw.clone(), along: m2.clone() })?;
            }
            s.apply_sheet(&SheetEdit::LinkBreaks)?;
            Ok(())
        })?;
        // tags by path (if switched on): the copies get their own
        if self.doc.apply_tag_rule().is_some() {
            self.doc.touch_all();
        }
        for (o, n) in &map {
            self.doc.sheet_kind_copy(*o, *n);
        }
        Ok((PageOut { message: r.message, info: self.info() }, map))
    }

    /// Inserts page `src_num` of schematic `src` as page `num`. A sheet template (`.kxt`) is added as a template is.
    pub fn page_insert(&mut self, num: i64, src: &str, src_num: i64, title: &str) -> Result<PageOut, String> {
        if crate::plant::templates::is_kloxy(Path::new(src)) {
            return self.page_from_template(num, Path::new(src), title);
        }
        let out = if self.doc.session.is_none() {
            self.page_from_ewf(num, Path::new(src), src_num, title)?
        } else {
            let (p, t) = (PathBuf::from(src), title.to_string());
            self.page_op(format!("Blatt {src_num} als Blatt {num} eingesetzt."), move |s| s.insert_page_from(num, &p, Some(src_num), &t))?
        };
        // a template from an earlier library: its boxes become the I/O box in the same step
        crate::plant::plcnatdraw::convert_old_boxes(self);
        Ok(out)
    }
}

impl Document {
    /// The pages of the book with their titles, on either store.
    pub fn book_pages(&self) -> Vec<(i64, String)> {
        self.book().map(|b| b.sheets().into_iter().map(|p| (p.number, p.title)).collect()).unwrap_or_default()
    }

    /// Next free page number.
    pub fn next_page_num(&self) -> i64 {
        self.book_pages().iter().map(|p| p.0).max().unwrap_or(0) + 1
    }

    /// Pages of a plant: the title starts with its code (`H12 Gruppe FBH …`), case-blind.
    pub fn plant_page_list(&self, code: &str) -> Vec<i64> {
        plant_pages_of(&self.book_pages(), code)
    }

    /// Plants of the schematic by page titles: code, name, pages.
    pub fn plants_by_title(&self) -> Vec<(String, String, Vec<i64>)> {
        plants_of(&self.book_pages())
    }
}

/// Pages of another schematic (number, title) for "Blatt einsetzen".
pub fn pages_of(path: &Path) -> Result<Vec<(i64, String)>, String> {
    Session::open(path).map(|s| s.page_list().into_iter().map(|p| (p.0, p.1)).collect()).map_err(|e| format!("{}: {e}", path.display()))
}

/// The format a new project is created in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProjectFormat {
    #[default]
    Ewf,
    Kloxy,
}

impl ProjectFormat {
    /// `ewf` or `kloxy`, as the UI names them.
    pub fn parse(s: &str) -> Option<ProjectFormat> {
        match s.trim().to_lowercase().as_str() {
            "ewf" => Some(ProjectFormat::Ewf),
            "kloxy" => Some(ProjectFormat::Kloxy),
            _ => None,
        }
    }
}

/// New project: header data, logo and settings from the template (an existing `.ewf`), a first page.
pub fn new_project(name: &str, folder: &Path, template: &Path, form: &Path, title: &str) -> Result<PathBuf, String> {
    new_project_as(name, folder, template, form, title, ProjectFormat::Ewf)
}

/// [`new_project`] in the format `format`: an EWF project folder `<name>.ewf` or a kloxy schematic folder `<name>.kxs`
/// with the same first sheet.
pub fn new_project_as(name: &str, folder: &Path, template: &Path, form: &Path, title: &str, format: ProjectFormat) -> Result<PathBuf, String> {
    let n = name.trim().trim_end_matches(".ewf").trim_end_matches(".kxs");
    if n.is_empty() || n.contains(['/', '\\', ':']) {
        return Err("Der Projektname ist leer oder enthält ungültige Zeichen.".into());
    }
    if !template.join("main.ewm").exists() {
        return Err("Die Schemavorlage ist kein EWF-Schema (main.ewm fehlt).".into());
    }
    match format {
        ProjectFormat::Ewf => {
            let target = folder.join(format!("{n}.ewf"));
            let mut s = Session::new_project(template, &target, form, 1, title).map_err(|e| e.to_string())?;
            s.save().map_err(|e| e.to_string())?;
            Ok(target)
        }
        ProjectFormat::Kloxy => {
            let target = folder.join(format!("{n}.kxs"));
            if target.exists() {
                return Err(format!("{} gibt es schon.", target.display()));
            }
            // the first sheet is made from the template as an EWF project and carried over; the helper is not kept
            let helper = std::env::temp_dir().join(format!("kloxy-new-{}-{n}.ewf", std::process::id()));
            let _ = std::fs::remove_dir_all(&helper);
            let made = Session::new_project(template, &helper, form, 1, title).map_err(|e| e.to_string()).and_then(|mut s| {
                s.save().map_err(|e| e.to_string())?;
                kxadapter::ewf::write_kxs(&mut s, &target).map(|_| ())
            });
            let _ = std::fs::remove_dir_all(&helper);
            made.map(|_| target)
        }
    }
}

/// Forms next to the symbol libraries (folder "Formulare"), sorted by name.
pub fn forms() -> Vec<FormInfo> {
    let dir = crate::base::settings::forms_dir().or_else(|| library_paths().first().and_then(|l| l.parent().map(|p| p.join("Formulare"))));
    forms_in(dir.as_deref())
}
