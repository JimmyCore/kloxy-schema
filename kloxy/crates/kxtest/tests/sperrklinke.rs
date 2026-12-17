//! Ratchet of the tests: numbers that may only fall. Whoever converts a place to `kxtest` lowers the limit here too;
//! the test says to which value.
//!
//! * silent skips: `else { return }` and `if !….exists() { return }` in tests. With data missing such a test counts
//!   as passed without checking anything. Instead `kxtest::mehrzweckhalle()` etc. (fails loudly) or `expect`.
//! * own `fn copy_dir` in tests: `kxtest::copy_dir` or `kxtest::Projekt`.
//! * `set_company_dir` in tests: applies to the whole test binary, tests running at the same time disturb each other.
//!   Instead `kxcore::projdata::CompanyDirHere::enter(dir)` (applies only to the test's thread).
//! * Only the format compatibility tests may use the external schematic.
//! * Async tests wait for a state with a deadline.

use std::path::{Path, PathBuf};

/// Most silent skips in tests.
const SILENT: usize = 0;
/// Most own `fn copy_dir` in tests.
const COPY_DIR: usize = 0;
/// Most calls of `set_company_dir` in tests.
const COMPANY_GLOBAL: usize = 0;
/// Most calls `…_a3(` (tests on `Schema_A3`) outside `kxewf`.
const FOREIGN: usize = 0;

/// All test files: `crates/*/tests/**/*.rs` and `crates/*/src/**/*_tests.rs` (without `kxtest` itself).
fn test_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, only_tests: bool, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, only_tests, out);
            } else if p.extension().is_some_and(|x| x == "rs") && (!only_tests || p.file_stem().is_some_and(|s| s.to_string_lossy().ends_with("_tests"))) {
                out.push(p);
            }
        }
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    for e in std::fs::read_dir(&crates).expect("crates/").flatten() {
        if e.file_name() == "kxtest" {
            continue;
        }
        walk(&e.path().join("tests"), false, &mut out);
        walk(&e.path().join("src"), true, &mut out);
    }
    assert!(out.len() > 50, "Testdateien nicht gefunden ({} unter {})", out.len(), crates.display());
    out
}

fn silent_skips(text: &str) -> usize {
    let lines: Vec<&str> = text.lines().collect();
    let mut n = 0;
    for (i, l) in lines.iter().enumerate() {
        let l = l.trim();
        if l.contains("else { return }") || l.contains("else { return; }") {
            n += 1;
        } else if l.starts_with("if !") && [".exists()", ".is_file()", ".is_dir()"].iter().any(|k| l.contains(k)) {
            let next = lines.get(i + 1).map(|x| x.trim()).unwrap_or("");
            if (l.contains("{ return") && !l.contains("{ return Err(")) || (next.starts_with("return") && !next.starts_with("return Err(")) {
                n += 1;
            }
        }
    }
    n
}

fn tally(count: impl Fn(&str) -> usize) -> (usize, Vec<String>) {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files: Vec<(usize, String)> = test_files()
        .into_iter()
        .filter_map(|f| {
            let n = count(&std::fs::read_to_string(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display())));
            (n > 0).then(|| (n, f.strip_prefix(&crates).unwrap_or(&f).display().to_string()))
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    (files.iter().map(|f| f.0).sum(), files.iter().take(10).map(|(n, f)| format!("{n:4}  {f}")).collect())
}

fn ratchet(what: &str, limit: usize, instead: &str, count: impl Fn(&str) -> usize) {
    let (total, top) = tally(count);
    assert!(total <= limit, "{total} × {what} in Tests, erlaubt sind {limit}. {instead}. Die meisten:\n{}", top.join("\n"));
    if total < limit {
        eprintln!("{what}: {total} (Grenze in kxtest/tests/sperrklinke.rs auf {total} senken)");
    }
}

#[test]
fn silent_skips_only_go_down() {
    ratchet("stilles Überspringen", SILENT, "Fehlende Testdaten: kxtest::mehrzweckhalle()/schema_a3()/vendor() brechen laut ab", silent_skips);
}

#[test]
fn own_copy_dir_only_goes_down() {
    ratchet("eigene fn copy_dir", COPY_DIR, "Arbeitskopie: kxtest::Projekt oder kxtest::copy_dir", |t| t.matches("fn copy_dir(").count());
}

#[test]
fn global_company_dir_only_goes_down() {
    ratchet("set_company_dir", COMPANY_GLOBAL, "Eigener Firmenordner: kxcore::projdata::CompanyDirHere::enter(ordner)", |t| t.matches("set_company_dir(").count());
}

fn foreign_calls(text: &str) -> usize {
    text.lines().filter(|line| line.contains("_a3(") || line.contains("schema_a3") || line.contains("Schema_A3")).count()
}

#[test]
fn foreign_data_only_goes_down() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = test_files();
    files.extend(src_test_modules());
    files.sort();
    files.dedup();
    for file in files.into_iter().filter(|f| !f.starts_with(crates.join("kxewf"))) {
        let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        assert_eq!(foreign_calls(&text), FOREIGN, "{}: Mehrzweckhalle Nord oder ein Blatt im Speicher verwenden", file.display());
    }
}

/// Source files with a test module (`#[cfg(test)]`) and the test helpers `testutil.rs`.
fn src_test_modules() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") && (p.file_name().is_some_and(|n| n == "testutil.rs") || std::fs::read_to_string(&p).is_ok_and(|t| t.contains("#[cfg(test)]"))) {
                out.push(p);
            }
        }
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    for e in std::fs::read_dir(&crates).expect("crates/").flatten() {
        if e.file_name() != "kxtest" {
            walk(&e.path().join("src"), &mut out);
        }
    }
    out
}

#[test]
fn tests_wait_for_state_instead_of_sleeping() {
    ratchet("thread::sleep", 0, "Auf den erwarteten Zustand mit Zeitlimite warten", |t| t.matches("thread::sleep(").count());
}

#[test]
fn counting_finds_the_patterns() {
    let probe = "let Some(x) = f() else { return };\nif !p.exists() {\n    return;\n}\nif !q.is_file() { return }\nlet ok = a.exists();\n";
    assert_eq!(silent_skips(probe), 3);
    assert_eq!(silent_skips("if !p.exists() {\n    return Err(missing);\n}"), 0);
    assert_eq!(foreign_calls("kxtest::Projekt::schema_a3(tag)\nhelper_a3()\nSchema_A3.ewf"), 3);
    assert_eq!(foreign_calls("kxtest::Projekt::mehrzweckhalle(tag)"), 0);
}
