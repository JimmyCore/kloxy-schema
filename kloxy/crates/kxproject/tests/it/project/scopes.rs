//! Who takes which part of the work: the plant's assignments, a device that differs, and what the project refuses.

use super::fixture::*;
use kxproject::*;

#[test]
fn a_device_takes_its_own_party_for_a_scope_and_the_plant_for_the_rest() {
    let mut s = sample();
    let mut plant = s.p.objects().plants.get(s.plant).unwrap().clone();
    plant.scopes.push(Assignment { scope: Scope::Supply, party: s.installer });
    plant.devices.push(DeviceScopes { tag: "Y1".into(), scopes: vec![Assignment { scope: Scope::Supply, party: s.client }] });
    ok(&mut s.p, Edit::Set(s.plant.into(), Object::Plant(plant)));

    let plant = s.p.objects().plants.get(s.plant).unwrap();
    assert_eq!(plant.party_for("-Y1", Scope::Supply), Some(s.client), "the valve the client supplies");
    assert_eq!(plant.party_for("Y1", Scope::Wiring), Some(s.installer), "the rest as the plant");
    assert_eq!(plant.party_for("M1", Scope::Supply), Some(s.installer));
    assert_eq!(plant.party_for("M1", Scope::Commissioning), None);

    // the party is in use by the device and cannot go
    let e = refused(&mut s.p, Edit::Remove(s.client.into()));
    assert!(matches!(e, EditError::InUse { .. }), "{e}");
}

#[test]
fn a_device_is_named_once_and_each_scope_given_once() {
    let mut s = sample();
    let base = s.p.objects().plants.get(s.plant).unwrap().clone();
    let one = |scope| Assignment { scope, party: s.client };
    let twice = Plant { devices: vec![DeviceScopes { tag: "Y1".into(), scopes: vec![one(Scope::Supply)] }, DeviceScopes { tag: "Y1".into(), scopes: vec![] }], ..base.clone() };
    assert!(refused(&mut s.p, Edit::Set(s.plant.into(), Object::Plant(twice))).to_string().contains("zweimal"));
    let doubled = Plant { devices: vec![DeviceScopes { tag: "Y1".into(), scopes: vec![one(Scope::Supply), one(Scope::Supply)] }], ..base.clone() };
    assert!(refused(&mut s.p, Edit::Set(s.plant.into(), Object::Plant(doubled))).to_string().contains("Lieferung"));
    let nameless = Plant { devices: vec![DeviceScopes { tag: " ".into(), scopes: vec![one(Scope::Supply)] }], ..base };
    assert!(refused(&mut s.p, Edit::Set(s.plant.into(), Object::Plant(nameless))).to_string().contains("Kennzeichen"));
}
