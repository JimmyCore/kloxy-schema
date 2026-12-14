//! Own list definitions of the company and the project: which lists the open schematic sees, a preview while one is
//! edited, saving and removing. The grid, CSV, Excel and the AI read a list through [`Document::table_data`], which
//! takes the definition the project sees.

use crate::docs::articles::default_paths;
use crate::workspace::Document;
use kxdocs::lists::{self as li, DefDirs, DefEntry, ListData, ListDef, Origin, Preview, Sources, SubjectChoice};
use serde::Serialize;

/// What the list editor works with: the definitions, presets to start from and the subjects with their fields.
#[derive(Serialize, Clone, Debug)]
pub struct ListLibrary {
    pub entries: Vec<DefEntry>,
    pub presets: Vec<ListDef>,
    pub subjects: Vec<SubjectChoice>,
    /// whether project definitions can be saved (the schematic has a folder)
    pub has_project: bool,
}

impl Document {
    /// The folders of company and project definitions; the project folder is the folder of the schematic.
    pub fn list_dirs(&self) -> DefDirs {
        let company = crate::docs::projdata::company_dir();
        DefDirs::below(Some(&company), self.path.as_deref().and_then(|p| p.parent()))
    }

    /// Every list the project sees.
    pub fn list_defs(&self) -> Vec<DefEntry> {
        li::entries(&self.list_dirs())
    }

    /// Definitions, presets and fields for the list editor.
    pub fn list_library(&self) -> ListLibrary {
        let dirs = self.list_dirs();
        let project = self.project.as_ref().map(|l| &l.project);
        ListLibrary { entries: li::entries(&dirs), presets: li::presets().to_vec(), subjects: li::subjects(project), has_project: dirs.project.is_some() }
    }

    /// The data of an own definition (company or project), or of a shipped one a company or project replaced.
    pub(crate) fn own_list_data(&mut self, kind: &str) -> Option<Result<ListData, String>> {
        let e = li::entry(&self.list_dirs(), kind).filter(|e| e.origin != Origin::Shipped)?;
        let paths = default_paths();
        let Some(s) = self.session.as_mut() else { return Some(self.model_data(&e.def, &paths)) };
        let src = Sources { plant: self.kp.as_ref(), articles: &paths, project: self.project.as_ref().map(|l| &l.project) };
        Some(li::data_of(s, src, &e.def))
    }

    /// Runs a definition being edited on the open project.
    pub fn list_preview(&mut self, def: &ListDef) -> Result<Preview, String> {
        let paths = default_paths();
        let Some(s) = self.session.as_mut() else {
            let problems = li::preview_problems(def, self.project.as_ref().map(|l| &l.project));
            if !li::preview_runs(def, &problems) {
                return Ok(Preview { problems, ..Default::default() });
            }
            let recs = self.model_records(def, &paths)?;
            return Ok(li::preview_of(def, recs, problems));
        };
        let src = Sources { plant: self.kp.as_ref(), articles: &paths, project: self.project.as_ref().map(|l| &l.project) };
        li::preview(s, src, def)
    }

    /// Saves a definition for the company or the project. Returns the lists the project sees now.
    pub fn list_def_save(&self, def: &ListDef, origin: Origin) -> Result<Vec<DefEntry>, String> {
        let dirs = self.list_dirs();
        let dir = dirs.of(origin).ok_or_else(|| where_missing(origin))?;
        li::save(dir, def)?;
        Ok(li::entries(&dirs))
    }

    /// Removes the company's or project's definition `id`; a shipped list it replaced shows again.
    pub fn list_def_remove(&self, id: &str, origin: Origin) -> Result<Vec<DefEntry>, String> {
        let dirs = self.list_dirs();
        let dir = dirs.of(origin).ok_or_else(|| where_missing(origin))?;
        if !li::remove(dir, id)? {
            return Err(format!("Die Liste «{id}» gibt es bei «{}» nicht.", origin.label()));
        }
        Ok(li::entries(&dirs))
    }
}

fn where_missing(origin: Origin) -> String {
    match origin {
        Origin::Shipped => "Die Listen von kloxy lassen sich nicht ändern: als Firmen- oder Projektliste speichern.".into(),
        Origin::Company => "Es ist kein Firmenordner eingerichtet.".into(),
        Origin::Project => "Das Schema hat noch keinen Ordner: zuerst speichern.".into(),
    }
}
