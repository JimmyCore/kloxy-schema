//! The revision folder: start, begin, stages, reopen, manual entries and the change list against the base state.

use kxdocs::revisions::{open_index, RevisionFolder};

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
    let (_p, f) = started("kxdocs-rev-manual");
    let has_page = |n: i64| n == 1;
    assert!(f.add_manual_if(has_page, 0, "Text", None).is_err(), "no open revision");
    f.begin("", None, None).unwrap();
    assert_eq!(f.add_manual_if(has_page, 0, "  ", None).unwrap_err(), "Der Text der Änderung fehlt.");
    assert_eq!(f.add_manual_if(has_page, 99_999, "x", None).unwrap_err(), "Blatt 99999 gibt es nicht.");
    f.add_manual_if(has_page, 0, "Allgemein", None).unwrap();
    let st = f.store().unwrap();
    let id = &st.revisions[open_index(&st).unwrap()].id;
    assert_eq!(f.entries(id).len(), 1);
}
