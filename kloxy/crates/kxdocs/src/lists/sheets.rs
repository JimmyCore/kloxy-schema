//! Templates for list sheets.

use kxewf::project::Project;
use std::path::{Path, PathBuf};

/// Possible templates for a list sheet of the family: the open project (on disk, same look as its lists), the
/// company's own list forms (`<company>/Vorlagen/Listen/*.ewf`) and projects in the company folder. Never a foreign
/// sample project; without a template the list is built on the company form.
pub fn templates(project: Option<&Path>, company: &Path, family: &str) -> Vec<PathBuf> {
    let mut cands: Vec<PathBuf> = project.map(Path::to_path_buf).into_iter().collect();
    for dir in [company.join("Vorlagen").join("Listen"), company.to_path_buf()] {
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && p.extension().map(|e| e.eq_ignore_ascii_case("ewf")).unwrap_or(false)).collect();
            v.sort();
            cands.extend(v);
        }
    }
    cands.into_iter().filter(|c| template_page(c, family).is_some()).collect()
}

/// Where a new list sheet comes from.
pub enum SheetSource {
    /// a page of a project
    Page(PathBuf, i64),
    /// built here on this form
    Own(PathBuf),
}

/// First page of a project with a list object of the family: sheet number and title.
pub fn template_page(project: &Path, family: &str) -> Option<(i64, String)> {
    if !project.is_dir() || !project.join("main.ewm").is_file() {
        return None;
    }
    let p = Project::open(project).ok()?;
    for info in &p.pages {
        let Ok(doc) = p.load_page(info.num) else { continue };
        if kxewf::model::sheet(&doc).lists().any(|(_, of)| of == kxmodel::kindcode::list_of(family)) {
            return Some((info.num, info.txt.trim().to_string()));
        }
    }
    None
}
