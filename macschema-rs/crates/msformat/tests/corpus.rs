//! Round-trip tests against the original EWF files in `vendor/`.
//! Set `MSCORPUS` to use another folder.

use msformat::raw::{magic, Magic, RawFile};
use std::path::{Path, PathBuf};

pub fn corpus_root() -> Option<PathBuf> {
    let p = std::env::var_os("MSCORPUS")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz"));
    p.exists().then_some(p)
}

pub fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if matches!(p.extension().and_then(|e| e.to_str()), Some("ewd" | "ewp" | "ews" | "ewm")) {
            out.push(p);
        }
    }
}

#[test]
fn raw_roundtrip_corpus() {
    let Some(root) = corpus_root() else {
        eprintln!("corpus not found, skipped");
        return;
    };
    let mut files = Vec::new();
    walk(&root, &mut files);
    assert!(files.len() > 100, "corpus too small: {}", files.len());
    let (mut ok, mut binary, mut no_eof, mut with_tail) = (0, 0, 0, 0);
    let mut failures = Vec::new();
    for p in &files {
        let data = std::fs::read(p).unwrap();
        if matches!(magic(&data), Magic::Binary | Magic::Unknown) {
            binary += 1;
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
            continue;
        }
        if !f.eof {
            no_eof += 1;
        }
        if !f.tail.is_empty() {
            with_tail += 1;
        }
        ok += 1;
    }
    eprintln!("ok={ok} binary={binary} no_eof={no_eof} with_tail={with_tail}");
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn structure_is_complete() {
    // every text file: sections closed, records closed, no lines outside sections
    let Some(root) = corpus_root() else { return };
    let mut files = Vec::new();
    walk(&root, &mut files);
    let mut problems = Vec::new();
    for p in &files {
        let data = std::fs::read(p).unwrap();
        let Ok(f) = RawFile::parse(&data) else { continue };
        for it in &f.items {
            match it {
                msformat::raw::Item::Line(l) => problems.push(format!("{}: top-level line {:?}", p.display(), l)),
                msformat::raw::Item::Section(s) => {
                    if s.end.is_none() {
                        problems.push(format!("{}: open section {}", p.display(), s.name()));
                    }
                    for r in s.records() {
                        if r.end.is_none() {
                            problems.push(format!("{}: open record {:?}", p.display(), r.head));
                        }
                    }
                }
            }
        }
    }
    problems.truncate(40);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
