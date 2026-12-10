use super::fixture::*;
use kxproject::*;

fn warranty(s: &mut Sample) -> Id<AttributeDef> {
    add(
        &mut s.p,
        Object::AttributeDef(AttributeDef { key: "warranty_until".into(), label: "Garantie bis".into(), applies_to: ObjectKind::Plant.into(), value_type: ValueType::Date, required: false }),
        attribute,
    )
}

#[test]
fn a_value_fits_the_type_of_its_attribute() {
    let mut s = sample();
    let a = warranty(&mut s);
    let e = refused(&mut s.p, Edit::SetValue { on: s.plant.into(), attribute: a, value: Some(Value::Text("bald".into())) });
    assert!(e.to_string().contains("Datum"), "{e}");
    let day = Date::new(2031, 6, 30).expect("a real day");
    ok(&mut s.p, Edit::SetValue { on: s.plant.into(), attribute: a, value: Some(Value::Date(day)) });
    assert_eq!(s.p.value(s.plant.into(), a), Some(&Value::Date(day)));
}

#[test]
fn an_attribute_is_set_only_on_its_kind() {
    let mut s = sample();
    let a = warranty(&mut s);
    let e = refused(&mut s.p, Edit::SetValue { on: s.cabinet.into(), attribute: a, value: Some(Value::Date(Date::new(2031, 1, 1).expect("day"))) });
    assert!(e.to_string().contains("gilt für Anlage"), "{e}");
}

#[test]
fn changing_the_type_of_an_attribute_must_fit_its_values() {
    let mut s = sample();
    let a = warranty(&mut s);
    ok(&mut s.p, Edit::SetValue { on: s.plant.into(), attribute: a, value: Some(Value::Date(Date::new(2031, 1, 1).expect("day"))) });
    let def = s.p.objects().attributes.get(a).expect("definition").clone();
    refused(&mut s.p, Edit::Set(a.into(), Object::AttributeDef(AttributeDef { value_type: ValueType::Bool, ..def })));
}

#[test]
fn a_reference_value_points_at_an_object_of_its_kind() {
    let mut s = sample();
    let a = add(
        &mut s.p,
        Object::AttributeDef(AttributeDef { key: "service".into(), applies_to: ObjectKind::Plant.into(), value_type: ValueType::Ref(ObjectKind::Party), ..Default::default() }),
        attribute,
    );
    refused(&mut s.p, Edit::SetValue { on: s.plant.into(), attribute: a, value: Some(Value::Ref(s.heating.into())) });
    refused(&mut s.p, Edit::SetValue { on: s.plant.into(), attribute: a, value: Some(Value::Ref(Id::<Party>::from_u32(50).into())) });
    ok(&mut s.p, Edit::SetValue { on: s.plant.into(), attribute: a, value: Some(Value::Ref(s.installer.into())) });
    // the installer is now used by the value as well
    assert!(s.p.uses(s.installer.into()).contains(&User::Object(s.plant.into())));
}

#[test]
fn a_choice_needs_options() {
    let mut s = sample();
    let e = refused(&mut s.p, Edit::Add(Object::AttributeDef(AttributeDef { key: "x".into(), value_type: ValueType::Choice(Vec::new()), ..Default::default() })));
    assert!(e.to_string().contains("Auswahl"), "{e}");
}

#[test]
fn an_attribute_of_the_project_is_set_on_the_project_only() {
    let mut s = sample();
    let a = add(&mut s.p, Object::AttributeDef(AttributeDef { key: "client_text".into(), applies_to: AttributeOf::Project, ..Default::default() }), attribute);
    refused(&mut s.p, Edit::SetValue { on: s.plant.into(), attribute: a, value: Some(Value::Text("x".into())) });
    ok(&mut s.p, Edit::SetValue { on: Holder::Project, attribute: a, value: Some(Value::Text("Gemeinde Nord".into())) });
    assert_eq!(s.p.value(Holder::Project, a), Some(&Value::Text("Gemeinde Nord".into())));
    // the definition is used by the project now
    assert_eq!(s.p.uses(a.into()), vec![User::Head]);
}
