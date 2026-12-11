//! A library of symbol definitions: a folder `<name>.kxl` with one `<id>.kxsym` file per symbol (see
//! [`crate::symbol`]). It sits next to the library of symbol files of another format (`<name>.ewl`) and is read first:
//! a definition wins over a symbol file of the same name.

use kxmodel::symbol::SymbolDefinition;
use std::path::{Path, PathBuf};

/// Extension of the folder of a library of definitions.
pub const EXTENSION: &str = "kxl";

/// The folder of definitions that belongs to the library `other` (`Firma Elektro.ewl` gives `Firma Elektro.kxl`).
pub fn twin_of(other: &Path) -> PathBuf {
    other.with_extension(EXTENSION)
}

/// A symbol id as the name of a file: one path part, no separator, no drive, no `..`.
fn is_name(id: &str) -> bool {
    !id.is_empty() && id != "." && id != ".." && !id.contains(['/', '\\', ':', '\0']) && id.trim() == id
}

/// A folder of symbol definitions; it need not exist yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Library {
    pub dir: PathBuf,
}

impl Library {
    pub fn new(dir: &Path) -> Library {
        Library { dir: dir.to_path_buf() }
    }

    /// The library of definitions next to the symbol library `other`.
    pub fn twin_of(other: &Path) -> Library {
        Library::new(&twin_of(other))
    }

    fn file(&self, id: &str) -> Option<PathBuf> {
        is_name(id).then(|| self.dir.join(format!("{id}.{}", crate::symbol::EXTENSION)))
    }

    /// The ids of the definitions, sorted.
    pub fn ids(&self) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let ext = p.extension()?.to_str()?;
                (p.is_file() && ext.eq_ignore_ascii_case(crate::symbol::EXTENSION)).then(|| p.file_stem().map(|s| s.to_string_lossy().to_string())).flatten()
            })
            .collect();
        out.sort();
        out
    }

    /// The definition `id`: `None` when the library has none of that name, an error when its file cannot be read.
    pub fn get(&self, id: &str) -> Option<Result<SymbolDefinition, String>> {
        let path = self.file(id)?;
        path.is_file().then(|| crate::symbol::load(&path).map_err(|e| format!("{}: {e}", path.display())))
    }

    /// Writes `def` under its id; a definition of that id is replaced.
    pub fn put(&self, def: &SymbolDefinition) -> Result<(), String> {
        let path = self.file(&def.id).ok_or_else(|| format!("«{}» ist kein Name für ein Symbol.", def.id))?;
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        crate::io::write_if_changed(&path, &crate::symbol::to_text(def)).map(|_| ()).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Takes the definition `id` away; whether there was one.
    pub fn remove(&self, id: &str) -> Result<bool, String> {
        let Some(path) = self.file(id) else { return Ok(false) };
        if !path.is_file() {
            return Ok(false);
        }
        std::fs::remove_file(&path).map(|_| true).map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxmodel::{Family, Role};

    fn def(id: &str) -> SymbolDefinition {
        SymbolDefinition { id: id.into(), name: format!("Symbol {id}"), role: Role::Main, family: Family::new("Ger_M"), device: true, frame: [-10.0, -10.0, 20.0, 20.0], ..Default::default() }
    }

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kxkxp-library-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_folder_of_definitions_sits_next_to_the_symbol_library() {
        assert_eq!(twin_of(Path::new("C:/firma/Symbole/Firma Elektro.ewl")), Path::new("C:/firma/Symbole/Firma Elektro.kxl"));
        assert_eq!(Library::twin_of(Path::new("a/B.ewl")).dir, Path::new("a/B.kxl"));
    }

    #[test]
    fn definitions_are_put_listed_read_and_removed() {
        let dir = temp("roundtrip");
        let lib = Library::new(&dir.join("L.kxl"));
        assert!(lib.ids().is_empty() && lib.get("FEM001").is_none(), "a folder that does not exist is empty");
        lib.put(&def("FEM002")).unwrap();
        lib.put(&def("FEM001")).unwrap();
        assert_eq!(lib.ids(), ["FEM001", "FEM002"]);
        assert_eq!(lib.get("FEM001").unwrap().unwrap(), def("FEM001"));
        let mut again = def("FEM001");
        again.name = "Other".into();
        lib.put(&again).unwrap();
        assert_eq!(lib.get("FEM001").unwrap().unwrap().name, "Other", "a definition of the same id is replaced");
        assert_eq!(lib.remove("FEM001"), Ok(true));
        assert_eq!(lib.remove("FEM001"), Ok(false));
        assert!(lib.get("FEM001").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_name_that_leaves_the_folder_is_refused_and_a_damaged_file_is_named() {
        let dir = temp("names");
        let lib = Library::new(&dir);
        for bad in ["../x", "a/b", "a\\b", "C:x", "..", "", " x"] {
            assert!(lib.put(&def(bad)).is_err(), "{bad:?}");
            assert!(lib.get(bad).is_none(), "{bad:?}");
            assert_eq!(lib.remove(bad), Ok(false), "{bad:?}");
        }
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("BAD.kxsym"), "{").unwrap();
        let e = lib.get("BAD").unwrap().unwrap_err();
        assert!(e.contains("BAD.kxsym") && e.contains("Kein Symbol"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
