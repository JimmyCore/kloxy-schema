//! Round-trip tests against the original EWF files in `vendor/`.
//! Set `MSCORPUS` to use another folder.

use kxewf::raw::{magic, Magic, RawFile};
use std::path::{Path, PathBuf};

/// The corpus folder; missing data fails the test (restore with `cargo xtask testdata`).
pub fn corpus_root() -> PathBuf {
    match std::env::var_os("MSCORPUS") {
        Some(p) => PathBuf::from(p),
        None => kxtest::vendor("."),
    }
}

pub fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let rd = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if matches!(p.extension().and_then(|e| e.to_str()), Some("ewd" | "ewp" | "ews" | "ewm")) {
            out.push(p);
        }
    }
}

/// Every text file of the corpus: written back byte for byte, sections and records closed, no line outside a section.
/// One pass over the corpus, which is the expensive part.
#[test]
fn every_corpus_file_round_trips_byte_exact_with_a_closed_structure() {
    let mut files = Vec::new();
    walk(&corpus_root(), &mut files);
    assert!(files.len() > 100, "corpus too small: {}", files.len());
    let mut failures = Vec::new();
    for p in &files {
        let data = std::fs::read(p).unwrap();
        if matches!(magic(&data), Magic::Binary | Magic::Unknown) {
            continue;
        }
        let f = match RawFile::parse(&data) {
            Ok(f) => f,
            Err(e) => {
                failures.push(format!("{}: {e}", p.display()));
                continue;
            }
        };
        if f.to_bytes() != data {
            failures.push(format!("{}: round trip differs", p.display()));
        }
        for it in &f.items {
            match it {
                kxewf::raw::Item::Line(l) => failures.push(format!("{}: top-level line {:?}", p.display(), l)),
                kxewf::raw::Item::Section(s) => {
                    if s.end.is_none() {
                        failures.push(format!("{}: open section {}", p.display(), s.name()));
                    }
                    for r in s.records() {
                        if r.end.is_none() {
                            failures.push(format!("{}: open record {:?}", p.display(), r.head));
                        }
                    }
                }
            }
        }
    }
    let n = failures.len();
    failures.truncate(40);
    assert!(
        failures.is_empty(),
        "{n} failures:
{}",
        failures.join(
            "
"
        )
    );
}
