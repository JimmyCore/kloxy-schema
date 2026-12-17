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
    /// the company folder the thread has until it is given another: its own, so nothing a thread writes there reaches
    /// another thread through the default folder of the profile
    pub(super) company: Option<PathBuf>,
}

static HERE_COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A company folder no other thread of the process uses (not created until something is written there).
fn own_company_dir() -> PathBuf {
    let n = HERE_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("kloxy-settings-here-{}-{n}", std::process::id())).join("Firma")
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
    own: Option<PathBuf>,
}

impl SettingsHere {
    pub fn enter() -> SettingsHere {
        let prev_company = crate::docs::projdata::replace_company_dir_here(None);
        // a folder the thread has already (nested, or `CompanyDirHere` first) stays; else it gets its own
        let own = prev_company.is_none().then(own_company_dir);
        let company = own.clone().or_else(|| prev_company.clone());
        let inherited = HERE.with(|h| h.borrow().as_ref().and_then(|sc| sc.company.clone()));
        let prev = HERE.with(|h| h.replace(Some(Scope { settings: None, file: None, legacy: None, company: own.clone().or(inherited) })));
        crate::docs::projdata::replace_company_dir_here(company);
        SettingsHere { prev, prev_company, own }
    }
}

impl Drop for SettingsHere {
    fn drop(&mut self) {
        let prev = self.prev.take();
        HERE.with(|h| *h.borrow_mut() = prev);
        crate::docs::projdata::replace_company_dir_here(self.prev_company.take());
        if let Some(own) = self.own.take() {
            if let Some(parent) = own.parent() {
                let _ = std::fs::remove_dir_all(parent);
            }
        }
    }
}

/// `Some(f(scope))` when this thread has own settings.
pub(super) fn in_scope<R>(f: impl FnOnce(&mut Scope) -> R) -> Option<R> {
    HERE.with(|h| h.borrow_mut().as_mut().map(f))
}

/// Changes where the file is (tests, special cases). `None`: `%APPDATA%\kloxy\einstellungen.json`, in a thread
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
    kxsdk::api::files::user_dir().map(|d| d.join("einstellungen.json"))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A settings file written when EWF projects still had a switch for their twin keeps its other values.
    #[test]
    fn a_file_with_a_setting_that_is_gone_is_read_without_it() {
        let dir = std::env::temp_dir().join(format!("kxcore-settings-old-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("einstellungen.json");
        std::fs::write(&file, r#"{"sheet":{"grid":5.0,"work_on_kloxy":false}}"#).unwrap();
        let s = load_from(&file).expect("read");
        assert_eq!(s.sheet.grid, 5.0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
