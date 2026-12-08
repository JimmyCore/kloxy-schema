//! Shared test helpers.
#![allow(dead_code)]

use msformat::doc::Doc;
use msformat::project::{rec_index, Project};
use std::path::{Path, PathBuf};

pub fn vendor() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz")
}

pub fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let t = dst.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), t).unwrap();
        }
    }
}

pub fn setup(name: &str) -> Option<(PathBuf, PathBuf)> {
    let src = vendor().join("MacSchema_Package/Inhalt in “Dokumente” bewegen/01_Schemas/01_Elektrotechnik/Schema_A3.ewf");
    if !src.exists() {
        return None;
    }
    let base = std::env::temp_dir().join(format!("msformat-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("Test.ewf");
    copy_dir(&src, &dir);
    Some((base, dir))
}

/// Checks invariants of a saved project.
pub fn verify(dir: &Path, max_findings: usize) -> Project {
    let p = Project::open(dir).unwrap();
    let ids: Vec<i64> = p.symbols().map(rec_index).collect();
    assert_eq!(ids, (1..=ids.len() as i64).collect::<Vec<_>>(), "Sym ids contiguous");
    let f = p.check();
    assert!(f.len() <= max_findings, "findings: {f:#?}");
    // every Sym is placed exactly once as Symb on its page
    let mut seen = std::collections::HashMap::new();
    for pg in &p.pages {
        let d = std::fs::read(p.page_path(pg.num)).unwrap();
        let doc = Doc::parse(&d).unwrap();
        assert_eq!(doc.to_bytes(), d, "round trip page {}", pg.num);
        for o in &doc.objects {
            if o.raw_kind() == "Symb" {
                if let Some(s) = o.raw_int("sym").filter(|s| *s > 0) {
                    *seen.entry(s).or_insert(0) += 1;
                }
            }
        }
        // ext cnt == usage
        for (i, e) in doc.exts.iter().enumerate() {
            let cnt: usize = e.get_str("cnt").and_then(|v| v.trim().parse().ok()).unwrap_or(0);
            let used = doc.objects.iter().filter(|o| o.raw_int("ext") == Some(i as i64 + 1)).count();
            assert_eq!(cnt, used, "page {} Ext {} cnt", pg.num, i + 1);
        }
    }
    assert!(seen.values().all(|c| *c == 1), "duplicate Sym placement");
    // contact mirror: page sQue `que N` = N-th que block (same kind)
    let mut blocks = Vec::new();
    for sy in p.symbols() {
        for (k, _) in msformat::session::xref::que_slots(sy) {
            blocks.push(k);
        }
    }
    for pg in &p.pages {
        let doc = Doc::parse(&std::fs::read(p.page_path(pg.num)).unwrap()).unwrap();
        for o in &doc.objects {
            if o.raw_kind() == "sQue" {
                if let Some(q) = o.raw_int("que").filter(|q| *q > 0) {
                    let k = o.raw_get("kind").unwrap_or_default();
                    assert_eq!(blocks.get(q as usize - 1).map(|s| s.as_str()), Some(k.trim()), "page {} sQue que {q}", pg.num);
                }
            }
        }
    }
    // coil slot -> contact -> back to coil
    for sy in p.symbols() {
        for (_, c) in msformat::session::xref::que_slots(sy) {
            if let Some(c) = c {
                let cr = p.sym(c).unwrap_or_else(|| panic!("Sym {} slot -> missing Sym {c}", rec_index(sy)));
                assert_eq!(msformat::session::xref::master_of(cr), Some(rec_index(sy)), "contact {c} not linked back");
            }
        }
    }
    // every ken referenced exists
    for s in p.symbols() {
        if let Some(k) = s.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) {
            assert!(p.ken(k).is_some(), "Sym {} refers to missing Ken {k}", rec_index(s));
        }
    }
    p
}
