//! The company layer: reading and writing the company files for the settings.
//!
//! The standard (`Standard/standard.json`) is saved as a new version with a note; the profile (`kloxy-firma.json`) is
//! saved as it is. Nothing else in the program reads or writes these files.

use super::cx::CompanyData;
use kxsdk::api::standard::company::CompanyProfile;
use kxsdk::api::standard::drawing::repository::{CompanyFolder, Revision, StandardRepository};
use kxsdk::api::standard::drawing::Standard;
use std::path::Path;

/// The company standard as it is saved, or the default while there is none. `Err` when the file cannot be read: a
/// missing standard must not be replaced by a default while locks may be hiding in the file.
pub fn standard() -> Result<Standard, String> {
    let dir = crate::docs::projdata::company_dir();
    load_standard(&CompanyFolder(&dir))
}

fn load_standard(repo: &dyn StandardRepository) -> Result<Standard, String> {
    Ok(repo.load().map_err(|e| format!("Der Firmenstandard ist nicht lesbar: {e}"))?.unwrap_or_default())
}

/// The company standard when there is one.
pub fn standard_if_any() -> Option<Standard> {
    standard_in(&crate::docs::projdata::company_dir())
}

/// The company standard of `dir` when there is one.
pub fn standard_in(dir: &Path) -> Option<Standard> {
    CompanyFolder(dir).load().ok().flatten()
}

/// The page layout the company set, `None` while it set none.
pub fn layout(doc: &crate::workspace::Document) -> Option<kxsdk::api::standard::sheet_layout::Aufbau> {
    let r = super::STANDARD_LAYOUT.resolve(&super::Cx::of(doc));
    (r.origin != super::Origin::Default).then_some(r.value)
}

/// The company profile of the company folder.
pub fn profile() -> Option<CompanyProfile> {
    CompanyProfile::load(&crate::docs::projdata::company_dir())
}

/// The company profile of `dir`.
pub fn profile_in(dir: &Path) -> Option<CompanyProfile> {
    CompanyProfile::load(dir)
}

/// The company profile of `dir` for editing: the saved one, else the default, and whether there is a file.
pub fn profile_for_edit(dir: &Path) -> (CompanyProfile, bool) {
    kxdocs::project::load_company(dir)
}

/// Saves the whole company profile in `dir` at once.
pub fn save_profile(profile: &CompanyProfile, dir: &Path) -> Result<(), String> {
    kxdocs::project::save_company(profile, dir)
}

/// Copies a PNG into `dir` as the company logo and enters it in the profile; returns the file name.
pub fn set_logo(png: &Path, dir: &Path) -> Result<String, String> {
    kxdocs::project::set_logo(png, dir)
}

/// Saves the company standard as a new version when nobody saved in between (`expected` is the version read). The log
/// keeps the note, the person and what changed.
pub fn save_standard(std: &mut Standard, expected: u32, note: &str) -> Result<u32, String> {
    let dir = crate::docs::projdata::company_dir();
    let before = CompanyData::load(&dir);
    if let Some(e) = before.error.clone() {
        return Err(e);
    }
    let profile = before.profile.clone();
    let after = CompanyData { dir: dir.clone(), standard: Some(std.clone()), profile, error: None };
    let changes = super::admin::company_changes(&before, &after);
    std.files = super::admin::tracked_files(&dir);
    CompanyFolder(&dir).save(std, Revision { expected, note, date: &kxmodel::form::today(), author: &super::admin::author(), changes }).map_err(|e| e.to_string())
}

/// Changes standard and profile of the company folder `dir` in one go, and writes what changed. A missing standard or
/// profile starts from the default. Every change is a new version of the standard with the person and what changed in
/// its log; a change of the profile alone leaves a company without a standard file without one.
pub(super) fn edit_company(dir: &Path, note: &str, f: impl FnOnce(&mut Standard, &mut CompanyProfile) -> Result<(), String>) -> Result<(), String> {
    // a file edited by hand is a version of its own, before this change
    super::admin::sync_files(dir)?;
    let data = CompanyData::load(dir);
    if let Some(e) = data.error {
        return Err(e);
    }
    let expected = data.standard.as_ref().map(|s| s.version).unwrap_or(0);
    let (mut standard, mut profile) = (data.standard.clone().unwrap_or_default(), data.profile.clone().unwrap_or_default());
    f(&mut standard, &mut profile)?;
    let standard_changed = data.standard.as_ref().map_or(standard != Standard::default(), |s| *s != standard);
    let profile_changed = data.profile.as_ref().map_or(profile != CompanyProfile::default(), |p| *p != profile);
    if profile_changed {
        profile.save(dir).map_err(|e| format!("Das Firmenprofil liess sich nicht schreiben: {e}"))?;
    }
    if standard_changed || (profile_changed && data.standard.is_some()) {
        let note = if note.trim().is_empty() { "Einstellung geändert" } else { note };
        let after = CompanyData { dir: dir.to_path_buf(), standard: Some(standard.clone()), profile: Some(profile), error: None };
        let changes = super::admin::company_changes(&data, &after);
        standard.files = super::admin::tracked_files(dir);
        CompanyFolder(dir).save(&mut standard, Revision { expected, note, date: &kxmodel::form::today(), author: &super::admin::author(), changes }).map_err(|e| e.to_string())?;
    }
    Ok(())
}
