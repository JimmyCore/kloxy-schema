//! Where the settings file is, per process or per thread, and reading and writing it.

use super::Settings;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub(super) static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);
pub(super) static LEGACY: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Settings of one thread ([`SettingsHere`]): state and locations apply only there.
pub(super) struct Scope {
    pub(super) settings: Option<Settings>,
    pub(super) file: Option<PathBuf>,
    pub(super) legacy: Option<PathBuf>,
}

thread_local! {
    pub(super) static HERE: std::cell::RefCell<Option<Scope>> = const { std::cell::RefCell::new(None) };
}

/// Own settings for this thread while the guard lives: starts with the defaults, without a file and without an old
/// `app.ron` (until `set_file`/`set_legacy_file` in the same thread); the company folder from the settings also applies only
/// here. Afterwards the previous state applies again. Like [`crate::projdata::CompanyDirHere`]: this way tests change settings
/// while other tests run at the same time in the same process (one test binary per crate).
///
/// ```ignore
/// let _settings = kxcore::settings::SettingsHere::enter();
/// kxcore::settings::update(&json!({ "sheet": { "grid": 25.0 } })).unwrap(); // only this test sees it
/// ```
pub struct SettingsHere {
    prev: Option<Scope>,
    prev_company: Option<PathBuf>,
}

impl SettingsHere {
    pub fn enter() -> SettingsHere {
        let prev = HERE.with(|h| h.replace(Some(Scope { settings: None, file: None, legacy: None })));
        let prev_company = crate::docs::projdata::replace_company_dir_here(None);
        crate::docs::projdata::replace_company_dir_here(prev_company.clone());
        SettingsHere { prev, prev_company }
    }
}

impl Drop for SettingsHere {
    fn drop(&mut self) {
        let prev = self.prev.take();
        HERE.with(|h| *h.borrow_mut() = prev);
        crate::docs::projdata::replace_company_dir_here(self.prev_company.take());
    }
}

/// `Some(f(scope))` when this thread has own settings.
pub(super) fn in_scope<R>(f: impl FnOnce(&mut Scope) -> R) -> Option<R> {
    HERE.with(|h| h.borrow_mut().as_mut().map(f))
}

/// Changes where the file is (tests, special cases). `None`: `%APPDATA%\SchemaGPT\einstellungen.json`, in a thread
/// with [`SettingsHere`] no file.
pub fn set_file(file: Option<PathBuf>) {
    let Some(file) = in_scope(|sc| sc.file = file.clone()).map_or(Some(file), |_| None) else { return };
    *FILE.lock().unwrap_or_else(|e| e.into_inner()) = file;
}

/// Changes where the old `app.ron` is (tests). `None`: `%APPDATA%\Schema-Editor\data\app.ron`, in a thread with
/// [`SettingsHere`] none.
pub fn set_legacy_file(file: Option<PathBuf>) {
    let Some(file) = in_scope(|sc| sc.legacy = file.clone()).map_or(Some(file), |_| None) else { return };
    *LEGACY.lock().unwrap_or_else(|e| e.into_inner()) = file;
}

/// The settings file, when there is a user folder.
pub fn settings_file() -> Option<PathBuf> {
    if let Some(f) = in_scope(|sc| sc.file.clone()) {
        return f;
    }
    if let Some(f) = FILE.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Some(f);
    }
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("SchemaGPT").join("einstellungen.json"))
}

pub(super) fn legacy_file() -> Option<PathBuf> {
    if let Some(f) = in_scope(|sc| sc.legacy.clone()) {
        return f;
    }
    if let Some(f) = LEGACY.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Some(f);
    }
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Schema-Editor").join("data").join("app.ron"))
}

/// Reads the file: `None` when it is missing or broken (then the defaults or the import apply).
pub fn load_from(file: &Path) -> Option<Settings> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut s: Settings = serde_json::from_str(&text).ok()?;
    s.sanitize();
    Some(s)
}

/// Writes the file: temporary file, then rename. The folder is created when needed.
pub fn save_to(file: &Path, s: &Settings) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{} nicht beschreibbar: {e}", tmp.display()))?;
    std::fs::rename(&tmp, file).map_err(|e| format!("{} nicht ersetzbar: {e}", file.display()))
}
