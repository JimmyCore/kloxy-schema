//! The company's address book: companies kept once, linked into projects, brought up to date in every project, read
//! from vCard, CSV and Excel.

use kxproject::addressbook::{import, link_company, link_person, refresh, AddressBook, BookCompany, BookFile, BookPerson, BookStore};
use kxproject::{Address, Company, Edit, Object, Party, PartyRole, Project};

fn book() -> AddressBook {
    let mut b = AddressBook::default();
    let c = Company {
        name: "Elektro Muster AG".into(),
        uid: "CHE-111.222.333".into(),
        address: Address { street: "Hauptstrasse 1".into(), postcode: "3000".into(), place: "Bern".into(), ..Address::default() },
        ..Company::default()
    };
    let key = b.add(BookCompany { company: c, people: vec![BookPerson { name: "Anna Muster".into(), function: "Projektleiterin".into(), ..BookPerson::default() }], ..BookCompany::default() });
    assert_eq!(key, "F0001");
    b
}

#[test]
fn a_company_changed_once_in_the_book_shows_in_all_five_projects() {
    let tmp = kxtest::Temp::new("kxproject-addressbook-five");
    let dir = tmp.path().to_path_buf();
    let store = BookFile::in_company(&dir);
    store.save(&book()).unwrap();

    // five projects use the company as installer, linked from the book
    let mut projects: Vec<Project> = (0..5)
        .map(|_| {
            let mut p = Project::new();
            let b = store.load().unwrap();
            let (company, _) = link_company(&mut p, &b, "F0001").unwrap();
            p.apply(&Edit::Add(Object::Party(Party { role: PartyRole::Installer, company, ..Party::default() }))).unwrap();
            let file = dir.join(format!("p{}.kxp", projects_len(&dir)));
            p.save(&file).unwrap();
            p
        })
        .collect();

    // changed once in the book
    let mut b = store.load().unwrap();
    let mut c = b.company("F0001").unwrap().clone();
    c.company.name = "Elektro Muster Bern AG".into();
    c.company.phone = "031 000 00 00".into();
    assert!(b.set("F0001", c));
    store.save(&b).unwrap();

    // every project brings its copy up to the book, the parties keep pointing at it
    let b = store.load().unwrap();
    for p in &mut projects {
        let (n, deltas) = refresh(p, &b).unwrap();
        assert_eq!((n, deltas.len()), (1, 1));
        let (_, company) = p.objects().companies.iter().next().unwrap();
        assert_eq!((company.name.as_str(), company.phone.as_str(), company.master_key.as_str()), ("Elektro Muster Bern AG", "031 000 00 00", "F0001"));
        let (_, party) = p.objects().parties.iter().next().unwrap();
        assert_eq!(p.label(party.company.into()), p.label(p.objects().companies.iter().next().unwrap().0.into()));
        assert_eq!(refresh(p, &b).unwrap().0, 0, "up to date: nothing more");
        // undo takes the refresh back
        p.revert(&deltas[0]).unwrap();
        assert_eq!(p.objects().companies.iter().next().unwrap().1.name, "Elektro Muster AG");
    }
}

fn projects_len(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir).map(|d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "kxp")).count()).unwrap_or(0)
}

#[test]
fn a_person_is_linked_with_its_company_once_and_follows_the_book() {
    let mut b = book();
    let anna = b.company("F0001").unwrap().people[0].key.clone();
    assert_eq!(anna, "P0001");
    let mut p = Project::new();
    let (person, deltas) = link_person(&mut p, &b, &anna).unwrap();
    assert_eq!(deltas.len(), 2, "company and person");
    let (again, none) = link_person(&mut p, &b, &anna).unwrap();
    assert_eq!((again, none.len()), (person, 0), "linked once");
    assert_eq!(p.objects().companies.len(), 1);
    let mut c = b.company("F0001").unwrap().clone();
    c.people[0].phone = "079 123 45 67".into();
    b.set("F0001", c);
    assert_eq!(refresh(&mut p, &b).unwrap().0, 1);
    let x = p.objects().people.get(person).unwrap();
    assert_eq!((x.phone.as_str(), x.master_key.as_str()), ("079 123 45 67", "P0001"));
    assert!(x.company.is_some());
    // gone from the book: the project keeps its copy
    b.remove("F0001");
    assert_eq!(refresh(&mut p, &b).unwrap().0, 0);
    assert_eq!(p.objects().companies.len(), 1);
    assert!(link_company(&mut Project::new(), &b, "F0001").is_err());
}

#[test]
fn vcards_from_outlook_become_companies_with_their_people() {
    let vcf = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Muster;Anna;;;\r\nFN:Anna Muster\r\nORG:Elektro Muster AG;Planung\r\nTITLE:Projektleiterin\r\nTEL;TYPE=HOME:031 999 99 99\r\nTEL;TYPE=WORK,VOICE:031 111 11 11\r\nEMAIL;TYPE=INTERNET:anna@example.ch\r\nADR;TYPE=WORK:;;Hauptstrasse 1;Bern;BE;3000;Schweiz\r\nURL:https://example.ch\r\nEND:VCARD\r\n\
BEGIN:VCARD\r\nVERSION:2.1\r\nN:Beispiel;Beat\r\nORG:Elektro Muster AG\r\nNOTE:lange Notiz\r\n  mit Fortsetzung\r\nEND:VCARD\r\n\
BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Hans Einzel\r\nTEL:044 222 22 22\r\nEND:VCARD\r\n";
    let b = import::read_file("kontakte.vcf", vcf.as_bytes()).unwrap();
    assert_eq!(b.companies.len(), 2);
    let m = &b.companies[0];
    assert_eq!(m.company.name, "Elektro Muster AG");
    assert_eq!(
        (m.company.address.street.as_str(), m.company.address.postcode.as_str(), m.company.address.place.as_str(), m.company.address.country.as_str()),
        ("Hauptstrasse 1", "3000", "Bern", "CH")
    );
    assert_eq!(m.company.web, "https://example.ch");
    let names: Vec<&str> = m.people.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Anna Muster", "Beat Beispiel"]);
    assert_eq!((m.people[0].phone.as_str(), m.people[0].function.as_str(), m.people[0].email.as_str()), ("031 111 11 11", "Projektleiterin", "anna@example.ch"));
    // a card without organisation is a company of its own
    assert_eq!((b.companies[1].company.name.as_str(), b.companies[1].company.phone.as_str()), ("Hans Einzel", "044 222 22 22"));
}

#[test]
fn a_table_from_excel_or_csv_merges_into_the_book_without_overwriting() {
    let csv = "Adressen Stand Dezember\n\nFirma;Strasse;PLZ;Ort;Telefon;Kontaktperson;Funktion\nElektro Muster AG;Neue Strasse 9;3000;Bern;031 555 55 55;Anna Muster;PL\nElektro Muster AG;;;;;Carla Neu;Bauleiterin\nPlaner GmbH;Weg 2;8000;Zürich;;;\n";
    let read = import::read_file("adressen.csv", csv.as_bytes()).unwrap();
    assert_eq!(read.companies.len(), 2);
    assert_eq!(read.companies[0].people.len(), 2);

    let mut b = book();
    let m = b.merge(read);
    assert_eq!((m.added, m.completed, m.people), (1, 1, 1), "Planer GmbH new, phone filled, Carla new; Anna already there");
    let e = b.company("F0001").unwrap();
    assert_eq!(e.company.address.street, "Hauptstrasse 1", "nothing in the book is overwritten");
    assert_eq!(e.company.phone, "031 555 55 55", "an empty field is filled");
    assert!(b.companies.iter().all(|c| !c.key.is_empty() && c.people.iter().all(|p| !p.key.is_empty())), "every entry gets a key");
    assert_eq!(b.find("zürich").len(), 1);
    assert_eq!(b.find("carla").len(), 1);

    // Excel: the same table as a workbook
    let sheet = kxcatalog::xlsx::Sheet { name: "Adressen".into(), rows: vec![vec!["Firma".into(), "Ort".into()], vec!["Excel AG".into(), "Basel".into()]] };
    let xlsx = kxcatalog::xlsx_write::write(&[sheet]);
    let x = import::read_file("adressen.xlsx", &xlsx).unwrap();
    assert_eq!(x.companies[0].company.address.place, "Basel");
    assert!(import::read_file("leer.csv", b"Spalte A;Spalte B\n1;2\n").unwrap_err().contains("Firmennamen"));
}
