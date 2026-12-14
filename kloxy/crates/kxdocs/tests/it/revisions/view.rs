//! The revision view: marks of the open revision, comparison with a released state, the question on opening, and the
//! parts of the revision PDF.

use kxdocs::revisions::{open_index, ChangeRec, Revision, RevisionFolder};
use kxdocs::revview::{self as rv, RevView};
use kxewf::session::Session;

fn started(tag: &str) -> (kxtest::Projekt, RevisionFolder, Session) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let f = RevisionFolder::beside(p.path()).expect("folder beside the project");
    f.start(p.path()).expect("start");
    let s = Session::open(p.path()).unwrap();
    (p, f, s)
}

#[test]
fn marks_show_a_fresh_change_and_compare_finds_it_on_the_sheet() {
    let (_p, f, mut s) = started("kxdocs-revview-marks");
    let mut v = RevView::default();
    // only the released base state: its stored list has nothing
    let m = v.marks(&mut s, Some(&f), None, 1);
    assert_eq!((m.id.as_str(), m.open), ("r001", false));
    assert!(m.marks.is_empty() && !m.message.is_empty());
    assert_eq!(v.marks(&mut s, None, None, 1).message, kxdocs::revisions::NOT_A_PROJECT);

    f.begin("", None, None).unwrap();
    let page = s.page_nums()[0];
    s.add_text(page, [50.0, 50.0], "neu", 3.5).expect("text added");
    let m = v.marks(&mut s, Some(&f), None, 2);
    assert!(m.open);
    assert!(m.marks.iter().any(|x| x.page == page && x.new_box.is_some()), "{:?}", m.marks);
    // the same state is answered from the cache
    assert_eq!(v.marks(&mut s, Some(&f), None, 2), m);

    let c = v.compare(&mut s, &f, "r001", page).unwrap();
    assert!(c.existed);
    assert!(!c.changes.is_empty());
    assert!(v.compare(&mut s, &f, "x", page).is_err());
    let (h, items) = v.old_page(&f, "r001", page).unwrap();
    assert!(h.paper[2] > 0.0 && !items.is_empty());
    assert!(v.old_page(&f, "r001", 99_999).is_err());
    let open_id = {
        let st = f.store().unwrap();
        st.revisions[open_index(&st).unwrap()].id.clone()
    };
    assert!(v.old_page(&f, &open_id, page).is_err(), "an open revision has no saved state");
    v.forget();
    assert!(v.old_page(&f, "r001", page).is_ok());
}

#[test]
fn opening_a_released_schema_asks_for_a_new_revision() {
    let (p, f, mut s) = started("kxdocs-revview-ask");
    let a = rv::open_ask(&mut s, &f);
    assert!(a.ask);
    assert_eq!(a.differs, 0);
    assert_eq!(a.last_index, f.store().unwrap().revisions[0].index);
    assert!(!a.next_index.is_empty() && a.next_index != a.last_index);
    let page = s.page_nums()[0];
    s.add_text(page, [50.0, 50.0], "danach", 3.5).unwrap();
    assert!(rv::open_ask(&mut s, &f).differs > 0);
    f.begin("", None, None).unwrap();
    assert!(!rv::open_ask(&mut s, &f).ask, "an open revision: nothing to ask");
    let none = RevisionFolder::beside(&p.path().with_file_name("gibtsnicht.ewf")).unwrap();
    assert!(!rv::open_ask(&mut s, &none).ask);
}

fn change(page: i64, what: &str, b: Option<[f64; 4]>, excluded: bool) -> ChangeRec {
    ChangeRec { page, kind: "neu".into(), what: what.into(), key: what.into(), new_box: b, old_box: None, manual: false, excluded, edited: false, new_objs: vec![], old_objs: vec![] }
}

#[test]
fn the_pdf_parts_mark_each_change_and_list_them() {
    let rev = Revision {
        id: "r002".into(),
        index: "B".into(),
        date: "2026-12-08".into(),
        author: "AW".into(),
        title: "Pumpe".into(),
        status: String::new(),
        frozen: false,
        changes: vec![
            change(3, "K1 neu", Some([10.0, 10.0, 40.0, 30.0]), false),
            change(3, "weg", Some([0.0, 0.0, 1.0, 1.0]), true),
            change(5, "ohne Ort", None, false),
            change(0, "allgemein", None, false),
        ],
        check: None,
    };
    assert_eq!(rv::changed_pages(&rev), vec![3, 5]);
    let mut items = Vec::new();
    rv::annotate(&mut items, &rev, 3);
    assert_eq!(items.len(), 3, "cloud, triangle and index for the one change with a place");
    rv::annotate(&mut items, &rev, 5);
    assert_eq!(items.len(), 3, "a change without a place gets no cloud");
    assert_eq!(rv::change_list_pages(&rev, "Halle").len(), 1);
    let long = Revision { changes: (0..120).map(|i| change(i, &format!("Änderung {i}"), None, false)).collect(), ..rev.clone() };
    assert!(rv::change_list_pages(&long, "Halle").len() >= 2);
    assert_eq!(rv::pdf_name("Halle.ewf", Some("B")), "Halle_Index_B.pdf");
    assert_eq!(rv::pdf_name("Halle", None), "Halle_Revision.pdf");
}

/// The words on the pages of a PDF part, one string.
fn words(pages: &[kxewf::pdf::PdfPage]) -> String {
    pages
        .iter()
        .flat_map(|p| p.items.iter())
        .filter_map(|i| match &i.prim {
            kxewf::draw::Prim::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_check_record_page_tells_the_result_the_reason_and_the_findings() {
    use kxmodel::norm::{Finding, Group, RuleId, Severity};
    use kxmodel::pipeline::{Counts, Gate, Layer, Report, StepReport, StepStatus, Target, Trigger};
    let finding = Finding::new(RuleId::DevLoose, 12, vec![], None, "K1 hängt lose").with_severity(Severity::Error);
    let counts = Counts::of(std::slice::from_ref(&finding));
    let step = StepReport { name: "Geräte".into(), run: Target::Group(Group::Connections), status: StepStatus::Ran, note: String::new(), ms: 1, found: vec![finding], counts };
    let report = Report {
        pipeline: "Freigabe".into(),
        layer: Layer::Project,
        trigger: Trigger::Release,
        at: 1,
        ms: 1,
        gate: Gate::default(),
        red: true,
        counts,
        steps: vec![step],
        overridden: Some("Der Kunde hat die Lücke abgenommen".into()),
    };
    let rev = Revision {
        id: "r002".into(),
        index: "B".into(),
        date: String::new(),
        author: String::new(),
        title: String::new(),
        status: String::new(),
        frozen: true,
        changes: vec![],
        check: Some(report.clone()),
    };
    let text = words(&rv::check_record_pages(&rev, "Halle"));
    for expected in ["Prüfbericht", "Halle, Index B", "rot, trotzdem freigegeben", "Begründung:", "Der Kunde hat die Lücke abgenommen", "1 Fehler, 0 Warnungen, 0 Hinweise", "Blatt 12: K1 hängt lose"]
    {
        assert!(text.contains(expected), "{expected} missing in\n{text}");
    }
    let green = Revision { check: Some(Report { red: false, overridden: None, counts: Counts::default(), steps: vec![], ..report }), ..rev.clone() };
    let text = words(&rv::check_record_pages(&green, "Halle"));
    assert!(text.contains("Ergebnis: grün") && !text.contains("Begründung"), "{text}");
    assert!(rv::check_record_pages(&Revision { check: None, ..rev.clone() }, "Halle").is_empty(), "no check, no record");
    let many = Revision {
        check: Some(Report {
            steps: (0..80)
                .map(|i| StepReport {
                    name: format!("Schritt {i}"),
                    ..green.check.clone().unwrap().steps.first().cloned().unwrap_or_else(|| StepReport {
                        name: String::new(),
                        run: Target::Group(Group::Connections),
                        status: StepStatus::Ran,
                        note: String::new(),
                        ms: 0,
                        found: vec![],
                        counts: Counts::default(),
                    })
                })
                .collect(),
            ..green.check.clone().unwrap()
        }),
        ..rev
    };
    assert!(rv::check_record_pages(&many, "Halle").len() >= 2, "a long record goes on to the next page");
}
