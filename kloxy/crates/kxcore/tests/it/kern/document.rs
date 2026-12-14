//! The page lists of the document: all pages of the project in page order, and the pages loaded in the session.

use kxcore::Workspace;

#[test]
fn page_nums_lists_every_page_and_loaded_pages_only_the_loaded_ones() {
    assert!(Workspace::default().doc.page_nums().is_empty());
    assert!(Workspace::default().doc.loaded_pages().is_empty());
    let proj = kxtest::Projekt::mehrzweckhalle("document-pages");
    let w = Workspace::open_ewf(proj.path());
    let all = w.doc.page_nums();
    let listed: Vec<i64> = w.doc.session.as_ref().unwrap().page_list().into_iter().map(|p| p.0).collect();
    assert_eq!(all, listed);
    assert!(all.len() > 1);
    let loaded = w.doc.loaded_pages();
    assert!(loaded.windows(2).all(|p| p[0] < p[1]), "{loaded:?}");
    assert!(loaded.iter().all(|n| all.contains(n)), "{loaded:?} not in {all:?}");
}
