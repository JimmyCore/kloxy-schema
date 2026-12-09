//! Ratchet of the tests: numbers that may only fall. Whoever converts a place to `kxtest` lowers the limit here too;
//! the test says to which value.
//!
//! * silent skips: `else { return }` and `if !….exists() { return }` in tests. With data missing such a test counts
//!   as passed without checking anything. Instead `kxtest::mehrzweckhalle()` etc. (fails loudly) or `expect`.
//! * own `fn copy_dir` in tests: `kxtest::copy_dir` or `kxtest::Projekt`.
//! * `set_company_dir` in tests: applies to the whole test binary, tests running at the same time disturb each other.
//!   Instead `kxcore::projdata::CompanyDirHere::enter(dir)` (applies only to the test's thread).
//! * foreign data: places outside `kxewf` that open `Schema_A3`. Domain tests run on Mehrzweckhalle Nord
//!   (`kxtest::Projekt::mehrzweckhalle`) or a sheet in memory; `Schema_A3` stays for EWF compatibility in `kxewf` and
//!   single justified tests (comment "fremd …" at the place). A helper that opens `Schema_A3` is named `…_a3`
//!   (`open_a3`, `setup_a3`); every call `…_a3(` is counted, about one test per call.

use std::path::{Path, PathBuf};

/// Most silent skips in tests.
const SILENT: usize = 129;
/// Most own `fn copy_dir` in tests.
const COPY_DIR: usize = 12;
/// Most calls of `set_company_dir` in tests.
const COMPANY_GLOBAL: usize = 2;
/// Most calls `…_a3(` (tests on `Schema_A3`) outside `kxewf`.
const FOREIGN: usize = 296;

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
            if l.contains("{ return") || next.starts_with("return") {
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
            let n = count(&std::fs::read_to_string(&f).unwrap_or_default());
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

const A3_PATHS: [&str; 2] = ["testdata/Schema_A3.ewf", "01_Elektrotechnik/Schema_A3.ewf"];

/// Calls `…_a3(` (without the definition `fn …_a3(`) and paths to Schema_A3: about the number of tests on foreign data.
fn foreign_calls(text: &str) -> usize {
    let calls = text.match_indices("_a3(").filter(|(i, _)| !defines(text, *i)).count();
    calls + A3_PATHS.iter().map(|p| text.matches(p).count()).sum::<usize>()
}

/// Is the `_a3(` at `i` the definition `fn name_a3(`?
fn defines(text: &str, i: usize) -> bool {
    let start = text[..i].rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |k| k + 1);
    text[..start].trim_end().ends_with("fn")
}

/// Functions that open Schema_A3 or call a helper `…_a3` without being named `…_a3` themselves and without being a
/// test (they hide the foreign data from counting: 26 tests through `Fx::new` would count once).
fn hidden_a3(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let calls = text.match_indices("_a3(").map(|m| m.0).filter(|i| !defines(text, *i));
    let hits = calls.chain(A3_PATHS.iter().flat_map(|p| text.match_indices(p).map(|m| m.0)));
    for i in hits {
        let Some(f) = text[..i].rfind("fn ") else { continue };
        let name: String = text[f + 3..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let attrs: Vec<&str> = text[..f].lines().rev().take(4).collect();
        let is_test = attrs.iter().any(|l| l.trim_start().starts_with("#[test]"));
        if !name.ends_with("_a3") && !is_test {
            out.push(name);
        }
    }
    out
}

#[test]
fn foreign_data_only_goes_down() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = test_files();
    files.extend(src_test_modules());
    files.sort();
    files.dedup();
    files.retain(|f| !f.starts_with(crates.join("kxewf")));
    let mut total = 0;
    let mut top: Vec<(usize, String)> = Vec::new();
    let mut hidden: Vec<String> = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        let rel = f.strip_prefix(&crates).unwrap_or(f).display().to_string();
        let n = foreign_calls(&text);
        total += n;
        if n > 0 {
            top.push((n, rel.clone()));
        }
        hidden.extend(hidden_a3(&text).into_iter().map(|h| format!("{rel}: fn {h}")));
    }
    assert!(hidden.is_empty(), "Hilfen, die Schema_A3 öffnen, heissen …_a3 (sonst zählt die Sperrklinke ihre Tests nicht):\n{}", hidden.join("\n"));
    top.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let list: Vec<String> = top.iter().take(15).map(|(n, f)| format!("{n:4}  {f}")).collect();
    assert!(total <= FOREIGN, "{total} Aufrufe auf Schema_A3 ausserhalb von kxewf, erlaubt sind {FOREIGN}. Fachtests auf kxtest::Projekt::mehrzweckhalle umstellen. Die meisten:\n{}", list.join("\n"));
    if total < FOREIGN {
        eprintln!("fremde Daten: {total} Aufrufe (Grenze in kxtest/tests/sperrklinke.rs auf {total} senken)");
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
fn counting_finds_the_patterns() {
    let probe = "let Some(x) = f() else { return };\nif !p.exists() {\n    return;\n}\nif !q.is_file() { return }\nlet ok = a.exists();\n";
    assert_eq!(silent_skips(probe), 3);
    let a3 = "fn open_a3(tag: &str) -> P {\n    kxtest::Projekt::schema_a3(tag)\n}\n#[test]\nfn t() {\n    let p = open_a3(\"x\");\n    let q = open_a3(\"y\");\n}\n";
    assert_eq!(foreign_calls(a3), 3, "zwei Aufrufe und die Hilfe selbst, nicht die Definition");
    assert!(hidden_a3(a3).is_empty());
    assert_eq!(hidden_a3("fn open(tag: &str) -> P {\n    kxtest::Projekt::schema_a3(tag)\n}\n"), vec!["open".to_string()]);
    assert_eq!(hidden_a3("fn new(n: &str) -> Fx {\n    let p = setup_a3(n);\n}\n"), vec!["new".to_string()], "auch wer eine Hilfe _a3 ruft");
}
