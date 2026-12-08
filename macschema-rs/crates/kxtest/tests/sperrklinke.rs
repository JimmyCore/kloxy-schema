//! Sperrklinke der Tests (Testplan T2, `docs/test-plan.md`): Zahlen, die nur sinken dürfen. Wer eine Stelle auf `kxtest`
//! umstellt, senkt die Grenze hier mit; der Test sagt, auf welchen Wert.
//!
//! * stilles Überspringen: `else { return }` und `if !….exists() { return }` in Tests. Fehlen Daten, gilt so ein Test
//!   als bestanden, ohne etwas zu prüfen. Statt dessen `kxtest::mehrzweckhalle()` usw. (bricht laut ab) oder `expect`.
//! * eigene `fn copy_dir` in Tests: `kxtest::copy_dir` bzw. `kxtest::Projekt`.
//! * `set_company_dir` in Tests: gilt für das ganze Testprogramm, gleichzeitig laufende Tests stören sich. Statt dessen
//!   `mscore::projdata::CompanyDirHere::enter(ordner)` (gilt nur für den Thread des Tests).
//! * fremde Daten (Testplan T4): Testdateien ausserhalb von `msformat`, die `Schema_A3` öffnen. Fachtests laufen auf der
//!   Mehrzweckhalle Nord (`kxtest::Projekt::mehrzweckhalle`) oder einem Blatt im Speicher; `Schema_A3` bleibt der
//!   EWF-Kompatibilität in `msformat` und einzelnen, begründeten Tests (Kommentar «fremd …» an der Stelle).

use std::path::{Path, PathBuf};

/// Höchstzahl der stillen Überspringer in Tests.
const SILENT: usize = 133;
/// Höchstzahl der eigenen `fn copy_dir` in Tests.
const COPY_DIR: usize = 15;
/// Höchstzahl der Aufrufe von `set_company_dir` in Tests.
const COMPANY_GLOBAL: usize = 4;
/// Höchstzahl der Testdateien ausserhalb von `msformat`, die `Schema_A3` öffnen.
const FOREIGN_FILES: usize = 32;

/// Alle Testdateien: `crates/*/tests/**/*.rs` und `crates/*/src/**/*_tests.rs` (ohne `kxtest` selbst).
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
    ratchet("set_company_dir", COMPANY_GLOBAL, "Eigener Firmenordner: mscore::projdata::CompanyDirHere::enter(ordner)", |t| t.matches("set_company_dir(").count());
}

/// Öffnet die Datei Schema_A3 (über kxtest oder einen eigenen Pfad)?
fn opens_schema_a3(text: &str) -> bool {
    ["Projekt::schema_a3(", "kxtest::schema_a3()", "testdata/Schema_A3.ewf", "01_Elektrotechnik/Schema_A3.ewf"].iter().any(|k| text.contains(k))
}

#[test]
fn foreign_data_only_goes_down() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files: Vec<String> = test_files()
        .into_iter()
        .chain(src_test_modules())
        .filter(|f| !f.starts_with(crates.join("msformat")))
        .filter(|f| opens_schema_a3(&std::fs::read_to_string(f).unwrap_or_default()))
        .map(|f| f.strip_prefix(&crates).unwrap_or(&f).display().to_string())
        .collect();
    files.sort();
    files.dedup();
    let n = files.len();
    assert!(
        n <= FOREIGN_FILES,
        "{n} Testdateien ausserhalb von msformat öffnen Schema_A3, erlaubt sind {FOREIGN_FILES}. Fachtests auf kxtest::Projekt::mehrzweckhalle umstellen:\n{}",
        files.join("\n")
    );
    if n < FOREIGN_FILES {
        eprintln!("fremde Daten: {n} Dateien (Grenze in kxtest/tests/sperrklinke.rs auf {n} senken)");
    }
}

/// Quelldateien mit einem Testmodul (`#[cfg(test)]`) und die Testhilfen `testutil.rs`.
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
}
