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

fn company_warranty(label: &str, value_type: ValueType) -> AttributeDef {
    AttributeDef { key: "warranty_until".into(), label: label.into(), applies_to: ObjectKind::Plant.into(), value_type, required: false }
}

#[test]
fn the_company_attributes_are_kept_in_the_company_folder_and_checked() {
    let t = kxtest::Temp::new("kxproject-company-attributes");
    assert_eq!(CompanyAttributes::load(t.path()).unwrap(), CompanyAttributes::default(), "no file: none");
    let mut c = CompanyAttributes::default();
    c.set(None, company_warranty("Garantie bis", ValueType::Date)).unwrap();
    let twice = c.set(None, company_warranty("Garantie", ValueType::Date)).unwrap_err();
    assert!(twice.contains("schon"), "{twice}");
    let bad = c.set(None, AttributeDef { key: "Garantie bis".into(), ..company_warranty("x", ValueType::Text) }).unwrap_err();
    assert!(bad.contains("Schlüssel"), "{bad}");
    let empty = c.set(None, AttributeDef { key: "kind".into(), ..company_warranty("Art", ValueType::Choice(vec![" ".into()])) }).unwrap_err();
    assert!(empty.contains("Auswahl"), "{empty}");
    // the same key on another kind is another attribute
    c.set(None, AttributeDef { applies_to: ObjectKind::Cabinet.into(), ..company_warranty("Garantie bis", ValueType::Date) }).unwrap();
    c.set(Some((ObjectKind::Plant.into(), "warranty_until")), company_warranty("Garantie Ende", ValueType::Date)).unwrap();
    c.save(t.path()).unwrap();
    let back = CompanyAttributes::load(t.path()).unwrap();
    assert_eq!(back, c);
    assert_eq!(back.find(ObjectKind::Plant.into(), "warranty_until").map(|a| a.label.as_str()), Some("Garantie Ende"));
    assert!(c.remove(ObjectKind::Cabinet.into(), "warranty_until"));
    assert!(!c.remove(ObjectKind::Cabinet.into(), "warranty_until"));
}

#[test]
fn a_project_follows_the_company_attributes_and_keeps_what_does_not_fit() {
    let mut s = sample();
    let mut c = CompanyAttributes::default();
    c.set(None, company_warranty("Garantie bis", ValueType::Date)).unwrap();
    c.set(None, AttributeDef { key: "contract".into(), ..company_warranty("Wartungsvertrag", ValueType::Bool) }).unwrap();

    let (f, deltas) = c.follow(&mut s.p);
    assert_eq!((f.added, f.updated, deltas.len()), (2, 0, 2));
    assert!(c.follow(&mut s.p).0.is_empty(), "a second time nothing changes");

    let a = s.p.objects().attributes.iter().find(|(_, x)| x.key == "warranty_until").map(|(id, _)| id).unwrap();
    let day = Date::new(2031, 6, 30).unwrap();
    ok(&mut s.p, Edit::SetValue { on: s.plant.into(), attribute: a, value: Some(Value::Date(day)) });

    // a new label follows; a type the value does not fit is refused and named
    c.set(Some((ObjectKind::Plant.into(), "warranty_until")), company_warranty("Garantie Ende", ValueType::Date)).unwrap();
    assert_eq!(c.follow(&mut s.p).0.updated, 1);
    assert_eq!(s.p.objects().attributes.get(a).unwrap().label, "Garantie Ende");
    c.set(Some((ObjectKind::Plant.into(), "warranty_until")), company_warranty("Garantie Ende", ValueType::Bool)).unwrap();
    let f = c.follow(&mut s.p).0;
    assert_eq!(f.kept.len(), 1, "{f:?}");
    assert!(f.message().contains("Garantie Ende"), "{}", f.message());
    assert_eq!(s.p.value(s.plant.into(), a), Some(&Value::Date(day)));

    // one the company drops stays in the project
    c.remove(ObjectKind::Plant.into(), "contract");
    c.follow(&mut s.p);
    assert!(s.p.objects().attributes.iter().any(|(_, x)| x.key == "contract"));
}

#[test]
fn a_value_is_typed_as_the_user_reads_it() {
    let s = sample();
    let read = |t: ValueType, text: &str| parse_value(&t, text, &s.p);
    assert_eq!(read(ValueType::Date, "30.06.28"), Ok(Some(Value::Date(Date::new(2028, 6, 30).unwrap()))));
    assert_eq!(read(ValueType::Date, "2028-06-30"), Ok(Some(Value::Date(Date::new(2028, 6, 30).unwrap()))));
    assert!(read(ValueType::Date, "31.02.2028").is_err());
    assert_eq!(read(ValueType::Money, "1'250.50"), Ok(Some(Value::Money(Money(125_050)))));
    assert_eq!(read(ValueType::Number { unit: "kW".into() }, "12,5 kW"), Ok(Some(Value::Number(12.5))));
    assert_eq!(read(ValueType::Bool, "Ja"), Ok(Some(Value::Bool(true))));
    assert_eq!(read(ValueType::Choice(vec!["Gold".into(), "Silber".into()]), "gold"), Ok(Some(Value::Text("Gold".into()))));
    assert!(read(ValueType::Choice(vec!["Gold".into()]), "Bronze").is_err());
    assert_eq!(read(ValueType::Text, "  "), Ok(None));
    let plant = s.p.objects().plants.get(s.plant).unwrap().name();
    assert_eq!(read(ValueType::Ref(ObjectKind::Plant), &plant), Ok(Some(Value::Ref(s.plant.into()))));
    for v in [Value::Date(Date::new(2028, 6, 30).unwrap()), Value::Money(Money(125_050)), Value::Bool(false), Value::Ref(s.plant.into())] {
        let t = match &v {
            Value::Date(_) => ValueType::Date,
            Value::Money(_) => ValueType::Money,
            Value::Bool(_) => ValueType::Bool,
            _ => ValueType::Ref(ObjectKind::Plant),
        };
        assert_eq!(read(t, &value_text(&v, &s.p)), Ok(Some(v.clone())), "back and forth");
    }
}
