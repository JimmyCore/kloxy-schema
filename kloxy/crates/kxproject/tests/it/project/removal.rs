use super::fixture::*;
use kxproject::*;

#[test]
fn deleting_a_used_party_is_refused_with_its_uses() {
    let mut s = sample();
    let e = refused(&mut s.p, Edit::Remove(s.installer.into()));
    let EditError::InUse { users, .. } = &e else { panic!("expected in use, got {e:?}") };
    let ids: Vec<User> = users.iter().map(|(u, _)| *u).collect();
    assert_eq!(ids, vec![User::Object(s.cabinet.into()), User::Object(s.plant.into())]);
    let text = e.to_string();
    assert!(text.contains("Schrank «SGK Heizung»") && text.contains("Anlage «=H12 Heizgruppe Nord»"), "{text}");
}

#[test]
fn the_site_is_in_use_by_the_head() {
    let mut s = sample();
    let e = refused(&mut s.p, Edit::Remove(s.site.into()));
    assert!(matches!(&e, EditError::InUse { users, .. } if users.iter().any(|(u, _)| *u == User::Head)), "{e:?}");
}

#[test]
fn an_unused_object_goes_and_its_id_is_not_given_again() {
    let mut s = sample();
    let ventilation = add(&mut s.p, Object::Trade(Trade { code: "L".into(), name: "Lüftung".into(), ..Default::default() }), trade);
    ok(&mut s.p, Edit::Remove(ventilation.into()));
    assert!(s.p.get(ventilation.into()).is_none());
    let again = add(&mut s.p, Object::Trade(Trade { code: "L".into(), name: "Lüftung".into(), ..Default::default() }), trade);
    assert!(again > ventilation, "{again:?} should come after {ventilation:?}");
}

#[test]
fn removing_in_dependency_order_works() {
    let mut s = sample();
    for id in [ObjectId::from(s.plant), s.cabinet.into(), s.installer.into(), s.electrician.into(), s.installer_co.into()] {
        ok(&mut s.p, Edit::Remove(id));
    }
    assert!(s.p.objects().companies.get(s.installer_co).is_none());
    assert!(s.p.uses(s.electrical.into()).is_empty());
}

#[test]
fn an_object_takes_its_attribute_values_along() {
    let mut s = sample();
    let note = add(&mut s.p, Object::AttributeDef(AttributeDef { key: "note".into(), label: "Notiz".into(), applies_to: ObjectKind::Trade.into(), ..Default::default() }), attribute);
    ok(&mut s.p, Edit::SetValue { on: s.heating.into(), attribute: note, value: Some(Value::Text("Fernwärme".into())) });
    // the heating trade is used by the plant; a new trade with a value is not
    let gas = add(&mut s.p, Object::Trade(Trade { code: "G".into(), name: "Gas".into(), ..Default::default() }), trade);
    ok(&mut s.p, Edit::SetValue { on: gas.into(), attribute: note, value: Some(Value::Text("Anschluss".into())) });
    ok(&mut s.p, Edit::Remove(gas.into()));
    assert_eq!(s.p.values().count(), 1);
    assert_eq!(s.p.value(s.heating.into(), note), Some(&Value::Text("Fernwärme".into())));
}

#[test]
fn an_attribute_with_values_is_in_use() {
    let mut s = sample();
    let note = add(&mut s.p, Object::AttributeDef(AttributeDef { key: "note".into(), applies_to: ObjectKind::Trade.into(), ..Default::default() }), attribute);
    ok(&mut s.p, Edit::SetValue { on: s.heating.into(), attribute: note, value: Some(Value::Text("x".into())) });
    let e = refused(&mut s.p, Edit::Remove(note.into()));
    assert!(e.to_string().contains("Gewerk «H Heizung»"), "{e}");
    ok(&mut s.p, Edit::SetValue { on: s.heating.into(), attribute: note, value: None });
    ok(&mut s.p, Edit::Remove(note.into()));
}
