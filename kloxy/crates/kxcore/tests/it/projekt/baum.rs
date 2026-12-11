//! The project as one tree and the links of an object in both directions: from a plant to its offers and documents,
//! from an offer to its customer and plants. On the sample project Mehrzweckhalle Nord (own project).

use kxcore::Workspace;
use kxproject::addressbook::BookCompany;
use kxproject::{Company, ObjectId, PartyRole};

#[test]
fn an_object_shows_what_it_refers_to_and_what_refers_to_it() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-baum");
    let _here = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = Workspace::open(p.path());
    assert!(!w.project_tree().has_project);
    assert!(w.project_create().ok);
    let key = w.address_book_set("", BookCompany { company: Company { name: "Gemeinde Nord".into(), ..Company::default() }, ..BookCompany::default() }).unwrap().key;
    assert!(w.project_party_add(PartyRole::Client, &key, &[]).ok);
    let client = w.offers().parties[0].0;
    assert!(w.offer_new(client).ok);
    let offer = w.offers().offers[0].id;
    assert!(w.offer_from_model(offer).ok);
    assert!(w.documents_sync().ok);

    let tree = w.project_tree();
    let kinds: Vec<&str> = tree.groups.iter().map(|g| g.kind).collect();
    assert_eq!(kinds, ["plant", "party", "offer", "document"], "only kinds that exist, in order");
    let plant = tree.groups[0].items[0].id;
    assert!(tree.groups[0].items[0].label.contains("L01"), "{:?}", tree.groups[0].items[0]);

    // from the plant: the offer with a position on it and its documents refer to it
    let links = w.object_links(plant);
    let from: Vec<&str> = links.from.iter().map(|l| l.kind).collect();
    assert!(from.contains(&"offer") && from.contains(&"document"), "{from:?}");
    assert!(links.from.iter().any(|l| l.id == offer));

    // from the offer: the customer and the plant, both ways
    let links = w.object_links(offer);
    assert!(links.to.iter().any(|l| l.id == ObjectId::from(client_party(&w))), "{:?}", links.to);
    assert!(links.to.iter().any(|l| l.id == plant));
    assert!(w.object_links(ObjectId::Plant(kxproject::Id::from_u32(999))).to.is_empty(), "an object that is not there has no links");
}

fn client_party(w: &Workspace) -> kxproject::Id<kxproject::Party> {
    match w.offers().parties[0].0 {
        ObjectId::Party(p) => p,
        other => panic!("{other:?}"),
    }
}
