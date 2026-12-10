//! Templates for list sheets and adding a list sheet to the project.

use kxewf::project::Project;
use kxewf::session::Session;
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

/// Adds the list sheet `num` from `src`; a list that does not start at the first entry begins after `taken`. Then the
/// rows of all lists are rebuilt.
pub fn add_sheet(s: &mut Session, family: &str, num: i64, title: &str, src: &SheetSource, taken: usize) -> Result<(), String> {
    match src {
        SheetSource::Page(p, n) => s.insert_page_from(num, p, Some(*n), title).map_err(|e| e.to_string())?,
        SheetSource::Own(form) => {
            let fam = kxewf::session::listobj::ListFamily::from_code(family).ok_or("Diese Liste lässt sich nicht selbst bauen.")?;
            s.add_list_page(num, form, title, fam, 1).map_err(|e| e.to_string())?
        }
    }
    if taken > 0 {
        s.ensure_loaded(num).map_err(|e| e.to_string())?;
        s.set_list_first(num, family, taken + 1);
    }
    s.refresh_lists().map_err(|e| e.to_string())?;
    Ok(())
}

/// First page of a project with a list object of the family: sheet number and title.
pub fn template_page(project: &Path, family: &str) -> Option<(i64, String)> {
    if !project.is_dir() || !project.join("main.ewm").is_file() {
        return None;
    }
    let p = Project::open(project).ok()?;
    for info in &p.pages {
        let Ok(doc) = p.load_page(info.num) else { continue };
        if kxewf::model::sheet(&doc).lists().any(|(_, of)| of == kxewf::model::list_of(family)) {
            return Some((info.num, info.txt.trim().to_string()));
        }
    }
    None
}
