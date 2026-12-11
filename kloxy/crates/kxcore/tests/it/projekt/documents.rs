//! Documents of the project and their issue: a document per sheet that follows its sheet, released documents go to a
//! party with the revision they have then, and a newer revision of the sheet shows as outdated at the party. On the
//! sample project Mehrzweckhalle Nord (own project).

use kxcore::documents::DocumentIn;
use kxcore::Workspace;
use kxplant::structure::PagePatch;
use kxproject::addressbook::BookCompany;
use kxproject::{Company, IssuePurpose, PartyRole, Release};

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

    // an issue is removed from the record, and it comes back with undo
    let issue = w.documents().issues[1].id;
    assert!(w.issue_remove(issue).ok);
    assert_eq!(w.documents().issues.len(), 1);
    assert!(w.undo());
    assert_eq!(w.documents().issues.len(), 2);
}
