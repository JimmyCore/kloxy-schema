//! What an open EWF session keeps beside the schematic: where the companion files are, the locks, the numbering kind of
//! the header and the project file of the plant model.

use kxewf::session::{Container, Session};
use kxkxp::file::PathTags;
use kxsdk::api::editing::locks::{locks_path, Locks};
use kxsdk::api::pathtags::ewf_settings;
use kxsdk::api::project::sidecar::{default_attributes, sidecar_path, KProject};
use std::path::PathBuf;

/// The file or folder the session was opened from.
pub fn schema_path(s: &Session) -> Option<PathBuf> {
    match &s.container {
        Container::Project(p) => Some(p.dir.clone()),
        Container::Single(f) => Some(f.clone()),
    }
}

/// Where the locks of the open schematic live; `None` for a session without a place on disk.
pub fn locks_file(s: &Session) -> Option<PathBuf> {
    schema_path(s).map(|p| locks_path(&p))
}

/// The locks the companion file names (apply them with `Session::apply_lock_keys`, as when the project opens).
pub fn load_locks(s: &Session) -> Locks {
    locks_file(s).map(|p| Locks::load(&p)).unwrap_or_default()
}

/// Writes the locks of the session to the companion file (errors are reported, not swallowed).
pub fn save_locks(s: &Session) -> std::io::Result<()> {
    match locks_file(s) {
        Some(p) => Locks { pages: s.lock_keys() }.save(&p),
        None => Ok(()),
    }
}

/// The project file of the plant model beside the schematic, if there is one.
pub fn plant_file(s: &Session) -> Option<KProject> {
    schema_path(s).and_then(|p| KProject::load(&sidecar_path(&p)))
}

/// Default attributes of the project file, filled with what the schema already shows.
pub fn default_project_file(s: &Session, first_page: i64) -> KProject {
    let attributes = default_attributes(&s.project_header(), &s.free_fields(first_page), s.project().is_some());
    KProject { version: 1, schema: schema_path(s).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default(), attributes, ..Default::default() }
}

/// Sets the numbering kind in the header `bmk` (first part; additions like `_pre_upr` stay). `false`: nothing changed.
pub fn set_mode(s: &mut Session, mode: &str) -> bool {
    let Some(p) = s.project_mut() else { return false };
    let cur = p.header("bmk").unwrap_or_else(|| "knn_pre_upr".into());
    let mut parts: Vec<&str> = cur.trim().split('_').collect();
    if parts.first() == Some(&mode) {
        return false;
    }
    if parts.is_empty() || parts[0].is_empty() {
        parts = vec!["knn", "pre", "upr"];
    }
    parts[0] = mode;
    let v = parts.join("_");
    if let Some(h) = p.main_mut().section_mut("HEADER") {
        h.set("bmk", &v);
    }
    p.mark_modified();
    true
}

/// The path rule settings of the session `s` with the project file stored next to it.
pub fn path_tags_of(s: &Session) -> Option<PathTags> {
    ewf_settings(&s.tag_format().mode, plant_file(s).as_ref())
}
