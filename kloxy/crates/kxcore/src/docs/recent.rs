//! Recently opened projects: the list in the user folder (`%APPDATA%\SchemaGPT\zuletzt.json`).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// A recently opened project.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Recent {
    pub path: String,
    pub name: String,
    /// time of opening (Unix seconds)
    pub when: u64,
    /// the folder or file still exists
    #[serde(default, skip_deserializing)]
    pub exists: bool,
}

const RECENT_MAX: usize = 12;
static RECENT_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Changes where the list is kept, for tests and special cases (`None`: `%APPDATA%\SchemaGPT\zuletzt.json`).
pub fn set_recent_file(file: Option<PathBuf>) {
    *RECENT_FILE.lock().unwrap_or_else(|e| e.into_inner()) = file;
}

fn recent_file() -> Option<PathBuf> {
    if let Some(f) = RECENT_FILE.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Some(f);
    }
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("SchemaGPT").join("zuletzt.json"))
}

fn same_path(a: &str, b: &str) -> bool {
    let n = |s: &str| s.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    n(a) == n(b)
}

/// Reads the list from `file` (newest first); a missing or broken file gives an empty list.
pub fn recent_read(file: &Path) -> Vec<Recent> {
    let mut v: Vec<Recent> = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    v.truncate(RECENT_MAX);
    for r in &mut v {
        r.exists = Path::new(&r.path).exists();
    }
    v
}

fn recent_write(file: &Path, list: &[Recent]) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let tmp = file.with_extension("json.tmp");
    let data = serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, data).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, file).map_err(|e| format!("{}: {e}", file.display()))
}

/// Puts `path` at the start of the list in `file` (duplicates disappear, at most twelve stay).
pub fn recent_add_to(file: &Path, path: &Path, now: u64) -> Result<(), String> {
    let p = path.display().to_string();
    let mut list: Vec<Recent> = recent_read(file);
    list.retain(|r| !same_path(&r.path, &p));
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| p.clone());
    list.insert(0, Recent { path: p, name, when: now, exists: true });
    list.truncate(RECENT_MAX);
    recent_write(file, &list)
}

/// Takes an entry out of the list in `file` (`None`: clear the whole list).
pub fn recent_remove_from(file: &Path, path: Option<&str>) -> Result<(), String> {
    let mut list = recent_read(file);
    match path {
        Some(p) => list.retain(|r| !same_path(&r.path, p)),
        None => list.clear(),
    }
    recent_write(file, &list)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn recent_list() -> Vec<Recent> {
    recent_file().map(|f| recent_read(&f)).unwrap_or_default()
}

/// Remembers an opened project. Paths in the temp folder (tests, drafts) are left out, unless
/// the list location is set explicitly. Errors do not matter and stay silent.
pub fn recent_add(path: &Path) {
    let explicit = RECENT_FILE.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    if !explicit && (path.starts_with(std::env::temp_dir()) || in_dev_tree(path)) {
        return;
    }
    if let Some(f) = recent_file() {
        let _ = recent_add_to(&f, path, unix_now());
    }
}

/// Is `path` in the test data or the build folder of the source tree (tests, working copies while developing)? Those
/// do not belong in the user's list.
fn in_dev_tree(path: &Path) -> bool {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let Ok(p) = path.canonicalize() else { return false };
    ["testdata", "target"].iter().any(|d| root.join(d).canonicalize().is_ok_and(|b| p.starts_with(b)))
}

pub fn recent_remove(path: Option<&str>) -> Result<(), String> {
    match recent_file() {
        Some(f) => recent_remove_from(&f, path),
        None => Ok(()),
    }
}
