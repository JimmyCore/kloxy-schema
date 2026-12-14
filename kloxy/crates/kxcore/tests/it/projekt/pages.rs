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

/// What the page commands leave in the book, the page kinds and the plant model, for comparing the stores.
#[derive(Debug, PartialEq)]
struct Followed {
    copied: Vec<(i64, i64)>,
    kind_of_copy: String,
    pages_after_remove: Vec<i64>,
    mark_pages_before: Vec<i64>,
    mark_pages_after_remove: Vec<i64>,
    mark_pages_after_undo: Vec<i64>,
    pages_after_new: Vec<(i64, String)>,
    pages_after_new_and_remove: Vec<i64>,
}

fn mark_pages(w: &Workspace) -> Vec<i64> {
    let mut pages: Vec<i64> = w.doc.plant_model().expect("a plant model").dp_marks.iter().map(|m| m.page).collect();
    pages.sort();
    pages
}

/// The page commands of the UI run on the store of the project: sheets are copied with their page kind, removed with the
/// data point marks of the principle diagram that stand on them, added from a form, every command is one undo step, and
/// all that is the same on an EWF project and on its kloxy twin.
#[test]
fn the_page_commands_follow_the_page_kinds_and_the_plant_model_the_same_on_both_stores() {
    let (ewf, kloxy) = crate::ki::both::on_both("pagecmds", |mut w| {
        let pages = w.doc.page_nums();
        // two sheets with a device each carry a mark of the plant model
        let with_device: Vec<(i64, kxmodel::PlacementId)> = pages.iter().filter_map(|n| w.doc.model(*n)?.devices.iter().find_map(|d| d.placement).map(|p| (*n, p))).collect();
        let (gone, stays) = (with_device[0], with_device[1]);
        w.doc
            .edit_plant(gone.0, false, |_, plant| {
                for (page, sym) in [gone, stays] {
                    plant.dp_marks.push(kxmodel::DpMarks { page, sym, aks: "X".into(), at: [0, 0], codes: vec!["A".into()], frame: [0; 4] });
                }
                Ok(())
            })
            .expect("marks");
        let mark_pages_before = mark_pages(&w);
        // the page kind chosen by hand goes with the copy
        w.sheet_kind_set(gone.0, "prinzip").expect("kind");
        let (_, copied) = w.pages_copy(&[gone.0], None, &[]).expect("copied");
        let kind_of_copy = w.info().pages.iter().find(|p| p.num == copied[0].1).expect("the copy").kind.to_string();
        // removing the sheet takes its marks away, undoing brings them back
        let removed = w.pages_remove(&[gone.0, copied[0].1]).expect("removed");
        let pages_after_remove: Vec<i64> = removed.info.pages.iter().map(|p| p.num).collect();
        let mark_pages_after_remove = mark_pages(&w);
        assert!(w.undo());
        let mark_pages_after_undo = mark_pages(&w);
        // a new sheet from a form and the single removal
        let form = kxcore::pages::forms().into_iter().next().expect("a form");
        let num = w.doc.next_page_num();
        let added = w.page_new(num, "Testblatt", &form.path).expect("new sheet");
        let pages_after_new: Vec<(i64, String)> = added.info.pages.iter().filter(|p| p.num == num).map(|p| (p.num, p.title.clone())).collect();
        assert!(w.page_new(num, "Doppelt", &form.path).is_err(), "the number is taken");
        let single = w.page_remove(num).expect("removed");
        let pages_after_new_and_remove: Vec<i64> = single.info.pages.iter().map(|p| p.num).collect();
        assert!(w.page_remove(9999).is_err());
        Followed { copied, kind_of_copy, pages_after_remove, mark_pages_before, mark_pages_after_remove, mark_pages_after_undo, pages_after_new, pages_after_new_and_remove }
    });
    assert_eq!(kloxy, ewf);
    assert_eq!(ewf.mark_pages_before.len(), 2);
    assert_eq!(ewf.mark_pages_after_remove.len(), 1, "the marks of the removed sheet are gone");
    assert_eq!(ewf.mark_pages_after_undo, ewf.mark_pages_before, "undo brings them back");
    assert_eq!(ewf.kind_of_copy, "prinzip");
}
