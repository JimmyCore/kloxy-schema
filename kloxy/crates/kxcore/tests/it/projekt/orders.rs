//! Orders: an accepted offer becomes an order in one step and its plants count as ordered; a device deleted after
//! sending becomes a change order once; orders go to the ERP folder and its customers into the address book.

use kxcore::offers::{OfferIn, PositionIn};
use kxcore::{exec, Workspace};
use kxproject::addressbook::BookCompany;
use kxproject::{Company, OrderKind, OrderStatus, PartyRole};

#[test]
fn an_accepted_offer_becomes_an_order_and_a_later_change_a_change_order() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-orders");
    let firma = p.firma();
    let _here = kxcore::projdata::CompanyDirHere::enter(firma.clone());
    let mut w = Workspace::open_ewf(p.path());
    assert!(w.project_create().ok);
    let key = w.address_book_set("", BookCompany { company: Company { name: "Gemeinde Nord".into(), ..Company::default() }, ..BookCompany::default() }).unwrap().key;
    assert!(w.project_party_add(PartyRole::Client, &key, &[]).ok);
    let client = w.offers().parties[0].0;

    // an offer from the model with prices by hand, sent
    assert!(w.offer_new(client).ok);
    let id = w.offers().offers[0].id;
    assert!(w.offer_from_model(id).ok);
    let v = w.offer(id).unwrap();
    let positions = v.positions.iter().map(|x| PositionIn { from_article: false, price: 10_000, ..x.input.clone() }).collect();
    assert!(w.offer_set(id, OfferIn { number: v.number.clone(), date: v.date.clone(), customer: Some(client), vat: v.vat, positions, ..OfferIn::default() }).ok);
    assert!(w.offer_send(id).ok);
    assert!(!w.order_from_offer(id).ok, "only an accepted offer becomes an order");
    assert_eq!(w.project_structure().plants[0].status, "Offeriert");

    // accepted: one step makes the order, its plants are ordered
    assert!(w.offer_decide(id, true).ok);
    let r = w.order_from_offer(id);
    assert!(r.ok, "{}", r.message);
    let orders = w.offers().orders;
    assert_eq!(orders.len(), 1);
    let sent = w.offer(id).unwrap();
    assert_eq!((orders[0].kind, orders[0].amount, orders[0].number.as_str()), (OrderKind::Contract, Some(sent.totals.gross), sent.number.as_str()));
    assert_eq!(sent.order, Some(orders[0].id));
    assert_eq!(w.project_structure().plants[0].status, "Beauftragt");
    assert!(!w.order_from_offer(id).ok, "one order per offer");
    assert!(w.change_order_from_offer(id).message.starts_with("Kein Nachtrag"));

    // a device deleted: the difference becomes a change order, once
    let first = sent.positions[0].input.count_article.clone();
    let s = w.doc.session.as_ref().unwrap();
    let mut pages: Vec<i64> = s.devices().placements().iter().map(|x| x.page).collect();
    pages.dedup();
    let (page, sym) =
        pages.iter().find_map(|pg| s.model(*pg)?.devices.iter().find(|d| d.role == kxmodel::Role::Main && d.article.trim() == first && !d.tag().is_empty()).map(|d| (*pg, d.id))).unwrap();
    w.select_ids(page, [sym]);
    assert!(exec(&mut w, "mod.delete").ok);
    let r = w.change_order_from_offer(id);
    assert!(r.ok && r.message.contains("-N1"), "{}", r.message);
    let change = w.offers().orders.into_iter().find(|o| o.kind == OrderKind::ChangeOrder).unwrap();
    assert_eq!((change.parent.as_str(), change.amount), (sent.number.as_str(), Some(w.offer(id).unwrap().diff_total)));
    assert!(change.amount.unwrap().0 < 0);
    assert!(w.change_order_from_offer(id).message.starts_with("Kein Nachtrag"), "the same change only once");
    assert!(w.order_status(change.id, OrderStatus::Running).ok);
    assert!(w.undo());
    assert_eq!(w.offers().orders.iter().find(|o| o.id == change.id).unwrap().status, OrderStatus::Open);

    // the ERP: orders out, customers in
    let m = w.erp_write_orders().unwrap();
    assert!(m.starts_with("2 Aufträge neu"), "{m}");
    assert!(firma.join("erp").join("auftraege.xlsx").is_file());
    assert!(w.erp_write_orders().unwrap().starts_with("0 Aufträge neu, 2 nachgeführt"));
    assert!(w.erp_read_customers().is_err(), "no customer list yet");
    std::fs::write(firma.join("erp").join("kunden.csv"), "Firma;Ort;Kundennummer\nBau AG;Bern;D-1002\n").unwrap();
    let book = w.erp_read_customers().unwrap();
    assert!(book.book.companies.iter().any(|c| c.company.name == "Bau AG" && c.company.erp_number == "D-1002"));
}
