//! Where the symbol libraries are: settings, old settings, default folder and the company folder.

use kxsdk::api::symbols::libs;
use std::path::{Path, PathBuf};

/// Library of a symbol in words, without an own name: the folder name without `.ewl`; the shipped one is called
/// «Grundsymbole» (`libs::default_name`).
pub fn library_label(path: &Path) -> String {
    libs::default_name(path)
}

/// Folder of the symbols in the company folder (libraries, `ports.json`, `einordnung.json`).
pub fn company_symbols_dir() -> PathBuf {
    crate::base::settings::company_dir().join("Symbole")
}

/// Library paths of the old settings (read only) and the default folder.
pub fn library_paths() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut add = |p: PathBuf| {
        if p.join("_index.txt").exists() && !out.iter().any(|q| same_dir(q, &p)) {
            out.push(p);
        }
    };
    // first the libraries of the settings, then what is found in the old `app.ron` and the default folder
    for p in crate::base::settings::libraries() {
        add(p);
    }
    if let Some(app) = std::env::var_os("APPDATA") {
        let ron = Path::new(&app).join("Schema-Editor").join("data").join("app.ron");
        if let Ok(text) = std::fs::read_to_string(&ron) {
            let mut rest = text.as_str();
            while let Some(i) = rest.find(".ewl") {
                let before = &rest[..i + 4];
                let start = before.rfind('"').map(|k| k + 1).unwrap_or(0);
                let mut p = before[start..].to_string();
                while p.contains("\\\\") {
                    p = p.replace("\\\\", "\\");
                }
                add(PathBuf::from(p));
                rest = &rest[i + 4..];
            }
        }
    }
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Ok(e) = std::env::current_exe() {
        starts.push(e);
    }
    if let Ok(c) = std::env::current_dir() {
        starts.push(c);
    }
    'outer: for s in starts {
        for anc in s.ancestors() {
            for rel in ["vendor/ewf/referenz/MacSchema_Data/Symbols.ewl", "MacSchema_Data/Symbols.ewl"] {
                let p = anc.join(rel);
                if p.join("_index.txt").exists() {
                    add(p);
                    break 'outer;
                }
            }
        }
    }
    // the libraries of the company folder (`company_libraries`): the own electrical library («Firma Elektro», created at
    // program start, `ensure_own_libraries`), those of the symbol editor, imported ones, an old box library … They come
    // after the chosen libraries because the first library decides the form and article folders; when looking up, the
    // own ones still win (`is_own_library`)
    let company = crate::base::settings::company_dir();
    let plc = kxsdk::api::library::plc::library_root(&company);
    for p in company_libraries(&company) {
        if !same_dir(&p, &plc) {
            add(p);
        }
    }
    // the PLC symbols generated from manufacturer data last (`plc.place` creates them on first use): the first library
    // decides the form folder, so it must not be the generated one
    if plc.join("_index.txt").exists() && !out.iter().any(|q| same_dir(q, &plc)) {
        out.push(plc);
    }
    out
}

/// All libraries (`*.ewl` with `_index.txt`) in `<company>/Symbole`: the own electrical library first, then the rest
/// by name. So every library the symbol editor or an import creates there stays loaded after a restart without
/// having to be listed in the settings.
pub fn company_libraries(company: &Path) -> Vec<PathBuf> {
    let electro = own_electro_library(company);
    let mut rest: Vec<PathBuf> = std::fs::read_dir(company.join("Symbole"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|e| e.eq_ignore_ascii_case("ewl")).unwrap_or(false) && p.join("_index.txt").is_file() && *p != electro)
        .collect();
    rest.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default());
    let mut out = Vec::new();
    if electro.join("_index.txt").is_file() {
        out.push(electro);
    }
    out.extend(rest);
    out
}

/// Folder of the own electrical library in the company folder.
pub fn own_electro_library(company: &Path) -> PathBuf {
    company.join("Symbole").join(format!("{}.ewl", kxsdk::api::library::electrical::LIB_NAME))
}

/// At program start: writes the own electrical library into the company folder (renews the own symbols, leaves
/// symbols someone added). Errors (read-only folder) are silent: what is already there applies.
pub fn ensure_own_libraries() {
    let _ = kxsdk::api::library::electrical::create_electro_library(&crate::base::settings::company_dir(), kxadapter::ewf::write_library);
}

/// Does the symbol (or library) belong to an own one: in the company folder or a «Firma …». Without a setting these
/// win when looking up and in the search.
pub fn is_own_library(path: &Path) -> bool {
    path.starts_with(company_symbols_dir()) || libs::key_of(path).starts_with("firma")
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every library in the company folder is found, the own electrical library first.
    #[test]
    fn company_libraries_finds_every_library() {
        let dir = std::env::temp_dir().join(format!("kxcore-firmenlibs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let sym = dir.join("Symbole");
        for name in ["Zeta.ewl", "Firma HLK.ewl", &format!("{}.ewl", kxsdk::api::library::electrical::LIB_NAME), "ohne Index.ewl", "Ordner"] {
            std::fs::create_dir_all(sym.join(name)).unwrap();
        }
        for name in ["Zeta.ewl", "Firma HLK.ewl", &format!("{}.ewl", kxsdk::api::library::electrical::LIB_NAME), "Ordner"] {
            std::fs::write(sym.join(name).join("_index.txt"), "SECTORS 0\nEND\nEOF\n").unwrap();
        }
        let names: Vec<String> = company_libraries(&dir).iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(names, ["Firma Elektro.ewl", "Firma HLK.ewl", "Zeta.ewl"]);
        assert!(company_libraries(&dir.join("gibt-es-nicht")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
