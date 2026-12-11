//! Sheets of a project: the kinds after opening, new, move and remove with undo, a new project.

use kxcore::{exec, Workspace};
use std::path::Path;

#[test]
fn opens_with_page_kinds() {
    let proj = kxtest::Projekt::mehrzweckhalle("pages-open");
    let w = Workspace::open(proj.path());
    let info = w.info();
    assert!(info.error.is_none(), "{:?}", info.error);
    assert_eq!(info.pages.len(), 7, "{:?}", info.pages.iter().map(|p| p.num).collect::<Vec<_>>());
    assert_eq!(info.pages.iter().find(|p| p.num == 100).unwrap().kind, "prinzip");
    assert_eq!(info.pages.iter().find(|p| p.num == 102).unwrap().kind, "elektro");
    assert!(!info.dirty && !info.can_undo);
}

#[test]
fn page_management_new_move_remove_with_undo_and_errors() {
    let proj = kxtest::Projekt::mehrzweckhalle("pages-manage");
    let mut w = Workspace::open(proj.path());
    let n0 = w.info().pages.len();
    let forms = kxcore::pages::forms();
    let form = forms.first().expect("no forms found");
    let num = w.doc.next_page_num();
    let out = w.page_new(num, "Testblatt", &form.path).expect("new sheet");
    assert_eq!(out.info.pages.len(), n0 + 1);
    assert!(out.info.pages.iter().any(|p| p.num == num && p.title == "Testblatt"));
    // duplicate number: error, state unchanged
    assert!(w.page_new(num, "Doppelt", &form.path).is_err());
    assert_eq!(w.info().pages.len(), n0 + 1);
    // move
    let to = num + 10;
    let out = w.page_move(num, to).expect("move");
    assert!(out.info.pages.iter().any(|p| p.num == to) && !out.info.pages.iter().any(|p| p.num == num));
    // remove
    let out = w.page_remove(to).expect("remove");
    assert_eq!(out.info.pages.len(), n0);
    assert!(w.page_remove(9999).is_err());
    // three steps back: the starting state
    for _ in 0..3 {
        assert!(exec(&mut w, "edit.undo").ok);
    }
    assert_eq!(w.info().pages.len(), n0);
}

#[test]
fn new_project_creates_an_openable_schema() {
    let proj = kxtest::Projekt::mehrzweckhalle("pages-new");
    let src = proj.path().to_path_buf();
    let dir = proj.dir().join("neu");
    std::fs::create_dir_all(&dir).unwrap();
    let form = kxcore::pages::forms().into_iter().next().expect("no forms found");
    let target = kxcore::pages::new_project("Neu_Test", &dir, &src, Path::new(&form.path), "Deckblatt").expect("project");
    let w2 = Workspace::open(&target);
    assert!(w2.doc.error.is_none(), "{:?}", w2.doc.error);
    assert_eq!(w2.info().pages.len(), 1);
    assert!(kxcore::pages::new_project("Neu_Test", &dir, &src, Path::new(&form.path), "x").is_err(), "exists already");
}
