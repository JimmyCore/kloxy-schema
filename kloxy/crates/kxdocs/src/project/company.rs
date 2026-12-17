//! Company profile: load, save, logo and the summary message.

use super::attribute_list;
use kxsdk::api::standard::company::CompanyProfile;
use std::path::Path;

/// The profile of a company folder and whether it exists there (otherwise the defaults).
pub fn load_company(dir: &Path) -> (CompanyProfile, bool) {
    match CompanyProfile::load(dir) {
        Some(p) => (p, true),
        None => (CompanyProfile::default(), false),
    }
}

/// Saves the profile in the company folder.
pub fn save_company(profile: &CompanyProfile, dir: &Path) -> Result<(), String> {
    profile.save(dir).map_err(|e| format!("Firmenprofil konnte nicht gespeichert werden ({}): {e}", dir.display()))
}

/// Copies a PNG as `Logo.png` into the company folder. Returns the file name.
pub fn copy_logo(png: &Path, dir: &Path) -> Result<String, String> {
    let data = std::fs::read(png).map_err(|e| format!("{}: {e}", png.display()))?;
    kxprint::png::decode_png(&data).map_err(|e| format!("Bild kann nicht gelesen werden: {e}"))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
    std::fs::write(dir.join("Logo.png"), data).map_err(|e| format!("Logo konnte nicht kopiert werden: {e}"))?;
    Ok("Logo.png".into())
}

/// Copies a PNG as the company logo and enters it in the profile. Returns the file name.
pub fn set_logo(png: &Path, dir: &Path) -> Result<String, String> {
    let name = copy_logo(png, dir)?;
    let (mut p, _) = load_company(dir);
    p.logo_image = Some(name.clone());
    p.save(dir).map_err(|e| format!("Firmenprofil konnte nicht gespeichert werden: {e}"))?;
    Ok(name)
}

/// The profile as a message: texts and logo.
pub fn company_summary(cp: &CompanyProfile, dir: &Path) -> String {
    let logo = match (&cp.logo_image, cp.logo_lines.is_empty()) {
        (Some(f), _) => format!("Logo: Bild {f}"),
        (None, false) => format!("Logo: Text „{}“", cp.logo_lines.join(" / ")),
        (None, true) => "Logo: das des Schemas".to_string(),
    };
    format!("Firmenprofil ({}): {}; {logo}", dir.display(), attribute_list(&cp.attributes))
}
