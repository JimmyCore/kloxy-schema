//! Page management: new page, move a page (new number), remove, insert from another schematic,
//! new project. Every change is one undo step; if it fails, everything stays as it was.

use crate::base::symbols::library_paths;
use crate::workspace::Document;
use crate::workspace::{Workspace, WorkspaceInfo};
use kxmodel::edit::{EditError, SheetEdit};
use kxmodel::plants::copy_targets;
use kxmodel::plants::{compact_pages, plant_pages_of, plants_of};
use kxmodel::words::swap_words;
use kxmodel::PlantModel;
use kxplant::structure::{forms_in, FormInfo};
use kxsdk::api::sync::SyncStore;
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
    let sheet = kxadapter::ewf::form_sheet(def)?;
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
    /// Runs `f` on the book of the open schematic and its plant model as one undo step; `page` is the sheet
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
        let form = kxadapter::ewf::form_def(Path::new(form))?;
        let title = title.to_string();
        self.book_op(num, format!("Blatt {num} erstellt."), move |s, _| s.apply_sheet(&SheetEdit::Add { number: num, title, form }).map(|_| ()))
    }

    /// What drawing `pages` on the form file `form` would do to each of them, without doing it.
    pub fn page_form_preview(&self, pages: &[i64], form: &str) -> Result<FormPreview, String> {
        let def = kxadapter::ewf::form_def(Path::new(form))?;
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
        let def = kxadapter::ewf::form_def(Path::new(form))?;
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
        Ok((PageOut { message: r.message, info: self.info() }, map))
    }

    /// Inserts page `src_num` of schematic `src` as page `num`. A sheet template (`.kxt`) is added as a template is.
    pub fn page_insert(&mut self, num: i64, src: &str, src_num: i64, title: &str) -> Result<PageOut, String> {
        if crate::plant::templates::is_kloxy(Path::new(src)) {
            return self.page_from_template(num, Path::new(src), title);
        }
        let out = self.page_from_ewf(num, Path::new(src), src_num, title)?;
        // a template from an earlier library: its boxes become the I/O box in the same step
        crate::plant::plcnatdraw::convert_old_boxes(self);
        Ok(out)
    }
}

impl Document {
    /// The pages of the book with their titles.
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
    kxadapter::ewf::pages_of(path)
}

/// The format a new project is created in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProjectFormat {
    Ewf,
    #[default]
    Kloxy,
}

impl ProjectFormat {
    pub fn key(self) -> &'static str {
        match self {
            Self::Kloxy => "kloxy",
            Self::Ewf => "ewf",
        }
    }

    pub fn preferred() -> Result<Self, String> {
        let value = crate::base::settings::company::standard()?.new_schematic_format;
        if value.is_empty() {
            return Ok(Self::Kloxy);
        }
        Self::parse(&value).ok_or_else(|| format!("Unbekanntes Schemaformat: {value}"))
    }

    /// `ewf` or `kloxy`, as the UI names them.
    pub fn parse(s: &str) -> Option<ProjectFormat> {
        match s.trim().to_lowercase().as_str() {
            "ewf" => Some(ProjectFormat::Ewf),
            "kloxy" | "kxs" => Some(ProjectFormat::Kloxy),
            _ => None,
        }
    }
}

/// Start a schematic using the company preference.
pub fn new_project(name: &str, folder: &Path, template: &Path, form: &Path, title: &str) -> Result<PathBuf, String> {
    new_project_as(name, folder, template, form, title, ProjectFormat::preferred()?)
}

/// Open a newly created standalone schematic or create its project membership before returning it.
pub fn create_workspace(name: &str, folder: &Path, template: &Path, form: &Path, title: &str, format: ProjectFormat, project: bool) -> Result<Workspace, String> {
    let stem = schematic_name(name)?;
    if project {
        let file = folder.join(format!("{stem}.kxp"));
        if file.try_exists().map_err(|e| e.to_string())? {
            return Err(format!("{} gibt es schon.", file.display()));
        }
    }
    let target = new_project_as(name, folder, template, form, title, format)?;
    let mut new = Workspace::open(&target);
    if let Some(error) = new.info().error {
        return Err(error);
    }
    if project {
        let result = new.project_create();
        if !result.ok {
            return Err(result.message);
        }
        new.save()?;
    }
    Ok(new)
}

pub(super) fn schematic_name(name: &str) -> Result<&str, String> {
    let n = name.trim().trim_end_matches(".ewf").trim_end_matches(".kxs").trim_end_matches(".kxp");
    if n.is_empty() || n.contains(['/', '\\', ':']) {
        return Err("Der Projektname ist leer oder enthält ungültige Zeichen.".into());
    }
    Ok(n)
}

/// [`new_project`] in the format `format`: an EWF project folder `<name>.ewf` or a kloxy schematic folder `<name>.kxs`
/// with the same first sheet.
pub fn new_project_as(name: &str, folder: &Path, template: &Path, form: &Path, title: &str, format: ProjectFormat) -> Result<PathBuf, String> {
    let n = schematic_name(name)?;
    if format == ProjectFormat::Kloxy && (template.as_os_str().is_empty() || template.extension().is_some_and(|e| e.eq_ignore_ascii_case("kxs"))) {
        let target = folder.join(format!("{n}.kxs"));
        kxkxp::store::Project::create_native(&target, n, title, (!template.as_os_str().is_empty()).then_some(template))?;
        return Ok(target);
    }
    if form.as_os_str().is_empty() || !template.join("main.ewm").exists() {
        return Err("Für EWF braucht es eine EWF-Vorlage und ein Formular.".into());
    }
    match format {
        ProjectFormat::Ewf => {
            let target = folder.join(format!("{n}.ewf"));
            kxadapter::ewf::new_ewf_project(template, &target, form, title)?;
            Ok(target)
        }
        ProjectFormat::Kloxy => {
            let target = folder.join(format!("{n}.kxs"));
            if target.exists() {
                return Err(format!("{} gibt es schon.", target.display()));
            }
            // the first sheet is made from the template as an EWF project and carried over; the helper is not kept
            let helper = std::env::temp_dir().join(format!("kloxy-new-{}-{n}.ewf", std::process::id()));
            kxadapter::ewf::new_kxs_project(template, &target, form, title, &helper)?;
            Ok(target)
        }
    }
}

/// Forms next to the symbol libraries (folder "Formulare"), sorted by name.
pub fn forms() -> Vec<FormInfo> {
    let dir = crate::base::settings::forms_dir().or_else(|| library_paths().first().and_then(|l| l.parent().map(|p| p.join("Formulare"))));
    forms_in(dir.as_deref())
}
