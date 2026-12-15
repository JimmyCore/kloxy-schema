//! Import target: which library receives the symbols, and whether it may be written.

use super::source::Source;
use crate::docs::projdata::company_dir;
use crate::edit::symbol_edit::same_path;
use kxewf::symio;
use kxmodel::library::Library;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Where to: a library (created if it does not exist), optionally a group in it.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ImportTarget {
    /// Folder of the library; just a name: `<company>/Symbole/<name>.ewl`; empty: new library named after the source
    pub library: String,
    /// Group (code) of the target library; empty: the groups of the source
    pub group: String,
    pub group_name: String,
}

/// May symbols be imported here? Base libraries outside `<company>/Symbole` are read-only.
pub fn is_writable(root: &Path) -> bool {
    writable(root).is_ok()
}

fn writable(root: &Path) -> Result<(), String> {
    if !root.join("_index.txt").is_file() {
        return Ok(());
    }
    let symbols = company_dir().join("Symbole");
    let inside = match (root.canonicalize(), symbols.canonicalize()) {
        (Ok(r), Ok(s)) => r.starts_with(s),
        _ => root.starts_with(&symbols),
    };
    let base = crate::base::symbols::library_paths().iter().any(|p| same_path(p, root));
    if base && !inside {
        return Err(format!("{} ist eine Grundbibliothek und nur lesbar: eine Firmenbibliothek oder eine neue wählen.", root.display()));
    }
    Ok(())
}

/// Target of a source: folder, new?, sector.
pub(super) fn target_of(target: &ImportTarget, src: &Source) -> Result<(PathBuf, bool, (String, String)), String> {
    let root = match target.library.trim() {
        "" => {
            let base: String = src.name.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
            let base = if base.trim().is_empty() { "Import".to_string() } else { base.trim().to_string() };
            let dir = company_dir().join("Symbole");
            // a new library: never mix into an existing one
            (1..).map(|k| if k == 1 { dir.join(format!("{base}.ewl")) } else { dir.join(format!("{base} {k}.ewl")) }).find(|p| !p.exists()).unwrap_or_else(|| dir.join(format!("{base}.ewl")))
        }
        l if !l.contains(['/', '\\']) => {
            let l = l.strip_suffix(".ewl").unwrap_or(l).trim();
            if l.is_empty() || l.contains([':', '*', '?', '"', '<', '>', '|']) || l.starts_with('.') {
                return Err(format!("„{l}“ taugt nicht als Name einer Bibliothek."));
            }
            company_dir().join("Symbole").join(format!("{l}.ewl"))
        }
        l => PathBuf::from(l),
    };
    writable(&root)?;
    let new = !root.join("_index.txt").is_file();
    let first = src.symbols.first().map(|s| s.sector.clone()).unwrap_or(("SY".into(), String::new()));
    let sector = if new {
        (first.0.clone(), if first.1.is_empty() { src.name.clone() } else { first.1.clone() })
    } else {
        let have = symio::read_sectors(&root);
        let lib = Library::open(&root);
        have.iter()
            .find(|s| s.0 == first.0)
            .cloned()
            .or_else(|| lib.sectors.first().map(|s| (s.code.clone(), s.name.clone())))
            .or_else(|| have.first().cloned())
            .ok_or_else(|| format!("Die Bibliothek {} hat keinen Sektor.", root.display()))?
    };
    Ok((root, new, sector))
}
