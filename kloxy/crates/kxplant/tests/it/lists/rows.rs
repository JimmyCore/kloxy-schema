//! Project lists from a session and the plant model: navigator rows, findings and the I/O list.

use kxewf::session::datapoints::default_patterns;
use kxewf::session::Session;
use kxplant::lists;
use kxsdk::plant::aggregates::PlantModel;
use std::collections::BTreeMap;

fn open(tag: &str) -> (kxtest::Projekt, Session) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    (p, s)
}

fn model_with_pump() -> (PlantModel, u32) {
    let mut m = PlantModel::default();
    let id = m.add_numbered("H99", "PU", "001", "Testpumpe", "", 0, BTreeMap::new()).unwrap();
    (m, id)
}

#[test]
fn navigator_rows_have_a_known_state_and_pages_once() {
    let (_p, mut s) = open("lists-nav");
    let rows = lists::nav(&mut s, &PlantModel::default());
    assert!(!rows.is_empty(), "the sample has devices");
    for r in &rows {
        assert!(["offen", "platziert", "abweichend"].contains(&r.state), "{r:?}");
        for pages in [&r.principle_pages, &r.electrical_pages] {
            assert!(pages.windows(2).all(|w| w[0] != w[1]), "pages listed once: {r:?}");
        }
    }
}

#[test]
fn findings_name_their_source_and_include_the_reconciliation() {
    let (_p, mut s) = open("lists-problems");
    let (m, _) = model_with_pump();
    let found = lists::problems(&mut s, &m);
    for f in &found {
        assert!(["Verbindung", "Blattaufbau", "Abgleich"].contains(&f.source), "{f:?}");
        assert!(["fehler", "warnung", "hinweis"].contains(&f.severity), "{f:?}");
    }
    assert!(found.iter().any(|f| f.source == "Abgleich" && f.text.contains("Testpumpe")), "the pump that is not drawn: {found:?}");
}

#[test]
fn io_rows_follow_the_data_points() {
    let (_p, mut s) = open("lists-io");
    let pats = default_patterns();
    let points = s.data_points(&pats).unwrap();
    let rows = lists::io_rows(&mut s, &pats);
    assert_eq!(rows.len(), points.len());
    for (r, p) in rows.iter().zip(&points) {
        assert_eq!((&r.code, &r.device), (&p.code, &p.device));
    }
}
