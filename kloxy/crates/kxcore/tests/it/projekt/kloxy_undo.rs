//! A change of the project file made while a kloxy schematic is open is one undo step of that schematic.

use kxcore::{exec, Workspace};
use kxproject::addressbook::BookCompany;
use kxproject::{Company, PartyRole, Project};

fn companies(file: &std::path::Path) -> usize {
    Project::read(file).unwrap().objects().companies.iter().count()
}

#[test]
fn a_party_added_on_a_kloxy_schematic_is_undone_and_done_again_with_it() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxs-project-undo");
    let firma = p.firma();
    let _here = kxcore::projdata::CompanyDirHere::enter(&firma);
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    drop(ewf);

    let mut w = Workspace::open_ewf(&p.path().with_extension("kxs"));
    assert!(w.doc.kloxy.is_some() && w.doc.session.is_none(), "{:?}", w.doc.error);
    let made = w.project_create();
    assert!(made.ok, "{}", made.message);
    let file = p.path().with_extension("kxp");
    let book = BookCompany { company: Company { name: "Elektro Muster AG".into(), ..Company::default() }, ..BookCompany::default() };
    let key = w.address_book_set("", book).unwrap().key;

    let steps = w.doc.can_undo();
    let r = w.project_party_add(PartyRole::Installer, &key, &[]);
    assert!(r.ok, "{}", r.message);
    assert!(w.doc.can_undo() && (!steps || w.project_parties().len() == 1));
    assert_eq!(companies(&file), 1);

    assert!(w.undo());
    assert!(w.project_parties().is_empty());
    assert_eq!(companies(&file), 0, "undo takes it out of the project file");
    assert!(w.redo());
    assert_eq!(w.project_parties().len(), 1);
    assert_eq!(companies(&file), 1, "redo brings it back");

    // a new change drops what could have been done again
    assert!(w.undo());
    let r = w.project_party_add(PartyRole::Client, &key, &[]);
    assert!(r.ok, "{}", r.message);
    assert!(!w.redo(), "nothing left to do again");
    assert_eq!(w.project_parties().len(), 1);
}
