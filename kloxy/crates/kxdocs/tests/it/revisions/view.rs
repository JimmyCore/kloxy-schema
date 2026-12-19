//! The parts of the revision PDF.

use kxdocs::revisions::{ChangeRec, Revision};
use kxdocs::revview as rv;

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
        workshop_digest: None,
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
fn words(pages: &[kxprint::pdf::PdfPage]) -> String {
    pages
        .iter()
        .flat_map(|p| p.items.iter())
        .filter_map(|i| match &i.prim {
            kxmodel::draw::Prim::Text { text, .. } => Some(text.as_str()),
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
        workshop_digest: None,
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
