//! The revision folder: start, begin, stages, reopen, manual entries and the change list against the base state.

use kxdocs::revisions::{open_index, RevisionFolder};
use kxewf::session::Session;

fn started(tag: &str) -> (kxtest::Projekt, RevisionFolder) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let f = RevisionFolder::beside(p.path()).expect("folder beside the project");
    f.start(p.path()).expect("start");
    (p, f)
}

#[test]
fn start_makes_the_base_state_once() {
    let (_p, f) = started("kxdocs-rev-start");
    let st = f.store().unwrap();
    assert_eq!(st.revisions.len(), 1);
    assert!(st.revisions[0].frozen);
    assert!(f.dir().join("snapshots").join("r001").is_dir());
    assert_eq!(f.start(_p.path()).unwrap_err(), "Die Revisionsverwaltung läuft schon.");
    assert!(f.info().tracking);
}

#[test]
fn not_started_is_none_and_an_error_for_the_store() {
    let p = kxtest::Projekt::mehrzweckhalle("kxdocs-rev-none");
    let f = RevisionFolder::beside(p.path()).unwrap();
    assert!(f.read().unwrap().is_none());
    assert!(f.store().is_err());
    assert!(!f.info().tracking);
}

#[test]
fn begin_advance_and_reopen_follow_the_stages() {
    let (_p, f) = started("kxdocs-rev-stages");
    let index = f.begin("Pumpe ersetzt", Some("2026-12-08"), Some("AW")).unwrap();
    assert_eq!(f.begin("zweite", None, None).unwrap_err(), "Es ist schon eine Revision offen. Erst freigeben.");
    let st = f.store().unwrap();
    let i = open_index(&st).unwrap();
    assert_eq!((st.revisions[i].index.as_str(), st.revisions[i].date.as_str()), (index.as_str(), "2026-12-08"));
    let stages = st.settings.statuses.clone();
    let mut last = Ok((String::new(), String::new()));
    for _ in 1..stages.len() {
        last = f.advance();
    }
    assert_eq!(last.unwrap().1, stages[stages.len() - 1]);
    assert!(f.advance().unwrap_err().contains("ist die letzte Stufe"));
    assert_eq!(f.reopen().unwrap_err(), "Es ist schon eine Revision offen.");
}

#[test]
fn manual_entries_need_text_and_an_existing_sheet() {
    let (p, f) = started("kxdocs-rev-manual");
    let s = Session::open(p.path()).unwrap();
    assert!(f.add_manual(&s, 0, "Text", None).is_err(), "no open revision");
    f.begin("", None, None).unwrap();
    assert_eq!(f.add_manual(&s, 0, "  ", None).unwrap_err(), "Der Text der Änderung fehlt.");
    assert_eq!(f.add_manual(&s, 99_999, "x", None).unwrap_err(), "Blatt 99999 gibt es nicht.");
    f.add_manual(&s, 0, "Allgemein", None).unwrap();
    let st = f.store().unwrap();
    let id = &st.revisions[open_index(&st).unwrap()].id;
    assert_eq!(f.entries(id).len(), 1);
}

#[test]
fn refresh_finds_a_change_and_keeps_manual_entries() {
    let (p, f) = started("kxdocs-rev-refresh");
    f.begin("", None, None).unwrap();
    let mut s = Session::open(p.path()).unwrap();
    f.add_manual(&s, 0, "von Hand", None).unwrap();
    let page = s.page_list()[0].0;
    s.add_text(page, [50.0, 50.0], "neu", 3.5).expect("text added");
    let mut st = f.store().unwrap();
    let n = f.refresh_in(&mut s, &mut st).unwrap();
    let i = open_index(&st).unwrap();
    assert_eq!(n, st.revisions[i].changes.len());
    assert!(st.revisions[i].changes.iter().any(|c| c.manual && c.what == "von Hand"));
    assert!(st.revisions[i].changes.iter().any(|c| !c.manual && c.page == page), "{:?}", st.revisions[i].changes);
}
