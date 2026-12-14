//! Settings are read and written through the registry only: outside `kxcore/src/base/settings/` nothing opens the files of
//! the settings layers (the user's file, the company standard and profile) or the settings struct itself. The count must
//! stay 0; the storage crates below the core (kxsdk, kxdocs, kxkxp, kxadapter) are the files' own code and not scanned.

use std::path::{Path, PathBuf};

/// What opens a store of the settings. Constants of the code that companies do differently are counted by
/// `kxcore/tests/it/projekt/fixed_rules.rs`.
const STORE_HANDLES: [&str; 10] = [
    "Standard::load(",
    "Standard::try_load(",
    "CompanyProfile::load(",
    "save_new_version(",
    "load_company(",
    "save_company(",
    "settings::with(",
    "settings::current(",
    "settings::update(",
    "settings::record(",
];

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The code of a file without comments and without its test module.
fn code_of(file: &Path) -> Vec<(usize, String)> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("#[cfg(test)]") {
            break;
        }
        let code = line.split("//").next().unwrap_or("");
        out.push((n + 1, code.to_string()));
    }
    out
}

fn roots() -> Vec<PathBuf> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates folder").to_path_buf();
    vec![crates.join("kxcore/src"), crates.join("kxplant/src"), crates.join("kxagents/src"), crates.join("../desktop/src-tauri/src")]
}

/// Every place outside the settings module that opens a store of the settings.
fn offenders() -> Vec<String> {
    let mut files = Vec::new();
    for r in roots() {
        rs_files(&r, &mut files);
    }
    assert!(files.len() > 100, "the sources were not found");
    let mut found = Vec::new();
    for f in files {
        let norm = f.to_string_lossy().replace('\\', "/");
        if norm.contains("/kxcore/src/base/settings/") {
            continue;
        }
        for (n, line) in code_of(&f) {
            if let Some(h) = STORE_HANDLES.iter().find(|h| line.contains(**h)) {
                found.push(format!("{norm}:{n}: {h}"));
            }
        }
    }
    found
}

#[test]
fn nothing_outside_the_registry_opens_a_store_of_the_settings() {
    let found = offenders();
    assert!(found.is_empty(), "settings read or written outside the registry ({}):\n{}", found.len(), found.join("\n"));
}

#[test]
fn the_scan_sees_a_handle_when_there_is_one() {
    let dir = std::env::temp_dir().join(format!("kx-ratchet-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("a.rs");
    std::fs::write(&file, "fn a() { let s = Standard::load(&d); }\n// Standard::load(&d)\n#[cfg(test)]\nmod t { fn b() { Standard::load(&d); } }\n").unwrap();
    let code = code_of(&file);
    let hits: Vec<_> = code.iter().filter(|(_, l)| STORE_HANDLES.iter().any(|h| l.contains(h))).collect();
    assert_eq!(hits.len(), 1, "one real call, the comment and the test module do not count");
    let _ = std::fs::remove_dir_all(&dir);
}
