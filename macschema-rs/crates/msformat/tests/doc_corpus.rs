//! Document level tests against the original files.

use msformat::doc::Doc;
use msformat::raw::{magic, Magic};
use msformat::style;
use std::path::{Path, PathBuf};

fn corpus_root() -> Option<PathBuf> {
    let p = std::env::var_os("MSCORPUS")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz"));
    p.exists().then_some(p)
}

fn docs() -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if matches!(p.extension().and_then(|e| e.to_str()), Some("ewd" | "ewp")) {
                out.push(p);
            }
        }
    }
    let Some(root) = corpus_root() else { return vec![] };
    let mut v = Vec::new();
    walk(&root, &mut v);
    v.into_iter()
        .filter_map(|p| {
            let d = std::fs::read(&p).ok()?;
            (magic(&d) == Magic::Doc).then_some((p, d))
        })
        .collect()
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

#[test]
fn ext_cnt_matches_usage() {
    // Confirms the meaning of `cnt` (number of objects using the stream).
    let (mut same, mut diff) = (0, 0);
    for (p, d) in docs() {
        let doc = Doc::parse(&d).unwrap();
        for (i, e) in doc.exts.iter().enumerate() {
            let cnt: usize = e.get_str("cnt").and_then(|s| s.trim().parse().ok()).unwrap_or(0);
            let used = doc.objects.iter().filter(|o| o.int("ext") == Some(i as i64 + 1)).count();
            if cnt == used {
                same += 1
            } else {
                diff += 1;
                if diff < 10 {
                    eprintln!("{} Ext {} cnt {} used {}", p.display(), i + 1, cnt, used);
                }
            }
        }
    }
    eprintln!("cnt==usage: {same}, differs: {diff}");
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
            let kind = a.kind();
            for &attr in style::relevant(&kind) {
                assert_eq!(
                    a.style.get(attr),
                    b.style.get(attr),
                    "{}: {:?} {:?} lost {:?}",
                    p.display(),
                    kind,
                    a.rec.lines.first(),
                    attr
                );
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
            for &attr in style::relevant(&a.kind()) {
                assert_eq!(a.style.get(attr), b.style.get(attr), "{} {:?}", p.display(), attr);
            }
        }
    }
}
