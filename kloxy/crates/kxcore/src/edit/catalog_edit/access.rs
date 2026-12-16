//! Who saves and where the catalog lives.

use crate::plant::principle::catalog_dir;
use kxcatalog::Author;
use std::path::{Path, PathBuf};

/// Who saves (name in the change log): the person signed in, else the account the program runs under.
pub fn author() -> Author {
    let who = crate::users::author();
    if !who.trim().is_empty() {
        return Author(who);
    }
    Author(std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "kloxy.ai".into()))
}

pub(crate) fn dir_or_default(dir: Option<&Path>) -> PathBuf {
    dir.filter(|d| !d.as_os_str().is_empty()).map(Path::to_path_buf).unwrap_or_else(catalog_dir)
}
