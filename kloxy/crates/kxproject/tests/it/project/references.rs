use super::fixture::*;
use kxproject::*;

#[test]
fn renaming_a_company_shows_in_every_reference() {
    let mut s = sample();
    let mut co = s.p.objects().companies.get(s.installer_co).expect("installer company").clone();
    co.name = "Muster Gebäudetechnik AG".into();
    ok(&mut s.p, Edit::Set(s.installer_co.into(), Object::Company(co)));
    // the party, the cabinet builder and the plant's wiring all read the company through its id
    assert!(s.p.label(s.installer.into()).contains("Muster Gebäudetechnik AG"), "{}", s.p.label(s.installer.into()));
    let builder = s.p.objects().cabinets.get(s.cabinet).and_then(|c| c.builder).expect("cabinet builder");
    assert!(s.p.label(builder.into()).contains("Muster Gebäudetechnik AG"));
    let wiring = s.p.objects().plants.get(s.plant).and_then(|p| p.scopes.first()).map(|a| a.party).expect("wiring party");
    assert_eq!(wiring, s.installer);
}

#[test]
fn a_reference_to_a_missing_object_is_refused() {
    let mut s = sample();
    let ghost = Id::<Company>::from_u32(99);
    let e = refused(&mut s.p, Edit::Add(Object::Party(Party { role: PartyRole::Supplier, company: ghost, ..Default::default() })));
    assert!(matches!(e, EditError::Dangling { to, .. } if to == ObjectId::from(ghost)), "{e:?}");
    assert!(e.to_string().contains("Firma 99"), "{e}");
}

#[test]
fn the_head_refers_to_a_site_only() {
    let mut s = sample();
    let head = Head { site: Some(s.building), ..s.p.head().clone() };
    let e = refused(&mut s.p, Edit::SetHead(head));
    assert!(e.to_string().contains("Areal"), "{e}");
}

#[test]
fn an_object_is_replaced_only_by_one_of_its_kind() {
    let mut s = sample();
    let e = refused(&mut s.p, Edit::Set(s.plant.into(), Object::Trade(Trade::default())));
    assert!(matches!(e, EditError::WrongKind { given: ObjectKind::Trade, .. }), "{e:?}");
    let e = refused(&mut s.p, Edit::Set(Id::<Plant>::from_u32(77).into(), Object::Plant(Plant::default())));
    assert_eq!(e, EditError::Missing(Id::<Plant>::from_u32(77).into()));
}

#[test]
fn a_contact_belongs_to_the_company_of_its_party() {
    let mut s = sample();
    let mut client = s.p.objects().parties.get(s.client).expect("client").clone();
    client.contacts.push(s.electrician);
    let e = refused(&mut s.p, Edit::Set(s.client.into(), Object::Party(client)));
    assert!(e.to_string().contains("Anna Muster") && e.to_string().contains("Gemeinde Nord"), "{e}");
}

#[test]
fn moving_a_person_away_from_a_partys_company_is_refused() {
    // a rule between two objects holds when the other side changes
    let mut s = sample();
    let mut anna = s.p.objects().people.get(s.electrician).expect("electrician").clone();
    anna.company = Some(s.client_co);
    refused(&mut s.p, Edit::Set(s.electrician.into(), Object::Person(anna)));
}

#[test]
fn a_cabinet_stands_at_a_place_not_a_higher_location() {
    let mut s = sample();
    let higher = add(&mut s.p, Object::Location(Location { level: LocationLevel::Higher, code: "B1.E2".into(), kind: LocationKind::Floor, ..Default::default() }), location);
    let e = refused(&mut s.p, Edit::Add(Object::Cabinet(Cabinet { location: higher, name: "UV".into(), ..Default::default() })));
    assert!(e.to_string().contains("++B1.E2"), "{e}");
}

#[test]
fn a_room_lies_on_a_floor() {
    let mut s = sample();
    let e = refused(&mut s.p, Edit::Add(Object::Space(Space { kind: SpaceKind::Room, parent: Some(s.building), code: "014".into(), ..Default::default() })));
    assert!(e.to_string().contains("Raum") && e.to_string().contains("Gebäude"), "{e}");
    let floor = add(&mut s.p, Object::Space(Space { kind: SpaceKind::Floor, parent: Some(s.building), code: "E0".into(), ..Default::default() }), space);
    ok(&mut s.p, Edit::Add(Object::Space(Space { kind: SpaceKind::Room, parent: Some(floor), code: "014".into(), ..Default::default() })));
    let _ = s.site;
}
