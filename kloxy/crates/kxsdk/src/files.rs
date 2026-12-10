//! Where kloxy keeps its files: the user folder, the company profile and the companion file and folder beside a
//! schematic. Data stored under a former product name is moved to the current name the first time it is asked for;
//! [`former`] is the only place that knows those names.

use std::path::{Path, PathBuf};

/// The user folder in `%APPDATA%`: settings, recent projects, AI tasks and providers, the default company folder.
pub const USER_DIR: &str = "kloxy";
/// The company profile in a company folder.
pub const COMPANY_FILE: &str = "kloxy-firma.json";
/// Extension of the companion file and folder of a schematic (`<Name>.kx.json`, `<Name>.kx/`).
const COMPANION: &str = "kx";

/// Names of former versions, read only to take their data over.
pub mod former {
    /// The user folder in `%APPDATA%`.
    pub const USER_DIR: &str = "SchemaGPT";
    /// The company profile.
    pub const COMPANY_FILE: &str = "schemagpt-firma.json";
    /// Extensions of the companion file, newest first (`<Name>.schemagpt.json`, `<Name>.kloxy.json`).
    pub const COMPANION_FILES: [&str; 2] = ["schemagpt.json", "kloxy.json"];
    /// Extension of the companion folder (`<Name>.schemagpt/`).
    pub const COMPANION_DIR: &str = "schemagpt";
    /// The company's article list before the catalog took it over.
    pub const PRICE_LIST: &str = "schemagpt-preise.csv";
}

/// Moves `old` to `new` when only `old` exists. A failed move leaves both as they are: the caller then works with
/// `new` and the old data stays where it was.
pub fn take_over(old: &Path, new: &Path) {
    if !new.exists() && old.exists() {
        let _ = std::fs::rename(old, new);
    }
}

/// `%APPDATA%\kloxy`; the folder of the former name moves here while this one does not exist yet.
pub fn user_dir() -> Option<PathBuf> {
    Some(user_dir_in(Path::new(&std::env::var_os("APPDATA")?)))
}

/// The user folder below `appdata`, taking over the folder of the former name.
pub fn user_dir_in(appdata: &Path) -> PathBuf {
    let dir = appdata.join(USER_DIR);
    take_over(&appdata.join(former::USER_DIR), &dir);
    dir
}

/// The company profile in `company`; the file of the former name is renamed on first access.
pub fn company_file(company: &Path) -> PathBuf {
    let file = company.join(COMPANY_FILE);
    take_over(&company.join(former::COMPANY_FILE), &file);
    file
}

/// `<parent>/<Name>.kx.json` for `<parent>/<Name>.ewf`; a document keeps its whole file name (`Blatt.ewd.kx.json`).
pub fn companion_file(schema: &Path) -> PathBuf {
    let stem = file_name(schema);
    let stem = stem.trim_end_matches(".ewf");
    let dir = schema.parent().unwrap_or(Path::new("."));
    let file = dir.join(format!("{stem}.{COMPANION}.json"));
    for old in former::COMPANION_FILES {
        take_over(&dir.join(format!("{stem}.{old}")), &file);
    }
    file
}

/// `<parent>/<Name>.kx/` beside `<Name>.ewf` or `<Name>.ewd`: locks, page folders, versions, revisions.
pub fn companion_dir(schema: &Path) -> PathBuf {
    let stem = file_name(schema);
    let stem = stem.trim_end_matches(".ewf").trim_end_matches(".ewd");
    let dir = schema.parent().unwrap_or(Path::new("."));
    let folder = dir.join(format!("{stem}.{COMPANION}"));
    take_over(&dir.join(format!("{stem}.{}", former::COMPANION_DIR)), &folder);
    folder
}

fn file_name(schema: &Path) -> String {
    schema.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Schema".into())
}
