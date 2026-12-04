//! Sperrklinke der Etappe E1 (`docs/kloxy-engine-plan.md`): Die Fachlogik fragt das Modell (`msformat::model`,
//! `kxmodel`), nicht die Rohzeilen eines EWF-Blatts. Rohzugriffe heissen darum `raw_get`, `raw_nums`, `raw_int`,
//! `raw_kind`, `raw_set_nums`, und dieser Test zählt sie ausserhalb von `msformat`. Die Zahl darf nur sinken: wer eine
//! Stelle auf das Modell umstellt, senkt `LIMIT` hier mit. Ziel der Etappe: 0.

use std::path::{Path, PathBuf};

/// Höchstzahl der Rohzugriffe im Code der Crates über `msformat` (ohne Tests und Proben).
const LIMIT: usize = 502;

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

fn count(text: &str) -> usize {
    ["raw_get(", "raw_nums(", "raw_int(", "raw_kind(", "raw_set_nums("].iter().map(|k| text.matches(&format!(".{k}")).count()).sum()
}

fn tally(dirs: &[&str]) -> Vec<(String, usize)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    for d in dirs {
        let mut files = Vec::new();
        rs_files(&crates.join(d), &mut files);
        for f in files {
            let n = std::fs::read_to_string(&f).map(|t| count(&t)).unwrap_or(0);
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
    let files = tally(&["msproject/src", "mscore/src", "../desktop/src-tauri/src"]);
    let total: usize = files.iter().map(|f| f.1).sum();
    let top: Vec<String> = files.iter().take(15).map(|(f, n)| format!("{n:4}  {f}")).collect();
    assert!(total <= LIMIT, "{total} Rohzugriffe ausserhalb von msformat, erlaubt sind {LIMIT}. Neue Fachlogik fragt das Modell (msformat::model). Die meisten:\n{}", top.join("\n"));
    if total < LIMIT {
        eprintln!("Rohzugriffe: {total} (LIMIT {LIMIT} in msformat/tests/raw_access.rs auf {total} senken)");
    }
}

#[test]
fn no_raw_access_in_crates_without_format_knowledge() {
    let files = tally(&NONE_IN);
    assert!(files.is_empty(), "Rohzugriffe, wo es keine geben darf: {files:?}");
}
