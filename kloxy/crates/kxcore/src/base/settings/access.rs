//! Small accessors the core reads: snapping, drawing switches, folders.

use super::*;
use serde::Serialize;
use std::collections::HashMap;

/// Grid spacing the user chose (`None`: the page's).
pub fn grid_override() -> Option<f64> {
    with(|s| (s.sheet.grid > 0.0).then_some(s.sheet.grid))
}

/// Snap radius in screen pixels (4 to 30).
pub fn snap_radius_px() -> f64 {
    with(|s| s.sheet.snap_radius_px)
}

/// Snap to device pins.
pub fn pin_snap() -> bool {
    with(|s| s.sheet.pin_snap)
}

/// Set junctions automatically when drawing wires.
pub fn auto_dots() -> bool {
    with(|s| s.sheet.auto_dots)
}

/// Copied devices get new tags when pasted.
pub fn retag() -> bool {
    with(|s| s.sheet.retag)
}

/// A selection frame from right to left selects everything touched (`sheet.crossing_select`).
pub fn crossing_select() -> bool {
    with(|s| s.sheet.crossing_select)
}

/// Guide lines when placing and moving devices (`sheet.align_guides`).
pub fn align_guides() -> bool {
    with(|s| s.sheet.align_guides)
}

/// Always show pin points (`sheet.pins_always`; switch A in the old program).
pub fn pins_always() -> bool {
    with(|s| s.sheet.pins_always)
}

/// A pin point for display: free = orange, connected (wire or connection on it) = green.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PinDot {
    pub pt: [f64; 2],
    pub connected: bool,
}

impl crate::workspace::Workspace {
    /// All pin points of the page when "always show pin points" is on (else empty). Points at the same
    /// place merge (connected when one is). The UI draws them in the overlay.
    pub fn pin_overlay(&self, page: i64) -> Vec<PinDot> {
        if !pins_always() {
            return vec![];
        }
        self.pin_dots(page)
    }

    /// Like `pin_overlay`, without looking at the setting (tests, UIs with their own switch).
    pub fn pin_dots(&self, page: i64) -> Vec<PinDot> {
        let mut v: Vec<PinDot> = Vec::new();
        let mut at: HashMap<(i64, i64), usize> = HashMap::new();
        for (pt, connected) in self.doc.pin_marks(page) {
            let key = ((pt[0] * 10.0).round() as i64, (pt[1] * 10.0).round() as i64);
            match at.get(&key) {
                Some(i) => v[*i].connected |= connected,
                None => {
                    at.insert(key, v.len());
                    v.push(PinDot { pt, connected });
                }
            }
        }
        v
    }
}

/// The settings are loaded (`init`) or were changed: only then does the core remember choices like F11 in the file.
///
pub(crate) fn started() -> bool {
    if let Some(here) = in_scope(|sc| sc.settings.is_some()) {
        return here;
    }
    CURRENT.read().map(|g| g.is_some()).unwrap_or(false)
}

/// F11: writes the snap tracking choice into the settings (only when the settings are in use).
pub fn remember_track(on: bool) {
    if started() && track() != on {
        let _ = record(&serde_json::json!({ "sheet": { "track": on } }));
    }
}

/// Snap tracking at start (F11 toggles it and remembers the choice).
pub fn track() -> bool {
    with(|s| s.sheet.track)
}

fn dir_of(v: &str) -> Option<PathBuf> {
    let v = v.trim();
    (!v.is_empty()).then(|| PathBuf::from(v))
}

/// The company folder: chosen, else `%APPDATA%\kloxy\Firma`.
pub fn company_dir() -> PathBuf {
    crate::docs::projdata::company_dir()
}

/// Catalog: chosen, else `<Firma>/Katalog`.
pub fn catalog_dir() -> PathBuf {
    with(|s| dir_of(&s.paths.catalog_dir)).unwrap_or_else(|| company_dir().join("Katalog"))
}

/// Folder of the media table: chosen, else the company folder.
pub fn media_dir() -> PathBuf {
    with(|s| dir_of(&s.paths.media_dir)).unwrap_or_else(company_dir)
}

/// Chosen folder, only when it exists: a renamed or unconnected folder counts as empty (then the
/// default), instead of forms or article data missing without a message.
fn existing_dir_of(v: &str) -> Option<PathBuf> {
    dir_of(v).filter(|p| p.is_dir())
}

/// Chosen forms folder, when it exists (else `Formulare` next to the symbol library).
pub fn forms_dir() -> Option<PathBuf> {
    with(|s| existing_dir_of(&s.paths.forms_dir))
}

/// Chosen folder of the article data, when it exists.
pub fn articles_dir() -> Option<PathBuf> {
    with(|s| existing_dir_of(&s.paths.articles_dir))
}

/// Chosen folders that do not exist (as written in the settings): the settings window shows them red.
pub fn missing_dirs(p: &PathSettings) -> Vec<String> {
    let mut v: Vec<&String> = p.libraries.iter().collect();
    v.extend([&p.forms_dir, &p.articles_dir, &p.template_project, &p.catalog_dir, &p.media_dir, &p.company_dir]);
    v.into_iter().filter(|d| dir_of(d).map(|p| !p.is_dir()).unwrap_or(false)).cloned().collect()
}

/// Chosen symbol libraries (only folders that exist).
pub fn libraries() -> Vec<PathBuf> {
    with(|s| s.paths.libraries.iter().map(PathBuf::from).filter(|p| p.is_dir()).collect())
}

/// What really applies when a folder is empty (= default): for the settings window.
#[derive(Serialize, Clone, Debug)]
pub struct Resolved {
    /// the settings file
    pub file: String,
    pub company: String,
    pub catalog: String,
    pub media: String,
    pub forms: String,
    pub articles: String,
    /// symbol libraries the core really uses (settings, then found ones)
    pub libraries: Vec<String>,
    /// chosen folders that do not exist (`missing_dirs`)
    pub missing: Vec<String>,
}

impl Resolved {
    /// The folder that applies for the folder setting with this key when it is empty.
    pub fn folder_of(&self, key: &str) -> Option<&str> {
        Some(match key {
            "paths.company_dir" => &self.company,
            "paths.catalog_dir" => &self.catalog,
            "paths.media_dir" => &self.media,
            "paths.forms_dir" => &self.forms,
            "paths.articles_dir" => &self.articles,
            _ => return None,
        })
    }
}

pub fn resolved() -> Resolved {
    let libs = crate::base::symbols::library_paths();
    let forms = forms_dir().or_else(|| libs.first().and_then(|l| l.parent()).map(|p| p.join("Formulare"))).map(|p| p.display().to_string()).unwrap_or_default();
    let articles = articles_dir().or_else(|| libs.first().and_then(|l| l.parent()).map(|p| p.join("Artikeldaten"))).map(|p| p.display().to_string()).unwrap_or_default();
    Resolved {
        file: settings_file().map(|f| f.display().to_string()).unwrap_or_default(),
        company: company_dir().display().to_string(),
        catalog: catalog_dir().display().to_string(),
        media: media_dir().display().to_string(),
        forms,
        articles,
        libraries: libs.iter().map(|l| l.display().to_string()).collect(),
        missing: with(|s| missing_dirs(&s.paths)),
    }
}

#[cfg(test)]
mod dir_tests {
    use super::*;

    #[test]
    fn missing_folders_are_reported_and_ignored() {
        let here = std::env::temp_dir().display().to_string();
        let gone = std::env::temp_dir().join("kloxy-gibt-es-nicht-4711").display().to_string();
        assert_eq!(existing_dir_of(&here), Some(PathBuf::from(&here)));
        assert_eq!(existing_dir_of(&gone), None);
        assert_eq!(existing_dir_of("  "), None);
        let p = PathSettings { libraries: vec![here.clone(), gone.clone()], forms_dir: gone.clone(), articles_dir: here.clone(), ..Default::default() };
        assert_eq!(missing_dirs(&p), vec![gone.clone(), gone]);
    }
}
