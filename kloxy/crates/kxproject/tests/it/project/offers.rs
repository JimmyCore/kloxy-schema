use super::fixture::*;
use kxproject::*;

/// A draft offer to the client for the plant: data points counted in the model, price from the article master.
fn draft(s: &mut Sample) -> Id<Offer> {
    let position = OfferPosition {
        number: "531.100".into(),
        text: "Datenpunkt verdrahten".into(),
        unit: "St".into(),
        quantity: Quantity::Counted { count: Count { what: Counted::DataPoints, plant: Some(s.plant), article: String::new() }, frozen: None },
        price: Price::Article { number: "DP-VERDR".into(), frozen: None },
        plant: Some(s.plant),
    };
    add(&mut s.p, Object::Offer(Offer { number: "2026-014".into(), version: 1, customer: s.client, positions: vec![position], ..Default::default() }), offer)
}

fn get(s: &Sample, id: Id<Offer>) -> Offer {
    s.p.objects().offers.get(id).expect("offer").clone()
}

/// The offer with its counted quantity and price frozen and the given status.
fn frozen(s: &Sample, id: Id<Offer>, status: OfferStatus) -> Offer {
    let mut o = get(s, id);
    for p in &mut o.positions {
        if let Quantity::Counted { frozen, .. } = &mut p.quantity {
            *frozen = Some(24.0);
        }
        if let Price::Article { frozen, .. } = &mut p.price {
            *frozen = Some(Money(8_500));
        }
    }
    o.status = status;
    o
}

/// Freezes the offer and sends it.
fn send(s: &mut Sample, id: Id<Offer>) {
    let sent = frozen(s, id, OfferStatus::Sent);
    ok(&mut s.p, Edit::Set(id.into(), Object::Offer(sent)));
}

#[test]
fn an_offer_is_sent_only_with_every_value_frozen() {
    let mut s = sample();
    let id = draft(&mut s);
    let mut open = get(&s, id);
    open.status = OfferStatus::Sent;
    let e = refused(&mut s.p, Edit::Set(id.into(), Object::Offer(open)));
    assert!(e.to_string().contains("festgehalten"), "{e}");
    send(&mut s, id);
}

#[test]
fn a_sent_offer_changes_only_its_status() {
    let mut s = sample();
    let id = draft(&mut s);
    send(&mut s, id);
    let mut cheaper = get(&s, id);
    cheaper.positions[0].price = Price::Manual(Money(7_000));
    let e = refused(&mut s.p, Edit::Set(id.into(), Object::Offer(cheaper)));
    assert!(e.to_string().contains("eingefroren"), "{e}");
    let mut back = get(&s, id);
    back.status = OfferStatus::Draft;
    refused(&mut s.p, Edit::Set(id.into(), Object::Offer(back)));
    let mut accepted = get(&s, id);
    accepted.status = OfferStatus::Accepted;
    ok(&mut s.p, Edit::Set(id.into(), Object::Offer(accepted)));
}

#[test]
fn an_order_rests_on_an_accepted_offer_of_the_same_customer() {
    let mut s = sample();
    let id = draft(&mut s);
    send(&mut s, id);
    let order = Order { number: "A-77".into(), customer: s.client, offer: Some(id), plants: vec![s.plant], ..Default::default() };
    let e = refused(&mut s.p, Edit::Add(Object::Order(order.clone())));
    assert!(e.to_string().contains("nicht angenommen"), "{e}");
    let mut accepted = get(&s, id);
    accepted.status = OfferStatus::Accepted;
    ok(&mut s.p, Edit::Set(id.into(), Object::Offer(accepted)));
    refused(&mut s.p, Edit::Add(Object::Order(Order { customer: s.installer, ..order.clone() })));
    ok(&mut s.p, Edit::Add(Object::Order(order)));
}

#[test]
fn a_change_order_belongs_to_an_order_and_never_to_itself() {
    let mut s = sample();
    let main = add(&mut s.p, Object::Order(Order { number: "A-1".into(), customer: s.client, ..Default::default() }), order);
    let lonely = Order { number: "N-1".into(), kind: OrderKind::ChangeOrder, customer: s.client, ..Default::default() };
    refused(&mut s.p, Edit::Add(Object::Order(lonely.clone())));
    let change = add(&mut s.p, Object::Order(Order { parent: Some(main), ..lonely }), order);
    // the main order made a change order of its own change order: a circle
    let circle = Order { kind: OrderKind::ChangeOrder, parent: Some(change), ..s.p.objects().orders.get(main).expect("main").clone() };
    let e = refused(&mut s.p, Edit::Set(main.into(), Object::Order(circle)));
    assert!(e.to_string().contains("Kreis"), "{e}");
}

#[test]
fn the_status_of_a_plant_follows_offers_orders_and_progress() {
    let mut s = sample();
    assert_eq!(s.p.plant_status(s.plant), Some(PlantStatus::Planned));
    let id = draft(&mut s);
    assert_eq!(s.p.plant_status(s.plant), Some(PlantStatus::Planned), "a draft offers nothing yet");
    send(&mut s, id);
    assert_eq!(s.p.plant_status(s.plant), Some(PlantStatus::Offered));
    let mut accepted = get(&s, id);
    accepted.status = OfferStatus::Accepted;
    ok(&mut s.p, Edit::Set(id.into(), Object::Offer(accepted)));
    ok(&mut s.p, Edit::Add(Object::Order(Order { number: "A-77".into(), customer: s.client, offer: Some(id), plants: vec![s.plant], ..Default::default() })));
    assert_eq!(s.p.plant_status(s.plant), Some(PlantStatus::Ordered));
    let started = Plant { progress: Progress::InProgress, ..s.p.objects().plants.get(s.plant).expect("plant").clone() };
    ok(&mut s.p, Edit::Set(s.plant.into(), Object::Plant(started)));
    assert_eq!(s.p.plant_status(s.plant), Some(PlantStatus::InProgress));
}
