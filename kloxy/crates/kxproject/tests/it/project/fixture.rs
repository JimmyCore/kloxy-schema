//! A small project to test on: a site with a building, a cabinet at `+SGK01`, the client and an electrical installer,
//! two trades, a heating plant in the cabinet.

use kxproject::*;

/// The project and the ids of its objects.
pub struct Sample {
    pub p: Project,
    pub site: Id<Space>,
    pub building: Id<Space>,
    pub place: Id<Location>,
    pub cabinet: Id<Cabinet>,
    pub client_co: Id<Company>,
    pub installer_co: Id<Company>,
    pub electrician: Id<Person>,
    pub heating: Id<Trade>,
    pub electrical: Id<Trade>,
    pub client: Id<Party>,
    pub installer: Id<Party>,
    pub plant: Id<Plant>,
}

/// Applies `e`, which must pass, and checks the invariants afterwards.
pub fn ok(p: &mut Project, e: Edit) -> Applied {
    let a = p.apply(&e).unwrap_or_else(|err| panic!("{e:?} was refused: {err}"));
    invariants::check(p).unwrap_or_else(|err| panic!("invariants broken after {e:?}: {err}"));
    a
}

/// Adds `o` and returns its typed id.
pub fn add<T>(p: &mut Project, o: Object, pick: fn(ObjectId) -> Option<Id<T>>) -> Id<T> {
    let id = ok(p, Edit::Add(o)).new.expect("an add gives an id");
    pick(id).expect("the id has the kind of the object")
}

/// Applies `e`, which must be refused without changing anything, and returns the error.
pub fn refused(p: &mut Project, e: Edit) -> EditError {
    let before = p.clone();
    let err = p.apply(&e).expect_err("the operation should be refused");
    assert_eq!(*p, before, "a refused operation changed the project: {err}");
    err
}

pub fn sample() -> Sample {
    let mut p = Project::new();
    let site = add(&mut p, Object::Space(Space { kind: SpaceKind::Site, code: "A1".into(), name: "Areal Nord".into(), ..Default::default() }), space);
    let building = add(&mut p, Object::Space(Space { kind: SpaceKind::Building, parent: Some(site), code: "B1".into(), name: "Mehrzweckhalle".into(), ..Default::default() }), space);
    ok(&mut p, Edit::SetHead(Head { number: "2601".into(), name: "Mehrzweckhalle Nord".into(), site: Some(site), ..Default::default() }));
    let place = add(&mut p, Object::Location(Location { level: LocationLevel::Place, code: "SGK01".into(), kind: LocationKind::Cabinet, space: Some(building), ..Default::default() }), location);
    let client_co = add(&mut p, Object::Company(Company { name: "Gemeinde Nord".into(), ..Default::default() }), company);
    let installer_co = add(&mut p, Object::Company(Company { name: "Muster Elektro AG".into(), uid: "CHE-123.456.789".into(), ..Default::default() }), company);
    let electrician = add(&mut p, Object::Person(Person { name: "Anna Muster".into(), company: Some(installer_co), ..Default::default() }), person);
    let heating = add(&mut p, Object::Trade(Trade { code: "H".into(), name: "Heizung".into(), bkp: "24".into() }), trade);
    let electrical = add(&mut p, Object::Trade(Trade { code: "E".into(), name: "Elektro".into(), bkp: "23".into() }), trade);
    let client = add(&mut p, Object::Party(Party { role: PartyRole::Client, company: client_co, ..Default::default() }), party);
    let installer = add(&mut p, Object::Party(Party { role: PartyRole::Installer, company: installer_co, contacts: vec![electrician], trade: Some(electrical) }), party);
    let cabinet = add(&mut p, Object::Cabinet(Cabinet { location: place, name: "SGK Heizung".into(), builder: Some(installer), ..Default::default() }), cabinet);
    let plant = add(
        &mut p,
        Object::Plant(Plant {
            code: "H12".into(),
            name: "Heizgruppe Nord".into(),
            trade: Some(heating),
            cabinet: Some(cabinet),
            scopes: vec![Assignment { scope: Scope::Wiring, party: installer }],
            ..Default::default()
        }),
        plant,
    );
    Sample { p, site, building, place, cabinet, client_co, installer_co, electrician, heating, electrical, client, installer, plant }
}

pub fn space(i: ObjectId) -> Option<Id<Space>> {
    match i {
        ObjectId::Space(x) => Some(x),
        _ => None,
    }
}

pub fn location(i: ObjectId) -> Option<Id<Location>> {
    match i {
        ObjectId::Location(x) => Some(x),
        _ => None,
    }
}

pub fn cabinet(i: ObjectId) -> Option<Id<Cabinet>> {
    match i {
        ObjectId::Cabinet(x) => Some(x),
        _ => None,
    }
}

pub fn company(i: ObjectId) -> Option<Id<Company>> {
    match i {
        ObjectId::Company(x) => Some(x),
        _ => None,
    }
}

pub fn person(i: ObjectId) -> Option<Id<Person>> {
    match i {
        ObjectId::Person(x) => Some(x),
        _ => None,
    }
}

pub fn trade(i: ObjectId) -> Option<Id<Trade>> {
    match i {
        ObjectId::Trade(x) => Some(x),
        _ => None,
    }
}

pub fn party(i: ObjectId) -> Option<Id<Party>> {
    match i {
        ObjectId::Party(x) => Some(x),
        _ => None,
    }
}

pub fn plant(i: ObjectId) -> Option<Id<Plant>> {
    match i {
        ObjectId::Plant(x) => Some(x),
        _ => None,
    }
}

pub fn offer(i: ObjectId) -> Option<Id<Offer>> {
    match i {
        ObjectId::Offer(x) => Some(x),
        _ => None,
    }
}

pub fn order(i: ObjectId) -> Option<Id<Order>> {
    match i {
        ObjectId::Order(x) => Some(x),
        _ => None,
    }
}

pub fn attribute(i: ObjectId) -> Option<Id<AttributeDef>> {
    match i {
        ObjectId::AttributeDef(x) => Some(x),
        _ => None,
    }
}
