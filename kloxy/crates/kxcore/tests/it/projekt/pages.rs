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

/// What a moved sheet leaves behind, for comparing the stores.
#[derive(Debug, PartialEq)]
struct Moved {
    to: i64,
    pages_after: Vec<(i64, String)>,
    kind_of_moved: String,
    marks_before: Vec<i64>,
    marks_after: Vec<i64>,
    tags_before: Vec<String>,
    tags_after: Vec<String>,
    locations_after: Vec<String>,
    pages_undone: Vec<i64>,
    marks_undone: Vec<i64>,
}

/// The sheet numbers of a sheet's devices, as their locations show them.
fn locations(w: &Workspace, page: i64) -> Vec<String> {
    let m = w.doc.model(page).expect("the sheet");
    let register = w.doc.devices();
    let mut v: Vec<String> = m.devices.iter().filter_map(|d| d.placement).filter_map(|p| register.placement(p).map(|r| r.location.clone())).collect();
    v.sort();
    v
}

fn tags(w: &Workspace, page: i64) -> Vec<String> {
    let mut v: Vec<String> = w.doc.model(page).expect("the sheet").devices.iter().map(|d| d.tag()).filter(|t| !t.is_empty()).collect();
    v.sort();
    v
}

/// Moving a sheet gives it the new number with its devices, the locations and path texts, the page kind chosen by hand
/// and the marks of the plant model follow, and it is one undo step: the same on an EWF project and its kloxy twin, with
/// the tags numbered by path (they follow the number) and with the rule off (they stay).
#[test]
fn moving_a_sheet_follows_locations_kinds_marks_and_tags_the_same_on_both_stores() {
    let _settings = kxcore::settings::SettingsHere::enter();
    // the sheet is chosen to be electrical or a principle sheet, which the rule leaves alone
    for (rule_on, kind) in [(true, "elektro"), (false, "elektro"), (true, "prinzip")] {
        let (ewf, kloxy) = crate::ki::both::on_both(&format!("pagemove-{rule_on}-{kind}"), |mut w| {
            assert!(kxcore::exec_arg(&mut w, "proj.tagrule", Some(if rule_on { "pfad" } else { "nummer" })).ok);
            w.follow_pending();
            assert_eq!(w.doc.tag_rule_on(), rule_on);
            let from = crate::ki::both::PAGE;
            let sym = w.doc.model(from).unwrap().devices.iter().find_map(|d| d.placement).expect("a device");
            w.doc
                .edit_plant(from, false, |_, plant| {
                    plant.dp_marks.push(kxmodel::DpMarks { page: from, sym, aks: "X".into(), at: [0, 0], codes: vec!["A".into()], frame: [0; 4] });
                    Ok(())
                })
                .expect("a mark");
            w.sheet_kind_set(from, kind).expect("kind");
            let to = w.doc.next_page_num() + 7;
            let (marks_before, tags_before) = (mark_pages(&w), tags(&w, from));
            assert!(w.page_move(from, 9999).is_ok() && w.undo(), "a far number is fine, and undone");
            assert!(w.page_move(from, from + 1).is_err(), "a taken number is refused");
            assert!(w.page_move(5000, 5001).is_err(), "a sheet that is not there is refused");
            let moved = w.page_move(from, to).expect("moved");
            let locations_after = locations(&w, to);
            assert!(locations_after.iter().all(|l| l.starts_with(&format!("{to}."))), "{locations_after:?}");
            let pages_after: Vec<(i64, String)> = moved.info.pages.iter().map(|p| (p.num, p.title.clone())).collect();
            let kind_of_moved = moved.info.pages.iter().find(|p| p.num == to).expect("the moved sheet").kind.to_string();
            let (marks_after, tags_after) = (mark_pages(&w), tags(&w, to));
            assert!(w.undo());
            let pages_undone: Vec<i64> = w.info().pages.iter().map(|p| p.num).collect();
            assert_eq!(tags(&w, from), tags_before, "one undo step takes the tags back");
            Moved { to, pages_after, kind_of_moved, marks_before, marks_after, tags_before, tags_after, locations_after, pages_undone, marks_undone: mark_pages(&w) }
        });
        assert_eq!(kloxy, ewf, "rule on: {rule_on}, kind {kind}");
        assert_eq!(ewf.kind_of_moved, kind);
        assert_eq!(ewf.marks_after.len(), 1);
        assert_ne!(ewf.marks_after, ewf.marks_before, "the mark went with the sheet");
        assert_eq!(ewf.marks_undone, ewf.marks_before, "and comes back with undo");
        assert!(ewf.pages_undone.contains(&crate::ki::both::PAGE));
        let with_number = |tags: &[String]| tags.iter().filter(|t| t.contains(&ewf.to.to_string())).count();
        if rule_on && kind == "elektro" {
            assert!(with_number(&ewf.tags_after) > 0, "the tags follow the number: {:?}", ewf.tags_after);
        } else {
            assert_eq!(ewf.tags_after, ewf.tags_before, "the tags stay");
        }
    }
}

/// Inserting a sheet of another EWF project takes its devices along, as one undo step, on an EWF project and on its
/// kloxy twin alike.
#[test]
fn a_sheet_of_another_ewf_project_is_inserted_the_same_on_both_stores() {
    let source = kxtest::Projekt::mehrzweckhalle("insert-source");
    let (ewf, kloxy) = crate::ki::both::on_both("pageinsert", |mut w| {
        let pages_before: Vec<i64> = w.info().pages.iter().map(|p| p.num).collect();
        let from = crate::ki::both::PAGE;
        let num = w.doc.next_page_num() + 3;
        let into = w.page_insert(num, &source.path().display().to_string(), from, "Eingesetzt").expect("inserted");
        let page = into.info.pages.iter().find(|p| p.num == num).expect("the new sheet");
        let title = page.title.clone();
        let devices = w.doc.model(num).unwrap().devices.iter().filter(|d| d.placement.is_some()).count();
        assert!(devices > 0, "the devices came along");
        let shown = (title, devices, locations(&w, num).iter().all(|l| l.starts_with(&format!("{num}."))));
        assert!(w.page_insert(num, &source.path().display().to_string(), from, "Doppelt").is_err(), "the number is taken");
        assert!(w.page_insert(num + 1, &source.path().display().to_string(), 4711, "Fehlt").is_err(), "a sheet the source does not have");
        assert_eq!(w.info().pages.len(), pages_before.len() + 1);
        assert!(w.undo());
        let after: Vec<i64> = w.info().pages.iter().map(|p| p.num).collect();
        assert_eq!(after, pages_before, "one undo step");
        shown
    });
    assert_eq!(kloxy, ewf);
    assert_eq!(ewf.0, "Eingesetzt");
    assert!(ewf.2);
}
