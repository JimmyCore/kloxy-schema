//! The address book of the company folder and the parties of the open project: a company of the book joins the
//! project as one undo step, a change in the book reaches the open project and every project when it opens, an import
//! from a file fills the book.

use kxcore::Workspace;
use kxproject::addressbook::{BookCompany, BookPerson};
use kxproject::{Company, PartyRole, Project};

fn open(path: &std::path::Path) -> Workspace {
    let w = Workspace::open(path);
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w
}

fn muster() -> BookCompany {
    BookCompany {
        company: Company { name: "Elektro Muster AG".into(), ..Company::default() },
        people: vec![BookPerson { name: "Anna Muster".into(), ..BookPerson::default() }],
        ..BookCompany::default()
    }
}

fn company_names(file: &std::path::Path) -> Vec<String> {
    Project::read(file).unwrap().objects().companies.iter().map(|(_, c)| c.name.clone()).collect()
}

#[test]
fn a_company_of_the_book_joins_the_project_and_follows_the_book_in_every_project() {
    let a = kxtest::Projekt::mehrzweckhalle("kxcore-book-a");
    let b = kxtest::Projekt::mehrzweckhalle("kxcore-book-b");
    let firma = a.firma();
    let _here = kxcore::projdata::CompanyDirHere::enter(&firma);

    let mut w = open(a.path());
    assert!(w.project_create().ok);
    let out = w.address_book_set("", muster()).unwrap();
    assert_eq!(out.key, "F0001");
    let anna = out.book.company("F0001").unwrap().people[0].key.clone();

    // the installer of the project, with a contact: one undo step
    let r = w.project_party_add(PartyRole::Installer, "F0001", &[anna]);
    assert!(r.ok, "{}", r.message);
    let parties = w.project_parties();
    assert_eq!(parties.len(), 1);
    assert_eq!(
        (parties[0].company.as_str(), parties[0].role_label.as_str(), parties[0].contacts.clone(), parties[0].linked),
        ("Elektro Muster AG", "Installateur", vec!["Anna Muster".to_string()], true)
    );
    let file_a = a.path().with_extension("kxp");
    assert_eq!(company_names(&file_a), ["Elektro Muster AG"], "saved in the project file");
    assert!(w.undo());
    assert!(w.project_parties().is_empty());
    assert!(company_names(&file_a).is_empty(), "undo takes it out of the file");
    assert!(w.redo());
    assert_eq!(w.project_parties().len(), 1);

    // a second project uses the same company
    let mut w2 = open(b.path());
    assert!(w2.project_create().ok);
    assert!(w2.project_party_add(PartyRole::Client, "F0001", &[]).ok);
    let file_b = b.path().with_extension("kxp");
    drop(w2);

    // changed once in the book: the open project follows at once, the other one when it opens
    let mut c = w.address_book().unwrap().company("F0001").unwrap().clone();
    c.company.name = "Elektro Muster Bern AG".into();
    let out = w.address_book_set("F0001", c).unwrap();
    assert!(out.message.contains("1 Adressen im Projekt nachgeführt"), "{}", out.message);
    assert_eq!(w.project_parties()[0].company, "Elektro Muster Bern AG");
    assert_eq!(company_names(&file_a), ["Elektro Muster Bern AG"]);
    assert_eq!(company_names(&file_b), ["Elektro Muster AG"], "not open: not yet");
    let w2 = open(b.path());
    assert_eq!(w2.project_parties()[0].company, "Elektro Muster Bern AG", "follows when it opens");
    assert_eq!(company_names(&file_b), ["Elektro Muster Bern AG"]);

    // removing the party takes the company and its contact out of the project, undo brings them back
    let id = w.project_parties()[0].id;
    let r = w.project_party_remove(id);
    assert!(r.ok, "{}", r.message);
    assert!(company_names(&file_a).is_empty());
    assert!(Project::read(&file_a).unwrap().objects().people.is_empty());
    assert!(w.undo());
    assert_eq!(company_names(&file_a), ["Elektro Muster Bern AG"]);
}

#[test]
fn a_file_of_addresses_fills_the_book_and_a_schematic_without_project_is_told() {
    let a = kxtest::Projekt::mehrzweckhalle("kxcore-book-import");
    let firma = a.firma();
    let _here = kxcore::projdata::CompanyDirHere::enter(&firma);
    let mut w = open(a.path());
    let csv = a.dir().join("adressen.csv");
    std::fs::write(&csv, "Firma;Ort;Kontakt\nPlaner GmbH;Zürich;Peter Plan\nElektro Muster AG;Bern;\n").unwrap();
    let out = w.address_book_import(&csv).unwrap();
    assert_eq!(out.merged.map(|m| (m.added, m.people)), Some((2, 1)), "{}", out.message);
    assert_eq!(w.address_book().unwrap().companies.len(), 2);
    assert_eq!(w.address_book_import(&csv).unwrap().merged.map(|m| m.added), Some(0), "the same file again adds nothing");
    // no project yet: parties need one
    let r = w.project_party_add(PartyRole::Planner, "F0001", &[]);
    assert!(!r.ok && r.message.contains("Projekt"), "{}", r.message);
    assert!(w.address_book_set("", BookCompany::default()).is_err(), "a company needs a name");
}

#[test]
fn failed_address_refresh_keeps_the_open_project_and_external_revision() {
    let a = kxtest::Projekt::mehrzweckhalle("book-conflict");
    let _here = kxcore::projdata::CompanyDirHere::enter(a.firma());
    let mut w = open(a.path());
    assert!(w.project_create().ok);
    let key = w.address_book_set("", muster()).unwrap().key;
    assert!(w.project_party_add(PartyRole::Installer, &key, &[]).ok);
    let link = w.doc.project.as_ref().unwrap();
    let before = link.project.clone();
    let file = link.file.clone();
    let changed = format!("{}\n", before.to_text());
    std::fs::write(&file, &changed).unwrap();
    let mut company = muster();
    company.company.name = "New name".into();
    let result = w.address_book_set(&key, company).unwrap();
    assert!(result.message.contains("nicht gespeichert"), "{}", result.message);
    assert_eq!(w.doc.project.as_ref().unwrap().project, before);
    assert_eq!(std::fs::read_to_string(file).unwrap(), changed);
}
