use super::fixture::*;
use kxproject::*;

#[test]
fn a_plant_code_names_one_plant() {
    let mut s = sample();
    let e = refused(&mut s.p, Edit::Add(Object::Plant(Plant { code: "H12".into(), name: "Lüftung".into(), ..Default::default() })));
    assert!(matches!(e, EditError::Duplicate { .. }), "{e:?}");
    assert!(e.to_string().contains("=H12 Heizgruppe Nord"), "{e}");
}

#[test]
fn renaming_to_a_taken_code_is_refused_and_to_a_free_one_works() {
    let mut s = sample();
    let other = add(&mut s.p, Object::Plant(Plant { code: "L01".into(), ..Default::default() }), plant);
    let mut taken = s.p.objects().plants.get(other).expect("plant").clone();
    taken.code = "H12".into();
    refused(&mut s.p, Edit::Set(other.into(), Object::Plant(taken.clone())));
    taken.code = "L02".into();
    ok(&mut s.p, Edit::Set(other.into(), Object::Plant(taken)));
}

#[test]
fn one_cabinet_per_place() {
    let mut s = sample();
    let e = refused(&mut s.p, Edit::Add(Object::Cabinet(Cabinet { location: s.place, name: "Zweiter".into(), ..Default::default() })));
    assert!(e.to_string().contains("+SGK01") && e.to_string().contains("SGK Heizung"), "{e}");
}

#[test]
fn a_scope_of_a_plant_goes_to_one_party() {
    let mut s = sample();
    let mut p = s.p.objects().plants.get(s.plant).expect("plant").clone();
    p.scopes.push(Assignment { scope: Scope::Wiring, party: s.client });
    let e = refused(&mut s.p, Edit::Set(s.plant.into(), Object::Plant(p)));
    assert!(e.to_string().contains("Verdrahtung"), "{e}");
}

#[test]
fn empty_codes_do_not_collide() {
    let mut s = sample();
    add(&mut s.p, Object::Plant(Plant { name: "noch ohne Code".into(), ..Default::default() }), plant);
    add(&mut s.p, Object::Plant(Plant { name: "auch ohne Code".into(), ..Default::default() }), plant);
}
