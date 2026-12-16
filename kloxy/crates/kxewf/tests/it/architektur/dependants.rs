//! Who knows the EWF format: the crates that list `kxewf` as a dependency. The adapter crate is the only one; the rest of
//! the code works on the kloxy model.

use std::path::{Path, PathBuf};

/// The `Cargo.toml` of every crate beside `kxewf` and of the app.
fn manifests() -> Vec<PathBuf> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&crates).expect("crates folder").flatten().map(|e| e.path().join("Cargo.toml")).filter(|p| p.is_file()).collect();
    out.push(crates.join("../desktop/src-tauri/Cargo.toml"));
    out.sort();
    out
}

/// Does the manifest `text` list `kxewf` under a dependencies table?
fn depends_on_kxewf(text: &str) -> bool {
    let mut in_dependencies = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_dependencies = line.contains("dependencies");
        } else if in_dependencies && line.split(['=', ' ', '.']).next() == Some("kxewf") {
            return true;
        }
    }
    false
}

/// The folders of the crates that depend on `kxewf`.
fn dependants() -> Vec<String> {
    let mut out = Vec::new();
    for m in manifests() {
        let text = std::fs::read_to_string(&m).unwrap_or_default();
        if !text.contains("name = \"kxewf\"") && depends_on_kxewf(&text) {
            let dir = m.parent().and_then(|d| d.canonicalize().ok()).and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()));
            out.push(dir.unwrap_or_default());
        }
    }
    out
}

#[test]
fn only_the_adapter_depends_on_kxewf() {
    let list = dependants();
    assert_eq!(list, ["kxadapter"], "only kxadapter may depend on kxewf (normal, dev and build dependencies): use the model or the adapter instead");
}

#[test]
fn the_scan_reads_dependency_tables_only() {
    assert!(depends_on_kxewf("[dependencies]\nkxewf = { path = \"../kxewf\" }\n"));
    assert!(depends_on_kxewf("[dev-dependencies]\nkxewf.workspace = true\n"));
    assert!(!depends_on_kxewf("[package]\nname = \"x\"\ndescription = \"kxewf\"\n[dependencies]\nkxmodel = { path = \"../kxmodel\" }\n"));
    assert!(!depends_on_kxewf("# kxewf = no\n[dependencies]\nkxewfx = 1\n"));
}
