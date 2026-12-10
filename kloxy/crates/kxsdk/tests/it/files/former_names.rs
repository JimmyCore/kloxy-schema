//! The former product name appears only where data stored under it is taken over.

use std::path::{Path, PathBuf};

/// Files that read former names to take their data over (relative to `kloxy/`, with `/`).
const ALLOWED: [&str; 5] =
    ["crates/kxsdk/src/files.rs", "crates/kxsdk/tests/it/files/takeover.rs", "crates/kxsdk/tests/it/files/former_names.rs", "crates/kxai/src/secrets.rs", "crates/kxewf/src/session/branding.rs"];

/// Further files that may name the former app identifier (the WebView data of the app is moved once).
const ALLOWED_APP: [&str; 1] = ["desktop/src-tauri/src/startup.rs"];

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let rd = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if !["target", "node_modules", "dist", "gen", ".git"].contains(&name.as_str()) {
                walk(&p, out);
            }
        } else if ["rs", "ts", "tsx", "json", "toml", "mjs", "js", "css", "html"].iter().any(|x| name.ends_with(&format!(".{x}"))) && name != "package-lock.json" {
            out.push(p);
        }
    }
}

#[test]
fn the_former_name_is_only_read_to_take_data_over() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in ["crates", "desktop/src", "desktop/src-tauri", "desktop/package.json", "tools", "xtask"] {
        let p = root.join(dir);
        if p.is_file() {
            files.push(p);
        } else {
            walk(&p, &mut files);
        }
    }
    assert!(files.len() > 500, "source files not found under {}", root.display());
    let mut found = Vec::new();
    for f in &files {
        let rel = f.strip_prefix(&root).unwrap_or(f).to_string_lossy().replace('\\', "/");
        if ALLOWED.contains(&rel.as_str()) || ALLOWED_APP.contains(&rel.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{rel}: {e}"));
        if text.to_lowercase().contains("schemagpt") {
            found.push(rel);
        }
    }
    assert!(found.is_empty(), "former product name outside the takeover: {found:#?}");
}
