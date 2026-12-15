//! Offers of the project: positions from the model, sent with their values frozen, and a device deleted afterwards
//! shows as the changed quantity against the sent offer.

use kxcore::offers::OfferIn;
use kxcore::{exec, Workspace};
use kxproject::addressbook::BookCompany;
use kxproject::{Company, Money, OfferStatus, PartyRole};

#[test]
fn a_sent_offer_shows_the_quantity_a_deleted_device_changed() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-offers");
    let _here = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    assert!(!w.offers().has_project);
    assert!(w.project_create().ok);
    let key = w.address_book_set("", BookCompany { company: Company { name: "Gemeinde Nord".into(), ..Company::default() }, ..BookCompany::default() }).unwrap().key;
    assert!(w.project_party_add(PartyRole::Client, &key, &[]).ok);
    let client = w.offers().parties[0].0;

    // a draft numbered in the year, positions from the model
    let r = w.offer_new(client);
    assert!(r.ok, "{}", r.message);
    let row = w.offers().offers[0].clone();
    assert!(row.name.ends_with("-001 V1"), "{}", row.name);
    let r = w.offer_from_model(row.id);
    assert!(r.ok && r.message.contains("aus dem Modell"), "{}", r.message);
    assert!(w.offer_from_model(row.id).message.starts_with("0 Positionen"), "a second time adds nothing");
    let v = w.offer(row.id).unwrap();
    assert!(!v.positions.is_empty() && v.positions.iter().all(|x| x.input.counted && x.follows && x.quantity_used >= 1.0));

    // without prices in the article master the offer cannot go; with a price by hand it can
    assert!(!w.offer_send(row.id).ok);
    let mut x = OfferIn { number: v.number.clone(), date: v.date.clone(), customer: Some(client), vat: v.vat, ..OfferIn::default() };
    x.positions = v.positions.iter().map(|p| kxcore::offers::PositionIn { from_article: false, price: 10_000, ..p.input.clone() }).collect();
    let r = w.offer_set(row.id, x);
    assert!(r.ok, "{}", r.message);
    let r = w.offer_send(row.id);
    assert!(r.ok, "{}", r.message);
    let sent = w.offer(row.id).unwrap();
    assert_eq!(sent.status, OfferStatus::Sent);
    assert!(!sent.editable && sent.diffs.is_empty() && sent.positions.iter().all(|x| !x.follows));
    assert_eq!(sent.totals.net, Money(sent.positions.iter().map(|x| x.amount.0).sum()));

    // a device of the first position is deleted: the sent offer shows one less
    let first = &sent.positions[0];
    let devices = w.doc.devices();
    let mut pages: Vec<i64> = devices.placements().iter().map(|x| x.page).collect();
    pages.dedup();
    let (page, sym) = pages
        .iter()
        .find_map(|pg| w.doc.model(*pg)?.devices.iter().find(|d| d.role == kxmodel::Role::Main && d.article.trim() == first.input.count_article && !d.tag().is_empty()).map(|d| (*pg, d.id)))
        .expect("a device of the first position");
    w.select_ids(page, [sym]);
    assert!(exec(&mut w, "mod.delete").ok);
    let after = w.offer(row.id).unwrap();
    assert_eq!(after.diffs.len(), 1, "{:?}", after.diffs);
    let d = &after.diffs[0];
    assert_eq!((d.index, d.stated_quantity - d.quantity_now, d.delta), (0, 1.0, Money(-10_000)));
    assert!(after.diff_total.0 < 0);

    // accepted; a new version follows the model again
    assert!(w.offer_decide(row.id, true).ok);
    assert!(!w.offer_set(row.id, OfferIn { customer: Some(client), ..OfferIn::default() }).ok, "an accepted offer is frozen");
    let r = w.offer_new_version(row.id);
    assert!(r.ok && r.message.contains("V2"), "{}", r.message);
    let v2 = w.offers().offers.iter().find(|o| o.name.ends_with("V2")).unwrap().id;
    assert!(w.offer(v2).unwrap().editable);
    assert!(w.undo());
    assert!(w.offers().offers.iter().all(|o| !o.name.ends_with("V2")));
}

#[test]
fn quantities_are_counted_over_every_schematic_of_the_project_and_on_a_kloxy_schematic() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-offers-all");
    let _here = kxcore::projdata::CompanyDirHere::enter(p.firma());
    // the conversion reads the EWF session
    let mut w = super::ewf_store(p.path());
    assert!(w.project_create().ok);
    let key = w.address_book_set("", BookCompany { company: Company { name: "Gemeinde Nord".into(), ..Company::default() }, ..BookCompany::default() }).unwrap().key;
    assert!(w.project_party_add(PartyRole::Client, &key, &[]).ok);
    let client = w.offers().parties[0].0;
    assert!(w.offer_new(client).ok);
    let id = w.offers().offers[0].id;
    assert!(w.offer_from_model(id).ok);
    let alone = w.offer(id).unwrap();
    assert!(alone.notes.is_empty(), "{:?}", alone.notes);
    // a counted position of terminals, which every schematic draws on its own
    let terminals = kxcore::offers::PositionIn { text: "Klemmen".into(), unit: "St".into(), counted: true, what: kxproject::Counted::Terminals, price: 100, ..Default::default() };
    let mut x = OfferIn { number: alone.number.clone(), customer: Some(client), vat: alone.vat, ..OfferIn::default() };
    x.positions = alone.positions.iter().map(|p| p.input.clone()).chain([terminals]).collect();
    assert!(w.offer_set(id, x).ok);
    let one = w.offer(id).unwrap();
    let (devices, terminals_one) = (one.positions[0].quantity_used, one.positions.last().unwrap().quantity_used);
    assert!(terminals_one > 0.0);

    // the same schematic in kloxy format joins the project: its devices are the same ones, its terminals are more
    assert!(exec(&mut w, "file.tokloxy").ok);
    let kxs = p.path().with_extension("kxs");
    let mut k = Workspace::open(&kxs);
    assert!(k.doc.kloxy.is_some() && k.doc.session.is_none(), "{:?}", k.doc.error);
    let r = k.project_add_to(&p.path().with_extension("kxp"));
    assert!(r.ok, "{}", r.message);
    // the EWF schematic opens again and finds the second one in its project
    drop(w);
    let mut w = super::ewf_store(p.path());
    let both = w.offer(id).unwrap();
    assert!(both.notes.is_empty(), "{:?}", both.notes);
    assert_eq!(both.positions[0].quantity_used, devices, "a device drawn twice counts once");
    assert_eq!(both.positions.last().unwrap().quantity_used, 2.0 * terminals_one, "the terminals of both schematics");

    // the offer opens on the kloxy schematic and counts the same
    let on_kloxy = k.offer(id).unwrap();
    assert!(on_kloxy.notes.iter().all(|n| !n.contains("EWF")), "{:?}", on_kloxy.notes);
    assert_eq!(on_kloxy.positions[0].quantity_used, devices);
    assert_eq!(on_kloxy.positions.last().unwrap().quantity_used, 2.0 * terminals_one);
}
