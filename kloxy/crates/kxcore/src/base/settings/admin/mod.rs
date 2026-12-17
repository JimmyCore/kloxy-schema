//! Company administration: the company standard as a whole that has versions, a log of what changed and by whom, projects
//! that follow a version, and ways to hand it on.
//!
//! - `files`: the files of the company folder that belong to the standard, with fingerprints, and noting a hand edit as a version.
//! - `changes`: setting-by-setting differences between two states of the company layer.
//! - `pin`: the version a project follows, kept in the project.
//! - `update`: status and differences of a project against the folder, taking a version over, declining it.
//! - `bundle`: a whole standard as one file; export and import.
//! - `assistant`: a few answers make a new company folder.

mod assistant;
mod bundle;
mod changes;
mod files;
mod pin;
mod update;

pub use assistant::{create as create_company, Colours, Created, Letters, NewCompany};
pub use bundle::{export, import, read as read_bundle, Entry as BundleEntry, Imported, Manifest, EXTENSION as BUNDLE_EXTENSION};
pub(super) use changes::between as company_changes;
pub use files::{fingerprint, paths as standard_files, sync as sync_files, tracked as tracked_files};
pub use pin::{Pin, KEY as PIN_KEY};
pub use update::{Difference, StandardDiff, StandardStatus};

/// The name the change log shows for the person who changes the standard now: the one signed in.
pub fn author() -> String {
    let name = crate::users::author();
    if name.trim().is_empty() {
        "unbekannt".into()
    } else {
        name.trim().to_string()
    }
}

/// The company standard as the window's administration shows it.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Overview {
    pub dir: String,
    /// the folder has a standard
    pub exists: bool,
    pub version: u32,
    pub name: String,
    /// the log, newest first
    pub log: Vec<kxsdk::api::standard::drawing::LogEntry>,
    /// this person may change the standard
    pub manager: bool,
    /// the name the next change is logged under
    pub author: String,
}

/// The version, the log and who may change the standard. Files changed outside the program are noted as a version first.
pub fn overview() -> Result<Overview, String> {
    let dir = crate::docs::projdata::company_dir();
    let _ = files::sync(&dir);
    let standard = kxsdk::api::standard::drawing::Standard::try_load(&dir).map_err(|e| format!("Der Firmenstandard ist nicht lesbar: {e}"))?;
    let (version, name, mut log) = standard.map_or((0, String::new(), Vec::new()), |s| (s.version, s.name, s.log));
    log.reverse();
    log.truncate(200);
    Ok(Overview { dir: dir.display().to_string(), exists: version > 0, version, name, log, manager: crate::users::may(crate::users::Role::Standard), author: author() })
}

/// Only a person who maintains the standard changes it, never the AI.
fn guard_manager() -> Result<(), String> {
    if crate::docs::projdata::ai_origin() {
        return Err("Die KI ändert den Firmenstandard nicht; das macht die Person, die ihn pflegt.".into());
    }
    if !crate::users::may(crate::users::Role::Standard) {
        return Err("Den Firmenstandard ändert nur, wer ihn pflegt.".into());
    }
    Ok(())
}

/// Writes the company standard to `file` as one standard file.
pub fn export_to(file: &std::path::Path) -> Result<Manifest, String> {
    let dir = crate::docs::projdata::company_dir();
    let bytes = export(&dir)?;
    std::fs::write(file, &bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    read_bundle(&bytes).map(|(m, _)| m)
}

/// Takes the standard file `file` into the company folder as a new version of its standard.
pub fn import_from(file: &std::path::Path) -> Result<Imported, String> {
    guard_manager()?;
    let bytes = kxkxp::io::read_limited(file).map_err(|e| format!("{}: {e}", file.display()))?;
    import(&crate::docs::projdata::company_dir(), &bytes)
}

/// Makes a new company folder from the answers of the assistant; the person who sets it up is its first user and may
/// do everything there.
pub fn set_up_company(spec: &NewCompany) -> Result<Created, String> {
    if crate::docs::projdata::ai_origin() {
        return Err("Die KI richtet keine Firma ein; das macht eine Person.".into());
    }
    let created = create_company(spec)?;
    let me = crate::users::current();
    if !me.account.is_empty() && crate::users::load(&spec.dir)?.is_none() {
        crate::users::first_run(&spec.dir, &me.account, &spec.manager, "")?;
    }
    Ok(created)
}
