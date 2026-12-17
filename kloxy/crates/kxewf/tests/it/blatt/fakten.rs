//! Blatt-Fakten: ohne Änderung dieselben Fakten, nach einer Änderung liest nur das
//! geänderte Blatt neu, und das Ergebnis ist dasselbe wie frisch gelesen. Am Beispielprojekt Mehrzweckhalle Nord.

use crate::common::copy_dir;
use kxewf::session::Session;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn project(tag: &str) -> Option<PathBuf> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    assert!(src.exists(), "Testdaten fehlen: {}", src.display());
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/fakten-{tag}-{}", std::process::id())).join("Mehrzweckhalle_Nord.ewf");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src, &dir);
    Some(dir)
}

fn open_all(dir: &Path) -> Session {
    let mut s = Session::open(dir).unwrap();
    let nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    for n in nums {
        s.ensure_loaded(n).unwrap();
    }
    s
}

#[test]
fn a_text_change_rereads_only_its_page_and_matches_a_fresh_read() {
    let dir = project("text").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = open_all(&dir);
    let a = s.sym_texts();
    assert!(Arc::ptr_eq(&a, &s.sym_texts()), "ohne Änderung dieselben Fakten");
    let nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    let before: Vec<_> = nums.iter().map(|n| s.page_facts(*n).unwrap()).collect();

    // ein Text an einem Verweis ändert sich
    let (sym, t) = a.texts.iter().flat_map(|(s, v)| v.iter().map(move |t| (*s, t.clone()))).min_by_key(|(s, t)| (t.page, *s, t.obj)).expect("ein Text an einem Verweis");
    let snap = s.snapshot();
    s.set_object_text(t.page, t.obj, "geändert");
    let b = s.sym_texts();
    assert!(b.of(sym).iter().any(|f| f.obj == t.obj && f.text == "geändert"));
    for (n, f) in nums.iter().zip(&before) {
        assert_eq!(Arc::ptr_eq(f, &s.page_facts(*n).unwrap()), *n != t.page, "nur Blatt {} liest neu (Blatt {n})", t.page);
    }

    // dasselbe frisch gelesen
    let mut fresh = open_all(&dir);
    fresh.set_object_text(t.page, t.obj, "geändert");
    assert_eq!(*b, *fresh.sym_texts());

    // Rückgängig: wieder der alte Stand
    s.restore(snap);
    assert_eq!(*s.sym_texts(), *a);
}

#[test]
fn cross_refs_and_contact_mirror_see_a_changed_page() {
    let dir = project("verweise").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = open_all(&dir);
    s.refresh_cross_refs().unwrap();
    s.refresh_contact_mirror().unwrap();
    assert_eq!(s.refresh_cross_refs().unwrap(), 0, "nachgeführt: nichts mehr zu tun");
    assert_eq!(s.refresh_contact_mirror().unwrap(), 0);
    let nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    // eine Verweislage mit Gegenstück wird verfälscht: der nächste Lauf sieht das und stellt sie wieder her
    let (page, obj, text) = nums
        .iter()
        .find_map(|n| {
            let f = s.page_facts(*n)?;
            f.all_groups.iter().filter(|g| g.link.is_some()).find_map(|g| g.lge.first().filter(|(_, t)| t.starts_with('/')).map(|(i, t)| (*n, *i, t.clone())))
        })
        .expect("eine Verweislage mit Gegenstück");
    s.set_object_text(page, obj, "/falsch");
    assert_eq!(s.refresh_cross_refs().unwrap(), 1);
    assert!(s.page_facts(page).unwrap().all_groups.iter().any(|g| g.lge.contains(&(obj, text.clone()))));
}
