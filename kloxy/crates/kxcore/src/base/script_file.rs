//! Bounded reads of named company scripts and their bindings.
use std::path::{Path, PathBuf};
pub(crate) fn file(dir: &Path, name: &str, ext: &str) -> Result<PathBuf, String> {
    if name.is_empty() || name.len() > 100 || name.trim() != name || !name.chars().all(|c| c.is_alphanumeric() || " -_".contains(c)) {
        return Err("Name aus Buchstaben, Zahlen, Leerzeichen, - und _ angeben.".into());
    }
    let path = dir.join(format!("{name}.{ext}"));
    if path.is_symlink() {
        return Err("Keine Verknüpfungen im Firmenordner verwenden.".into());
    }
    Ok(path)
}

pub(crate) fn read(path: &Path) -> Result<String, String> {
    let meta = path.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > 512 * 1024 {
        return Err("Datei fehlt oder ist grösser als 512 KiB.".into());
    }
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}
