//! What a change can affect: the crates whose files changed and every crate that depends on them, directly or through
//! others (normal, dev and build dependencies). A crate outside this set builds and tests exactly as on main, which
//! passed, so its tests need not run again. Files whose effect is not known select everything.

use crate::layers::Edge;
use std::collections::BTreeSet;

/// Read by tests of a crate although they lie outside its folder.
const READ_BY_TESTS: &[(&str, &str)] = &[("kloxy/desktop/src/commands/registry.ts", "kxcore"), ("docs/reference/", "kxcore")];

/// Test data of every crate: a change here selects all of them.
const SHARED_DATA: &[&str] = &["marketing/demo-aufnahmen/projekt/", "kloxy/testdata/"];

/// Folders no build and no test reads.
const NO_CODE: &[&str] = &["docs/", "website/", "archiv/", "design/", "marketing/", ".github/", ".claude/", "kloxy/tools/"];

/// Tests that read the sources of every crate (ratchets); they run whenever any crate is selected.
pub const SCANS_ALL: &[(&str, &str, &str)] = &[("kxtest", "sperrklinke", ""), ("kxewf", "it", "architektur::")];

/// The parts of the check a change selects.
#[derive(Debug, PartialEq)]
pub struct Selection {
    /// `None`: all crates.
    pub crates: Option<BTreeSet<String>>,
    pub frontend: bool,
    pub xtask: bool,
    /// Why everything is selected, for the output.
    pub reason: Option<String>,
}

impl Selection {
    pub fn all(reason: &str) -> Selection {
        Selection { crates: None, frontend: true, xtask: true, reason: Some(reason.to_string()) }
    }
}

enum Touch {
    Nothing,
    Crate(String),
    Frontend,
    All,
}

/// `members`: crate name and folder relative to the repository, as `layers::workspace` gives them.
pub fn select(changed: &[String], members: &[(String, String)], edges: &[Edge]) -> Selection {
    let mut direct = BTreeSet::new();
    let mut frontend = false;
    for file in changed {
        let f = file.replace('\\', "/").to_lowercase();
        if let Some((_, c)) = READ_BY_TESTS.iter().find(|(p, _)| f.starts_with(p) && !f.ends_with(".md")) {
            direct.insert(c.to_string());
        }
        match touch(&f, members) {
            Touch::Nothing => {}
            Touch::Crate(c) => {
                direct.insert(c);
            }
            Touch::Frontend => frontend = true,
            Touch::All => return Selection::all(&format!("{file} changed")),
        }
    }
    let mut crates = direct.clone();
    let mut todo: Vec<String> = direct.into_iter().collect();
    while let Some(c) = todo.pop() {
        for e in edges.iter().filter(|e| e.to == c) {
            if crates.insert(e.from.clone()) {
                todo.push(e.from.clone());
            }
        }
    }
    Selection { crates: Some(crates), frontend, xtask: false, reason: None }
}

/// `f`: lower case with forward slashes.
fn touch(f: &str, members: &[(String, String)]) -> Touch {
    if f.ends_with(".md") {
        return Touch::Nothing;
    }
    if SHARED_DATA.iter().any(|p| f.starts_with(p)) {
        return Touch::All;
    }
    if NO_CODE.iter().any(|p| f.starts_with(p)) {
        return Touch::Nothing;
    }
    // the check itself: everything, so a wrong selection cannot pass unseen
    if f.starts_with("kloxy/xtask/") {
        return Touch::All;
    }
    // the longest folder wins: desktop/src-tauri is a crate inside the frontend folder
    if let Some((name, _)) = members.iter().filter(|(_, dir)| !dir.is_empty() && f.starts_with(&format!("{dir}/"))).max_by_key(|(_, dir)| dir.len()) {
        return Touch::Crate(name.clone());
    }
    if f.starts_with("kloxy/desktop/") {
        return Touch::Frontend;
    }
    // workspace manifest, lock file, toolchain, formatting rules, anything unknown
    Touch::All
}

#[cfg(test)]
mod tests {
    use super::*;

    fn members() -> Vec<(String, String)> {
        [
            ("kxmodel", "kloxy/crates/kxmodel"),
            ("kxewf", "kloxy/crates/kxewf"),
            ("kxsdk", "kloxy/crates/kxsdk"),
            ("kxcore", "kloxy/crates/kxcore"),
            ("kxai", "kloxy/crates/kxai"),
            ("kxdesk", "kloxy/desktop/src-tauri"),
        ]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
    }

    fn edges() -> Vec<Edge> {
        [("kxewf", "kxmodel", "normal"), ("kxsdk", "kxewf", "normal"), ("kxcore", "kxsdk", "normal"), ("kxcore", "kxai", "normal"), ("kxdesk", "kxcore", "normal"), ("kxsdk", "kxai", "dev")]
            .iter()
            .map(|(f, t, k)| Edge { from: f.to_string(), to: t.to_string(), kind: k.to_string() })
            .collect()
    }

    fn sel(files: &[&str]) -> Selection {
        select(&files.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &members(), &edges())
    }

    fn set(v: &[&str]) -> Option<BTreeSet<String>> {
        Some(v.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn a_crate_selects_itself_and_its_dependents() {
        assert_eq!(sel(&["kloxy/crates/kxsdk/src/lib.rs"]).crates, set(&["kxsdk", "kxcore", "kxdesk"]));
        assert_eq!(sel(&["kloxy/crates/kxcore/tests/it/main.rs"]).crates, set(&["kxcore", "kxdesk"]));
        assert_eq!(sel(&["kloxy/crates/kxmodel/src/lib.rs"]).crates, set(&["kxmodel", "kxewf", "kxsdk", "kxcore", "kxdesk"]));
    }

    #[test]
    fn dev_dependencies_count() {
        assert_eq!(sel(&["kloxy/crates/kxai/src/lib.rs"]).crates, set(&["kxai", "kxsdk", "kxcore", "kxdesk"]));
    }

    #[test]
    fn markdown_and_docs_select_nothing() {
        let s = sel(&["docs/plans/testing.md", "kloxy/crates/kxewf/README.md", "website/index.html", "kloxy/tools/docs.mjs"]);
        assert_eq!((s.crates, s.frontend, s.xtask), (set(&[]), false, false));
    }

    #[test]
    fn frontend_and_tauri_are_told_apart() {
        let s = sel(&["kloxy/desktop/src/app.tsx"]);
        assert_eq!((s.crates, s.frontend), (set(&[]), true));
        let s = sel(&["kloxy/desktop/src-tauri/src/main.rs"]);
        assert_eq!((s.crates, s.frontend), (set(&["kxdesk"]), false));
    }

    #[test]
    fn files_read_by_tests_select_their_reader() {
        let s = sel(&["kloxy/desktop/src/commands/registry.ts"]);
        assert_eq!((s.crates, s.frontend), (set(&["kxcore", "kxdesk"]), true));
        assert_eq!(sel(&["docs/reference/kloxy.d.ts"]).crates, set(&["kxcore", "kxdesk"]));
    }

    #[test]
    fn shared_data_tooling_and_unknown_files_select_everything() {
        for f in ["marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf/main.ewm", "kloxy/Cargo.lock", "kloxy/rust-toolchain.toml", "kloxy/xtask/src/check.rs", "somewhere/new.txt"] {
            let s = sel(&[f]);
            assert_eq!(s.crates, None, "{f}");
            assert!(s.frontend && s.xtask && s.reason.is_some(), "{f}");
        }
    }

    #[test]
    fn the_real_workspace_maps_git_paths_to_crates() {
        let (members, edges) = crate::layers::workspace(&crate::util::root(), &crate::util::repo()).expect("cargo metadata");
        assert!(members.iter().any(|(n, d)| n == "kxcore" && d == "kloxy/crates/kxcore"), "{members:?}");
        let s = select(&["kloxy/crates/kxcore/src/lib.rs".to_string()], &members, &edges);
        assert_eq!(s.crates, set(&["kxcli", "kxcore", "kxdesk"]));
        let cli = select(&["kloxy/crates/kxcli/src/main.rs".to_string()], &members, &edges);
        assert_eq!(cli.crates, set(&["kxcli"]));
        assert!(!cli.frontend);
        let s = select(&["kloxy/desktop/src-tauri/src/main.rs".to_string()], &members, &edges);
        assert_eq!(s.crates, set(&["kxdesk"]));
    }

    #[test]
    fn windows_paths_and_case_match() {
        assert_eq!(sel(&["Kloxy\\Crates\\kxcore\\src\\lib.rs"]).crates, set(&["kxcore", "kxdesk"]));
    }
}
