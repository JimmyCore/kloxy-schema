//! Layer direction: a workspace crate may depend only on crates in a lower layer. Read from `cargo metadata`, so an
//! upward or sideways edge in any `Cargo.toml` fails the check. A new crate needs a row here first.

use crate::util;
use std::path::Path;

/// Layers from top to bottom. Crates in the same layer do not know each other.
const LAYERS: &[(&str, &[&str])] = &[
    ("app", &["kxdesk", "kxcli"]),
    ("core", &["kxcore"]),
    ("features", &["kxadapter", "kxagents", "kxdocs", "kxplant", "kxrender"]),
    ("domain", &["kxsdk"]),
    ("format and data", &["kxewf", "kxkxp", "kxplc", "kxproject"]),
    ("output", &["kxprint"]),
    ("base", &["kxmodel", "kxcatalog", "kxai", "kxscript"]),
];

/// The shared test helper: outside the layers, only a dev-dependency and itself without workspace crates.
const TEST_HELPER: &str = "kxtest";

/// One dependency edge between workspace crates.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub from: String,
    pub to: String,
    /// `normal`, `dev` or `build`
    pub kind: String,
}

pub fn check(root: &Path) -> Result<(), String> {
    let meta = metadata(root)?;
    let (crates, edges) = read_metadata(&meta);
    let problems = violations(&crates, &edges);
    if problems.is_empty() {
        println!("{} crates, {} edges, all downward", crates.len(), edges.len());
        Ok(())
    } else {
        Err(format!("{}\nAllowed layers are in kloxy/xtask/src/layers.rs and docs/reference/architecture.md.", problems.join("\n")))
    }
}

fn metadata(root: &Path) -> Result<serde_json::Value, String> {
    let out = util::cmd("cargo").current_dir(root).args(["metadata", "--format-version", "1", "--no-deps", "--offline"]).output().map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!("cargo metadata failed: {}", String::from_utf8_lossy(&out.stderr)));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata: {e}"))
}

/// Crate name and its folder relative to the repository (`kloxy/crates/kxewf`).
pub type Member = (String, String);

/// Workspace crates with their folders, and the edges between them.
pub fn workspace(root: &Path, repo: &Path) -> Result<(Vec<Member>, Vec<Edge>), String> {
    let meta = metadata(root)?;
    let (_, edges) = read_metadata(&meta);
    let base = slash(repo);
    let mut members = Vec::new();
    for p in meta["packages"].as_array().into_iter().flatten() {
        let (Some(name), Some(manifest)) = (p["name"].as_str(), p["manifest_path"].as_str()) else { continue };
        let dir = slash(Path::new(manifest).parent().unwrap_or(Path::new("")));
        let rel = dir.strip_prefix(&base).map_or(dir.clone(), |r| r.trim_start_matches('/').to_string());
        members.push((name.to_string(), rel));
    }
    Ok((members, edges))
}

/// Lower-case path with forward slashes, for comparing paths from git and cargo on Windows.
fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// Workspace crates and the edges between them.
fn read_metadata(meta: &serde_json::Value) -> (Vec<String>, Vec<Edge>) {
    let packages = meta["packages"].as_array().cloned().unwrap_or_default();
    let crates: Vec<String> = packages.iter().filter_map(|p| p["name"].as_str().map(str::to_string)).collect();
    let mut edges = Vec::new();
    for p in &packages {
        let from = p["name"].as_str().unwrap_or_default();
        for d in p["dependencies"].as_array().into_iter().flatten() {
            let to = d["name"].as_str().unwrap_or_default();
            if crates.iter().any(|c| c == to) {
                let kind = d["kind"].as_str().unwrap_or("normal").to_string();
                edges.push(Edge { from: from.to_string(), to: to.to_string(), kind });
            }
        }
    }
    (crates, edges)
}

/// Position from the top, `None` for a crate without a layer.
fn layer_of(name: &str) -> Option<usize> {
    LAYERS.iter().position(|(_, members)| members.contains(&name))
}

/// Every broken rule as one line; empty when all edges point down.
pub fn violations(crates: &[String], edges: &[Edge]) -> Vec<String> {
    let mut out = Vec::new();
    for c in crates {
        if c != TEST_HELPER && layer_of(c).is_none() {
            out.push(format!("{c}: no layer; add it to LAYERS"));
        }
    }
    for e in edges {
        if e.from == TEST_HELPER {
            out.push(format!("{} -> {}: the test helper depends on no workspace crate", e.from, e.to));
            continue;
        }
        if e.to == TEST_HELPER {
            if e.kind != "dev" {
                out.push(format!("{} -> {}: the test helper is a dev-dependency only", e.from, e.to));
            }
            continue;
        }
        let (Some(from), Some(to)) = (layer_of(&e.from), layer_of(&e.to)) else { continue };
        if e.from == "kxproject" && matches!(e.to.as_str(), "kxai" | "kxscript" | "kxprint") {
            out.push(format!("{} -> {}: project planning must stay independent of agent, script and rendering runtimes", e.from, e.to));
        }
        if to <= from {
            let how = if to == from { "same layer" } else { "upward" };
            out.push(format!("{} ({}) -> {} ({}): {how} ({} dependency)", e.from, LAYERS[from].0, e.to, LAYERS[to].0, e.kind));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(from: &str, to: &str, kind: &str) -> Edge {
        Edge { from: from.into(), to: to.into(), kind: kind.into() }
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn point_planning_has_no_runtime_or_plc_dependency() {
        let crates = names(&["kxproject", "kxmodel", "kxcatalog", "kxplc", "kxcore", "kxscript", "kxai", "kxprint"]);
        for target in ["kxplc", "kxcore", "kxscript", "kxai", "kxprint"] {
            assert!(!violations(&crates, &[edge("kxproject", target, "normal")]).is_empty());
        }
        assert!(violations(&crates, &[edge("kxproject", "kxmodel", "normal"), edge("kxproject", "kxcatalog", "normal")]).is_empty());
    }

    #[test]
    fn downward_edges_pass() {
        let crates = names(&["kxdesk", "kxcore", "kxsdk", "kxewf", "kxmodel", "kxtest"]);
        let edges = [edge("kxdesk", "kxcore", "normal"), edge("kxcore", "kxsdk", "normal"), edge("kxsdk", "kxmodel", "normal"), edge("kxewf", "kxtest", "dev")];
        assert_eq!(violations(&crates, &edges), Vec::<String>::new());
    }

    #[test]
    fn upward_sideways_and_unknown_fail() {
        let crates = names(&["kxmodel", "kxsdk", "kxewf", "kxplc", "kxnew"]);
        let edges = [edge("kxmodel", "kxsdk", "normal"), edge("kxewf", "kxplc", "normal"), edge("kxewf", "kxsdk", "dev")];
        let v = violations(&crates, &edges);
        assert_eq!(v.len(), 4, "{v:#?}");
        assert!(v[0].starts_with("kxnew: no layer"));
        assert!(v[1].contains("upward"));
        assert!(v[2].contains("same layer"));
        assert!(v[3].contains("dev dependency"));
    }

    #[test]
    fn test_helper_only_as_dev_dependency() {
        let crates = names(&["kxsdk", "kxtest"]);
        let v = violations(&crates, &[edge("kxsdk", "kxtest", "normal"), edge("kxtest", "kxsdk", "normal")]);
        assert_eq!(v.len(), 2, "{v:#?}");
    }

    #[test]
    fn reads_edges_between_workspace_crates_only() {
        let meta = serde_json::json!({"packages": [
            {"name": "kxsdk", "dependencies": [{"name": "kxmodel", "kind": null}, {"name": "serde", "kind": null}, {"name": "kxtest", "kind": "dev"}]},
            {"name": "kxmodel", "dependencies": []},
            {"name": "kxtest", "dependencies": []}
        ]});
        let (crates, edges) = read_metadata(&meta);
        assert_eq!(crates, names(&["kxsdk", "kxmodel", "kxtest"]));
        assert_eq!(edges, vec![edge("kxsdk", "kxmodel", "normal"), edge("kxsdk", "kxtest", "dev")]);
    }
}
