//! Sperrklinke der Etappe E1 (`docs/kloxy-engine-plan.md`): Die Fachlogik fragt das Modell (`msformat::model`,
//! `kxmodel`), nicht die Rohzeilen eines EWF-Blatts. Rohzugriffe heissen darum `raw_get`, `raw_nums`, `raw_int`,
//! `raw_kind`, `raw_set_nums`, und dieser Test zählt sie ausserhalb von `msformat`. Die Zahl darf nur sinken: wer eine
//! Stelle auf das Modell umstellt, senkt `LIMIT` hier mit. Ziel der Etappe: 0.

use std::path::{Path, PathBuf};

/// Höchstzahl der Rohzugriffe im Programmcode der Crates über `msformat` (ohne Tests und Proben).
const LIMIT: usize = 264;

/// Die Fachlogik über dem Format.
const LOGIC: [&str; 3] = ["msproject/src", "mscore/src", "../desktop/src-tauri/src"];

/// Höchstzahl der Aufrufe von `page_list()` in der Fachlogik (Tempo-Plan P1, `docs/tempo-plan.md`). Eine Schleife über
/// alle Blätter je Gerät machte den Navigator 3 s langsam; projektweit nachschlagen heisst `Session::index()`.
const PAGE_LOOPS: usize = 60;

/// Crates und Ordner, in denen es gar keine Rohzugriffe geben darf.
const NONE_IN: [&str; 3] = ["msplc/src", "mscatalog/src", "msai/src"];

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

const RAW: [&str; 5] = ["raw_get(", "raw_nums(", "raw_int(", "raw_kind(", "raw_set_nums("];

/// Aufrufe der Methoden `calls` im Programmcode einer Datei: ohne Testteile (ab `#[cfg(test)]`), die oft absichtlich die
/// alte Logik nachbilden, um die neue damit zu vergleichen.
fn count(text: &str, calls: &[&str]) -> usize {
    let code = text.split("#[cfg(test)]").next().unwrap_or("");
    calls.iter().map(|k| code.matches(&format!(".{k}")).count()).sum()
}

fn tally(dirs: &[&str], calls: &[&str]) -> Vec<(String, usize)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    for d in dirs {
        let mut files = Vec::new();
        rs_files(&crates.join(d), &mut files);
        // eigene Testdateien (`*_tests.rs`) sind Testcode
        files.retain(|f| !f.file_stem().is_some_and(|s| s.to_string_lossy().ends_with("_tests")));
        for f in files {
            let n = std::fs::read_to_string(&f).map(|t| count(&t, calls)).unwrap_or(0);
            if n > 0 {
                out.push((f.strip_prefix(&crates).unwrap_or(&f).display().to_string(), n));
            }
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

#[test]
fn raw_access_outside_the_format_only_goes_down() {
    let files = tally(&LOGIC, &RAW);
    let total: usize = files.iter().map(|f| f.1).sum();
    let top: Vec<String> = files.iter().take(15).map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(total <= LIMIT, "{total} Rohzugriffe ausserhalb von msformat, erlaubt sind {LIMIT}. Neue Fachlogik fragt das Modell (msformat::model). Die meisten:\n{}", top.join("\n"));
    if total < LIMIT {
        eprintln!("Rohzugriffe: {total} (LIMIT {LIMIT} in msformat/tests/raw_access.rs auf {total} senken)");
    }
}

#[test]
fn no_raw_access_in_crates_without_format_knowledge() {
    let files = tally(&NONE_IN, &RAW);
    assert!(files.is_empty(), "Rohzugriffe, wo es keine geben darf: {files:?}");
}

#[test]
fn loops_over_all_sheets_only_go_down() {
    let files = tally(&LOGIC, &["page_list("]);
    let total: usize = files.iter().map(|f| f.1).sum();
    let top: Vec<String> = files.iter().take(10).map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(
        total <= PAGE_LOOPS,
        "{total} Schleifen über alle Blätter (page_list) in der Fachlogik, erlaubt sind {PAGE_LOOPS}. Wo ein Gerät, ein Text oder ein Schrank projektweit gesucht wird: Session::index(). Die meisten:
{}",
        top.join(
            "
"
        )
    );
    if total < PAGE_LOOPS {
        eprintln!("Schleifen über alle Blätter: {total} (PAGE_LOOPS in msformat/tests/raw_access.rs auf {total} senken)");
    }
}
