//! Document level tests against the original files.

use kxewf::doc::Doc;
use kxewf::raw::{magic, Magic};
use kxewf::style;
use std::path::{Path, PathBuf};

fn docs() -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let rd = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if matches!(p.extension().and_then(|e| e.to_str()), Some("ewd" | "ewp")) {
                out.push(p);
            }
        }
    }
    let mut v = Vec::new();
    walk(&super::original::corpus_root(), &mut v);
    let docs: Vec<_> = v
        .into_iter()
        .filter_map(|p| {
            let d = std::fs::read(&p).ok()?;
            (magic(&d) == Magic::Doc).then_some((p, d))
        })
        .collect();
    assert!(docs.len() > 20, "too few documents in the corpus: {}", docs.len());
    docs
}

#[test]
fn unchanged_doc_is_identical() {
    let docs = docs();
    for (p, d) in &docs {
        let doc = Doc::parse(d).unwrap();
        assert!(doc.to_bytes() == *d, "{} changed on write", p.display());
    }
    eprintln!("{} documents identical", docs.len());
}

/// Delete every 3rd object, write, re-read: every remaining object must
/// render with exactly the style it had before.
#[test]
fn deleting_objects_keeps_styles() {
    for (p, d) in docs() {
        let mut doc = Doc::parse(&d).unwrap();
        let before: Vec<_> = doc.objects.iter().enumerate().filter(|(i, _)| i % 3 != 1).map(|(_, o)| o.clone()).collect();
        doc.objects = before.clone();
        doc.touch();
        let bytes = doc.to_bytes();
        let re = Doc::parse(&bytes).unwrap();
        assert_eq!(re.objects.len(), before.len(), "{}", p.display());
        for (a, b) in before.iter().zip(re.objects.iter()) {
            let kind = a.raw_kind();
            for &attr in style::relevant(&kind) {
                assert_eq!(a.style.get(attr), b.style.get(attr), "{}: {:?} {:?} lost {:?}", p.display(), kind, a.rec.lines.first(), attr);
            }
        }
    }
}

/// Reverse order of objects (worst case for sticky styles).
#[test]
fn reordering_objects_keeps_styles() {
    for (p, d) in docs().into_iter().take(40) {
        let mut doc = Doc::parse(&d).unwrap();
        doc.objects.reverse();
        let before = doc.objects.clone();
        doc.touch();
        let re = Doc::parse(&doc.to_bytes()).unwrap();
        for (a, b) in before.iter().zip(re.objects.iter()) {
            for &attr in style::relevant(&a.raw_kind()) {
                assert_eq!(a.style.get(attr), b.style.get(attr), "{} {:?}", p.display(), attr);
            }
        }
    }
}
