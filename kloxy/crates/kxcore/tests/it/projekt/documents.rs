//! Documents of the project and their issue: a document per sheet that follows its sheet and takes the kind class its
//! sheet suggests, documents without a sheet held the same way, released documents go to a party with the revision
//! they have then, a newer revision of the sheet shows as outdated at the party, and the AI reads who holds what. On
//! the sample project Mehrzweckhalle Nord (own project).

use kxcore::documents::DocumentIn;
use kxcore::Workspace;
use kxplant::structure::PagePatch;
use kxproject::addressbook::BookCompany;
use kxproject::{Company, DocumentKind, IssuePurpose, PartyRole, Release};
use serde_json::json;

fn open() -> (kxtest::Projekt, Workspace) {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-documents");
    let _here = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    assert!(w.project_create().ok);
    let key = w.address_book_set("", BookCompany { company: Company { name: "Elektro Muster AG".into(), ..Company::default() }, ..BookCompany::default() }).unwrap().key;
    assert!(w.project_party_add(PartyRole::Client, &key, &[]).ok);
    (p, w)
}

#[test]
fn a_document_per_sheet_follows_its_sheet_and_is_undone() {
    let (_p, mut w) = open();
    assert!(w.documents().documents.is_empty());
    let r = w.documents_sync();
    assert!(r.ok && r.message.contains("angelegt"), "{}", r.message);
    let docs = w.documents().documents;
    assert_eq!(docs.len(), w.doc.page_nums().len(), "one document per sheet");
    assert!(docs.iter().all(|d| !d.title.is_empty() && d.release == Release::Draft));
    assert!(docs.iter().any(|d| d.plant == "=L01"), "{:?}", docs.iter().map(|d| &d.plant).collect::<Vec<_>>());
    // a circuit sheet gets its kind class without typing; a principle sheet has no usual one
    let principle = w.doc.principle_pages();
    for d in &docs {
        let n: i64 = d.number.parse().unwrap();
        if principle.contains(&n) {
            assert_eq!(d.dcc, "", "principle sheet {n}");
        } else if w.doc.model(n).is_some_and(|m| m.kind.value == kxmodel::SheetKind::Electrical) && !w.doc.list_overview().sheets.iter().any(|s| s.page == n) {
            assert_eq!(d.dcc, "EFS", "circuit sheet {n}");
        }
    }
    assert!(docs.iter().any(|d| d.dcc == "EFS"));
    assert!(w.documents_sync().message.contains("überein"), "a second time changes nothing");

    // the sheet gets a new revision index: the document follows, release and number stay
    let page = w.doc.page_nums()[1];
    let before = docs.iter().find(|d| d.number == page.to_string()).unwrap().clone();
    w.page_props_set(page, &PagePatch { idx: Some("B".into()), ..PagePatch::default() }).unwrap();
    assert!(w.documents_sync().message.contains("1 nachgeführt"));
    let after = w.documents().documents.into_iter().find(|d| d.number == page.to_string()).unwrap();
    assert_eq!((after.revision.as_str(), after.release), ("B", before.release));
    assert!(w.undo());
    assert_eq!(w.documents().documents.into_iter().find(|d| d.number == page.to_string()).unwrap().revision, before.revision);
}

#[test]
fn released_documents_go_to_a_party_and_a_newer_revision_shows_as_outdated() {
    let (_p, mut w) = open();
    assert!(w.documents_sync().ok);
    let party = w.documents().parties[0].0;
    let list = w.documents().documents;
    let (a, b) = (list[1].clone(), list[2].clone());

    // a draft goes for approval, not for execution
    let r = w.issue_new(party, IssuePurpose::Execution, &[a.id]);
    assert!(!r.ok && r.message.contains("nicht freigegeben"), "{}", r.message);
    assert!(w.issue_new(party, IssuePurpose::Approval, &[a.id]).ok);
    assert!(!w.issue_new(party, IssuePurpose::Approval, &[]).ok, "nothing chosen");

    // released ones go for execution; the party holds the revision they had
    for d in [&a, &b] {
        let x = DocumentIn { number: d.number.clone(), title: d.title.clone(), kind: d.kind, dcc: "EFS".into(), revision: d.revision.clone(), release: Release::Released };
        assert!(w.document_set(d.id, x).ok);
    }
    let r = w.issue_new(party, IssuePurpose::Execution, &[a.id, b.id]);
    assert!(r.ok, "{}", r.message);
    let out = w.documents();
    assert_eq!(out.issues.len(), 2);
    let row = out.documents.iter().find(|d| d.id == a.id).unwrap();
    assert_eq!(row.issued.len(), 1, "one line per party, its latest issue");
    assert!(!row.issued[0].outdated && row.issued[0].purpose == "Zur Ausführung");

    // the sheet gets a newer revision: what the party holds is outdated
    let page: i64 = a.number.parse().unwrap();
    w.page_props_set(page, &kxplant::structure::PagePatch { idx: Some("C".into()), ..Default::default() }).unwrap();
    assert!(w.documents_sync().ok);
    let row = w.documents().documents.into_iter().find(|d| d.id == a.id).unwrap();
    assert_eq!(row.revision, "C");
    assert!(row.issued[0].outdated, "{:?}", row.issued);

    // the AI reads which revision the party holds, and what went out with each issue
    w.ai.agents = kxagents::agents::Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    let z = w.ai_new_task(1).unwrap();
    let (docs, _) = w.ai_tool(z, "read_project", &json!({ "what": "documents" })).unwrap();
    let held = docs["documents"].as_array().unwrap().iter().find(|d| d["number"] == a.number.as_str()).unwrap()["issued"][0].clone();
    assert_eq!((held["revision"].as_str(), held["outdated"].as_bool()), (Some(a.revision.as_str()), Some(true)), "{held}");
    let (issues, _) = w.ai_tool(z, "read_project", &json!({ "what": "issues" })).unwrap();
    assert_eq!(issues["issues"][1]["documents"].as_array().map(Vec::len), Some(2), "{issues}");

    // an issue is removed from the record, and it comes back with undo
    let issue = w.documents().issues[1].id;
    assert!(w.issue_remove(issue).ok);
    assert_eq!(w.documents().issues.len(), 1);
    assert!(w.undo());
    assert_eq!(w.documents().issues.len(), 2);
}

#[test]
fn a_document_without_a_sheet_is_held_and_issued_like_a_sheet() {
    let (_p, mut w) = open();
    let report = DocumentIn { title: "Funktionsbeschrieb Lüftung".into(), kind: DocumentKind::Report, revision: "A".into(), release: Release::Released, ..DocumentIn::default() };
    assert!(w.document_add(report.clone()).ok);
    assert!(!w.document_add(DocumentIn::default()).ok, "neither number nor title");
    let d = w.documents().documents.into_iter().find(|d| d.title == report.title).expect("the report");
    assert_eq!((d.kind, d.revision.as_str()), (DocumentKind::Report, "A"));
    assert!(w.document_set(d.id, DocumentIn { revision: "B".into(), ..report.clone() }).ok, "its revision is typed");
    let party = w.documents().parties[0].0;
    assert!(w.issue_new(party, IssuePurpose::Execution, &[d.id]).ok);
    let r = w.document_remove(d.id);
    assert!(!r.ok && r.message.contains("Planversand"), "{}", r.message);
    assert!(w.undo(), "the issue goes");
    assert!(w.document_remove(d.id).ok);
    assert!(w.documents().documents.iter().all(|x| x.title != report.title));
    assert!(w.undo());
    assert!(w.documents().documents.iter().any(|x| x.title == report.title), "back with undo");
    assert!(w.documents_sync().ok);
    let sheet = w.documents().documents.into_iter().find(|x| x.kind == DocumentKind::Sheet).unwrap();
    assert!(!w.document_remove(sheet.id).ok, "a sheet's document goes with its sheet");
}

#[test]
fn function_book_is_issued_by_revision_and_exports_the_authored_chapter() {
    let (_project, mut w) = open();
    let (ids, _) = w.doc.engineering_rows_add("plant", vec![vec![("code".into(), "H99".into()), ("name".into(), "Heizgruppe".into())]]).unwrap();
    let chapter = w.function_book(None, None).unwrap().chapters.into_iter().find(|c| c.id == ids[0]).unwrap();
    let mut next = chapter.description.clone();
    next.chapter = "Pumpe aus bei Frostgefahr & Störung".into();
    w.save_description(kxcore::functions::Draft { plant: chapter.id, previous: chapter.description, next: next.clone() }).unwrap();
    assert!(w.register_description("A".into()).ok);
    let docs = w.documents();
    let id = docs.documents.iter().find(|d| d.number == "FB").unwrap().id;
    let party = docs.parties[0].0;
    assert!(w.issue_new(party, IssuePurpose::Approval, &[id]).ok);
    let temp = kxtest::Temp::new("function-exports");
    let word = temp.path().join("book.docx");
    let pdf = temp.path().join("book.pdf");
    w.export_description(&word).unwrap();
    w.export_description(&pdf).unwrap();
    let data = std::fs::read(word).unwrap();
    let xml = kxcatalog::zip::Archive::open(&data, "Word").unwrap().text("word/document.xml").unwrap().unwrap();
    assert!(xml.contains("Pumpe aus bei Frostgefahr &amp; Störung"));
    assert!(std::fs::read(pdf).unwrap().starts_with(b"%PDF"));
    let mut changed = next.clone();
    changed.chapter = "Geändert".into();
    w.save_description(kxcore::functions::Draft { plant: chapter.id, previous: next, next: changed }).unwrap();
    assert!(!w.issue_new(party, IssuePurpose::Approval, &[id]).ok);
    assert!(w.register_description("B".into()).ok);
}
