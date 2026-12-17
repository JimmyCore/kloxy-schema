//! A typical is filled for one aggregate from the engineering model; what the model does not know is reported.

use super::derive::{catalog, options};
use kxcatalog::{Bind, Catalog, Channel, Condition, Meta, ParamDef, PartKind, Typical, TypicalPart};
use kxproject::derive::{DeriveRules, NewPlant};
use kxproject::*;
use std::collections::BTreeMap;

fn part(key: &str, what: PartKind) -> TypicalPart {
    TypicalPart { key: key.into(), what, when: None, texts: BTreeMap::new(), article: String::new(), channel: None, signal: String::new() }
}

fn pump_feeder() -> Typical {
    let mut motor = part("motor", PartKind::Kit { name: "Motorabgang 3~".into() });
    motor.texts.insert("description".into(), "{aggregate.name} {param.power_kw} kW".into());
    motor.texts.insert("tag".into(), "{aggregate.tag}".into());
    let mut field = part("field", PartKind::Feeder { device: "Drehstrom-Motor".into() });
    field.article = "{aggregate.article}".into();
    field.channel = Some(Channel::Do);
    field.texts.insert("command".into(), "{point.S01.address} {point.S01.text}".into());
    let mut service = part("service", PartKind::Macro { file: "Reparaturschalter".into() });
    service.when = Some(Condition { param: "service".into(), equals: vec!["yes".into()] });
    service.texts.insert("description".into(), "Reparaturschalter {aggregate.tag} {option.service}".into());
    Typical {
        meta: Meta::new("pump-feeder"),
        name: "Pumpenabgang".into(),
        aliases: vec![],
        description: String::new(),
        binds: vec![Bind { aggregate_type: "aggr.pu".into(), variant: String::new() }],
        options: vec![ParamDef { key: "service".into(), label: "Reparaturschalter".into(), unit: String::new(), default: Some("no".into()), choices: vec!["yes".into(), "no".into()] }],
        parts: vec![motor, field, service],
        pipes: vec![],
        notes: vec![],
        note: String::new(),
    }
}

/// A made heating plant: the pump's id and the project.
fn plant(cat: &Catalog, opts: &[(&str, &str)]) -> (Project, ObjectId) {
    let mut p = Project::new();
    p.make_plant(cat, &NewPlant { schematic: None, plant_type: "plant.heating-mixed", code: "H20", name: "", options: &options(opts) }, &DeriveRules::default()).unwrap();
    let pump = p.objects().aggregates.iter().find(|(_, a)| a.code == "PU").map(|(i, _)| ObjectId::Aggregate(i)).unwrap();
    (p, pump)
}

fn set_cell(p: &mut Project, id: ObjectId, key: &str, text: &str) {
    p.set_cells(None, &[table::Cell { object: id, key: key.into(), text: text.into() }]).unwrap();
}

#[test]
fn the_model_values_are_named_like_the_table_columns() {
    let cat = catalog();
    let (mut p, pump) = plant(&cat, &[("pump", "bus"), ("drive", "fu")]);
    set_cell(&mut p, pump, "name", "Umwälzpumpe Nord");
    let v = p.typical_values(&cat, pump).unwrap();
    assert_eq!(v["aggregate.tag"], "PU001");
    assert_eq!(v["aggregate.name"], "Umwälzpumpe Nord");
    assert_eq!(v["aggregate.article"], "PU-MB");
    assert_eq!(v["param.drive"], "fu");
    assert_eq!(v["param.voltage_v"], "400", "the default of the aggregate type");
    assert_eq!(v["article.maker"], "Wilo");
    assert_eq!(v["point.S01.address"], "40001", "the point from the device profile");
    assert_eq!(v["plant.code"], "H20");
    assert!(!v.contains_key("param.power_kw"), "an empty value is not in the map");
    assert!(p.typical_values(&cat, ObjectId::Plant(Id::from_u32(1))).unwrap_err().contains("kein Aggregat"));
}

#[test]
fn a_typical_is_filled_with_what_the_model_knows() {
    let cat = catalog();
    let (mut p, pump) = plant(&cat, &[("pump", "bus")]);
    set_cell(&mut p, pump, "params", "power_kw=0,75");
    let f = p.fill_typical(&cat, &pump_feeder(), pump, &BTreeMap::new()).unwrap();
    assert_eq!(f.parts.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(), ["motor", "field"], "no service switch by default");
    let motor = &f.parts[0];
    assert_eq!(motor.texts["tag"], "PU001");
    assert!(motor.texts["description"].ends_with("0,75 kW"), "{:?}", motor.texts);
    let field = &f.parts[1];
    assert_eq!((field.article.as_str(), field.channel), ("PU-MB", Some(Channel::Do)));
    assert_eq!(field.texts["command"], "40001 Pumpe ein");
    assert!(f.unfilled.is_empty(), "{:?}", f.unfilled);
}

#[test]
fn what_the_model_does_not_know_is_reported_and_never_drawn() {
    let cat = catalog();
    let (p, pump) = plant(&cat, &[]);
    let f = p.fill_typical(&cat, &pump_feeder(), pump, &options(&[("service", "yes")])).unwrap();
    let motor = &f.parts[0];
    assert!(!motor.texts.contains_key("description"), "the power is not set: the text is left out, not drawn with the braces");
    assert_eq!(motor.texts["tag"], "PU001");
    let d = f.unfilled.iter().find(|u| u.part == "motor").unwrap();
    assert_eq!((d.field.as_str(), d.placeholder.as_str()), ("texts.description", "param.power_kw"));
    assert!(d.why.contains("nicht ausgefüllt"));
    // wired pump: the article is the standard pump's, its command point is on a channel of its own with no address
    assert_eq!(f.parts[1].article, "PU-STD");
    assert!(f.unfilled.iter().any(|u| u.part == "field" && u.placeholder == "point.S01.address"), "{:?}", f.unfilled);
    // the option is known to the service part
    assert_eq!(f.parts[2].texts["description"], "Reparaturschalter PU001 yes");
    assert!(f.unfilled.iter().all(|u| !u.why.is_empty()));
}

#[test]
fn a_placeholder_the_model_has_no_name_for_says_so() {
    let cat = catalog();
    let (p, pump) = plant(&cat, &[]);
    let mut t = pump_feeder();
    t.parts[0].texts.insert("note".into(), "{gibt.es.nicht}".into());
    let f = p.fill_typical(&cat, &t, pump, &BTreeMap::new()).unwrap();
    let u = f.unfilled.iter().find(|u| u.placeholder == "gibt.es.nicht").unwrap();
    assert!(u.why.contains("gibt es nicht im Anlagenmodell"));
}

#[test]
fn a_typical_for_another_aggregate_type_is_refused() {
    let cat = catalog();
    let (p, _) = plant(&cat, &[]);
    let valve = p.objects().aggregates.iter().find(|(_, a)| a.code == "MV").map(|(i, _)| ObjectId::Aggregate(i)).unwrap();
    let err = p.fill_typical(&cat, &pump_feeder(), valve, &BTreeMap::new()).unwrap_err();
    assert!(err.contains("nicht für"), "{err}");
    // an unbound typical fits any aggregate
    let mut any = pump_feeder();
    any.binds.clear();
    assert!(p.fill_typical(&cat, &any, valve, &BTreeMap::new()).is_ok());
    // a refused option is refused here too
    assert!(p.fill_typical(&cat, &any, valve, &options(&[("service", "maybe")])).unwrap_err().contains("nicht möglich"));
}
