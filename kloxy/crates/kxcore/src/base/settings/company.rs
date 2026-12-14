//! The company layer: reading and writing the company files for the settings.
//!
//! The standard (`Standard/standard.json`) is saved as a new version with a note; the profile (`kloxy-firma.json`) is
//! saved as it is. Nothing else in the program reads or writes these files.

use super::cx::CompanyData;
use kxsdk::standard::company::CompanyProfile;
use kxsdk::standard::drawing::Standard;
use std::path::Path;

/// The company standard as it is saved, or the default while there is none. `Err` when the file cannot be read: a
/// missing standard must not be replaced by a default while locks may be hiding in the file.
pub fn standard() -> Result<Standard, String> {
    let dir = crate::docs::projdata::company_dir();
    Ok(Standard::try_load(&dir).map_err(|e| format!("Der Firmenstandard ist nicht lesbar: {e}"))?.unwrap_or_default())
}

/// The company standard when there is one.
pub fn standard_if_any() -> Option<Standard> {
    Standard::load(&crate::docs::projdata::company_dir())
}

/// The company standard of `dir` when there is one.
pub fn standard_in(dir: &Path) -> Option<Standard> {
    Standard::load(dir)
}

/// The page layout the company set, `None` while it set none.
pub fn layout(doc: &crate::workspace::Document) -> Option<kxsdk::standard::sheet_layout::Aufbau> {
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

/// Saves the company standard as a new version when nobody saved in between (`expected` is the version read).
pub fn save_standard(std: &mut Standard, expected: u32, note: &str) -> Result<u32, String> {
    std.save_new_version(&crate::docs::projdata::company_dir(), expected, note, &kxewf::session::today()).map_err(|e| e.to_string())
}

/// Changes standard and profile of the company folder `dir` in one go, and writes what changed. A missing standard or
/// profile starts from the default.
pub(super) fn edit_company(dir: &Path, note: &str, f: impl FnOnce(&mut Standard, &mut CompanyProfile) -> Result<(), String>) -> Result<(), String> {
    let data = CompanyData::load(dir);
    if let Some(e) = data.error {
        return Err(e);
    }
    let expected = data.standard.as_ref().map(|s| s.version).unwrap_or(0);
    let (mut standard, mut profile) = (data.standard.clone().unwrap_or_default(), data.profile.clone().unwrap_or_default());
    f(&mut standard, &mut profile)?;
    if data.standard.as_ref().map_or(standard != Standard::default(), |s| *s != standard) {
        let note = if note.trim().is_empty() { "Einstellung geändert" } else { note };
        standard.save_new_version(dir, expected, note, &kxewf::session::today()).map_err(|e| e.to_string())?;
    }
    if data.profile.as_ref().map_or(profile != CompanyProfile::default(), |p| *p != profile) {
        profile.save(dir).map_err(|e| format!("Das Firmenprofil liess sich nicht schreiben: {e}"))?;
    }
    Ok(())
}
