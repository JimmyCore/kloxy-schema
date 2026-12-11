//! The list of problems: severity and source of every entry.

use kxcore::Workspace;

#[test]
fn problems_are_listed_with_severity_and_source() {
    let proj = kxtest::Projekt::mehrzweckhalle("problems");
    let mut w = Workspace::open(proj.path());
    let list = w.doc.problems();
    assert!(!list.is_empty(), "the sample reports warnings");
    for p in &list {
        assert!(["fehler", "warnung", "hinweis"].contains(&p.severity));
        assert!(["Verbindung", "Abgleich"].contains(&p.source));
        assert!(!p.text.is_empty());
    }
}
