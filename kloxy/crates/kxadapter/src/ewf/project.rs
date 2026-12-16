//! EWF projects as files: reading their sheet list, making a new one, converting one to a kloxy schematic folder.

use crate::Report;
use kxewf::session::Session;
use kxmodel::Devices;
use std::path::Path;
use std::sync::Arc;

/// Pages of the EWF project at `path` (number, title).
pub fn pages_of(path: &Path) -> Result<Vec<(i64, String)>, String> {
    Session::open(path).map(|s| s.page_list().into_iter().map(|p| (p.0, p.1)).collect()).map_err(|e| format!("{}: {e}", path.display()))
}

/// New EWF project folder `target`: header data, logo and settings from `template`, one first sheet on `form`.
pub fn new_ewf_project(template: &Path, target: &Path, form: &Path, title: &str) -> Result<(), String> {
    let mut s = Session::new_project(template, target, form, 1, title).map_err(|e| e.to_string())?;
    s.save().map(|_| ()).map_err(|e| e.to_string())
}

/// New kloxy schematic folder `target` with the same first sheet; `helper` is a scratch folder for the EWF project it is
/// made from and is removed again.
pub fn new_kxs_project(template: &Path, target: &Path, form: &Path, title: &str, helper: &Path) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(helper);
    let made = Session::new_project(template, helper, form, 1, title).map_err(|e| e.to_string()).and_then(|mut s| {
        s.save().map_err(|e| e.to_string())?;
        crate::ewf::write_kxs(&mut s, target).map(|_| ())
    });
    let _ = std::fs::remove_dir_all(helper);
    made
}

/// The EWF project folder `from` written as a kloxy schematic folder `to`, which must not exist yet.
pub fn convert_project(from: &Path, to: &Path) -> Result<Report, String> {
    let mut s = Session::open(from).map_err(|e| format!("{}: {e}", from.display()))?;
    crate::ewf::write_kxs(&mut s, to)
}

/// The device register of the EWF project at `path`, every sheet read.
pub fn devices_of(path: &Path) -> Result<Arc<Devices>, String> {
    let mut s = Session::open(path).map_err(|e| e.to_string())?;
    let pages: Vec<i64> = s.page_list().iter().map(|(n, _)| *n).collect();
    for n in pages {
        s.ensure_loaded(n).map_err(|e| e.to_string())?;
    }
    Ok(kxmodel::edit::Book::devices(&s))
}

/// Sets the paper (`x y width height` in pt) of sheet `page` of the EWF project folder `project` in its file.
pub fn set_sheet_paper(project: &Path, page: i64, paper: &str) -> Result<(), String> {
    let file = project.join(kxewf::project::page_file_name(page));
    let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut doc = kxewf::doc::Doc::parse(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    doc.set_header("paper", paper);
    std::fs::write(&file, doc.to_bytes()).map_err(|e| format!("{}: {e}", file.display()))
}
