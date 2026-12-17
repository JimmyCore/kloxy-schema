//! Lese-Kopie für den Arbeiter: eine Kopie der Sitzung rechnet in einem anderen
//! Thread, und das Original findet ihre Ergebnisse, solange es denselben Stand hat. Am Beispielprojekt Mehrzweckhalle
//! Nord.

use crate::common::copy_dir;
use kxewf::session::Session;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn project(tag: &str) -> Option<PathBuf> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    assert!(src.exists(), "Testdaten fehlen: {}", src.display());
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/kopie-{tag}-{}", std::process::id())).join("Mehrzweckhalle_Nord.ewf");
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
fn a_session_can_go_to_another_thread() {
    fn send<T: Send + Sync>() {}
    send::<Session>();
}

#[test]
fn what_the_copy_computes_the_original_finds() {
    let dir = project("teilen").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = open_all(&dir);
    let view = s.read_view();
    let (pot, chan, texts) = std::thread::spawn(move || {
        let mut v = view;
        (v.potentials().unwrap(), v.channel_report().unwrap(), v.sym_texts())
    })
    .join()
    .unwrap();
    assert!(Arc::ptr_eq(&pot, &s.potentials().unwrap()), "dieselben Potentiale");
    assert!(Arc::ptr_eq(&chan, &s.channel_report().unwrap()), "derselbe Kanalbericht");
    assert!(Arc::ptr_eq(&texts, &s.sym_texts()), "dieselben Blatt-Fakten");

    // nach einer Änderung im Original gilt das Ergebnis der Kopie nicht mehr
    let t = texts.texts.values().flatten().min_by_key(|t| (t.page, t.obj)).cloned().expect("ein Text");
    s.set_object_text(t.page, t.obj, "geändert");
    assert!(!Arc::ptr_eq(&texts, &s.sym_texts()));
    assert!(s.sym_texts().texts.values().flatten().any(|f| f.page == t.page && f.obj == t.obj && f.text == "geändert"));
}

#[test]
fn a_change_in_the_copy_does_not_reach_the_original() {
    let dir = project("getrennt").expect("Testprojekt oder Bibliothek fehlt");
    let s = open_all(&dir);
    let before = s.sym_texts();
    let mut v = s.read_view();
    let t = before.texts.values().flatten().min_by_key(|t| (t.page, t.obj)).cloned().expect("ein Text");
    v.set_object_text(t.page, t.obj, "nur in der Kopie");
    v.project_mut();
    assert!(v.sym_texts().texts.values().flatten().any(|f| f.text == "nur in der Kopie"));
    assert_eq!(*s.sym_texts(), *before, "das Original bleibt");
    assert!(!s.sym_texts().texts.values().flatten().any(|f| f.text == "nur in der Kopie"));
    let doc = s.doc(t.page).unwrap();
    assert_eq!(doc.objects[kxewf::model::slot_of(doc, t.obj).unwrap()].text().unwrap_or_default(), t.text);
}
