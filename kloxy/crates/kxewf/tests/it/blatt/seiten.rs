//! Loop 2: pages (normalize, fields, cross refs, remove, move, insert).

use crate::common::*;
use kxewf::project::{rec_index, Project};
use kxewf::session::{PageSettings, Session};

/// The rules must reproduce what EWF wrote: no changes on an
/// untouched project.
#[test]
fn rules_match_ewf_output() {
    let (_base, dir) = setup("loop2a").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    s.normalize_pages();
    assert!(!s.project().unwrap().is_modified(), "page order/numbering differs from EWF");
    assert_eq!(s.update_fields().unwrap(), 0, "field values differ from EWF");
    assert_eq!(s.refresh_cross_refs().unwrap(), 0, "cross reference texts differ from EWF");
    assert!(!s.is_dirty());
}

#[test]
fn page_operations() {
    let (base, dir) = setup("loop2b").expect("Testprojekt oder Bibliothek fehlt");
    let findings0 = Project::open(&dir).unwrap().check().len();
    let mut s = Session::open(&dir).unwrap();

    // move 13 -> 14
    s.move_page(13, 14).unwrap();
    let p = s.project().unwrap();
    assert!(p.page_by_num(13).is_none() && p.page_by_num(14).is_some());
    let idx14 = p.page_by_num(14).unwrap().index;
    for r in p.symbols().filter(|r| r.get_str("pge").as_deref() == Some(&idx14.to_string())) {
        assert!(r.get_str("lage").unwrap().starts_with("14."), "lage updated");
    }

    // remove page 15
    s.remove_page(15).unwrap();
    assert!(s.project().unwrap().page_by_num(15).is_none());

    // new page between 2 and 10 -> PAGES sorted
    let form = vendor().join("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    s.add_page(5, &form, "Übersicht").unwrap();
    let order: Vec<i64> = s.project().unwrap().pages.iter().map(|p| p.num).collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_eq!(order, sorted);
    let idx: Vec<i64> = s.project().unwrap().pages.iter().map(|p| p.index).collect();
    assert_eq!(idx, (1..=idx.len() as i64).collect::<Vec<_>>());

    // insert page 12 of another project (a fresh copy of the sample)
    let other = base.join("Other.ewf");
    copy_dir(&dir, &other);
    let n_before = s.project().unwrap().symbols().count();
    s.insert_page_from(40, &other, Some(12), "Kopie Steuerung").unwrap();
    let n_after = s.project().unwrap().symbols().count();
    assert!(n_after > n_before + 20, "devices of inserted page registered ({n_before} -> {n_after})");

    // template round trip: save page 11 as template, insert as 41
    let tpl = base.join("Vorlage_11.ewd");
    s.save_page_as_template(11, &tpl).unwrap();
    s.insert_page_from(41, &tpl, None, "Aus Vorlage").unwrap();
    let n41 = s.project().unwrap().symbols().count();
    assert!(n41 > n_after + 20, "template devices registered via synthesized Sym");

    // page settings
    s.set_page_settings(41, &PageSettings { title: "Neuer Titel".into(), anl: "A9".into(), ort: "S1".into(), idx: "b".into() });

    s.save().unwrap();
    assert!(!dir.join("0013.ewd").exists() && !dir.join("0015.ewd").exists(), "old files removed");
    assert!(dir.join("0014.ewd").exists() && dir.join("0041.ewd").exists());
    let p = verify(&dir, findings0);

    // fields on page 41 show the settings, last page number on all pages
    let d41 = p.load_page(41).unwrap();
    let field = |d: &kxewf::doc::Doc, k: &str| d.objects.iter().find(|o| o.raw_kind().starts_with("Feld") && o.raw_get("kind").map(|x| x.trim() == k).unwrap_or(false)).and_then(|o| o.text());
    assert_eq!(field(&d41, "Pge_tit_0").as_deref(), Some("Neuer Titel"));
    assert_eq!(field(&d41, "Pge_anl").as_deref(), Some("=A9"));
    assert_eq!(field(&d41, "Pge_num").as_deref(), Some("41"));
    let d1 = p.load_page(1).unwrap();
    assert_eq!(field(&d1, "Pge_lst").as_deref(), Some("41"));
    // no Sym points to a missing page
    let idxs: Vec<i64> = p.pages.iter().map(|x| x.index).collect();
    for r in p.symbols() {
        let pge: i64 = r.get_str("pge").unwrap().trim().parse().unwrap();
        assert!(idxs.contains(&pge), "Sym {} pge {pge}", rec_index(r));
    }

    // undo of a move restores file numbering
    let mut s = Session::open(&dir).unwrap();
    let snap = s.snapshot();
    s.move_page(14, 16).unwrap();
    s.restore(snap);
    assert!(s.project().unwrap().page_by_num(14).is_some());
    s.save().unwrap();
    assert!(dir.join("0014.ewd").exists() && !dir.join("0016.ewd").exists());
    verify(&dir, findings0);
    eprintln!("output in {}", base.display());
}

/// Deleting the first table of contents list keeps the second one's text
/// size (styles inside lists are sticky for later objects).
#[test]
fn deleting_a_list_keeps_next_list_style() {
    use kxewf::doc::Doc;
    use kxewf::style::Attr;
    let (_b, dir) = setup("loop2c").expect("Testprojekt oder Bibliothek fehlt");
    let path = dir.join("0002.ewd");
    let mut d = Doc::load(&path).unwrap();
    let lists: Vec<usize> = d.objects.iter().enumerate().filter(|(_, o)| o.raw_kind() == "List").map(|(i, _)| i).collect();
    assert_eq!(lists.len(), 2);
    let before = d.objects[lists[1]].style.get(Attr::Tsize).map(|s| s.to_string());
    assert_eq!(before.as_deref(), Some("12"));
    d.objects.remove(lists[0]);
    d.touch();
    let re = Doc::parse(&d.to_bytes()).unwrap();
    let l2 = re.objects.iter().find(|o| o.raw_kind() == "List").unwrap();
    assert_eq!(l2.style.get(Attr::Tsize), Some("12"), "second list keeps 12 pt");
}

#[test]
fn page_nums_follow_the_sheet_list() {
    let p = kxtest::Projekt::mehrzweckhalle("page-nums");
    let s = Session::open(p.path()).unwrap();
    let nums = s.page_nums();
    assert!(nums.len() > 1);
    assert_eq!(nums, s.page_list().into_iter().map(|p| p.0).collect::<Vec<_>>());
}
