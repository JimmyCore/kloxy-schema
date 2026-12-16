//! Every stored field of the project and every attribute of the schematic model has an entry in the catalog. The
//! readers take their types apart field by field, so a new field does not compile without a key; these tests then
//! fail until the key is in the catalog.

use kxmodel::{CableAttrs, ChannelAttrs, ConductorAttrs, Field, Known, Potential, PotentialKind};
use kxproject::fields::{self, catalog, project, Access, Subject};
use kxproject::*;
use std::collections::BTreeSet;

/// Keys a reader gives for `subject` that the catalog does not have as a field or relation.
fn missing(subject: Subject, keys: &[&'static str]) -> Vec<String> {
    let c = catalog();
    keys.iter().filter(|k| c.field(subject, k).is_none() && c.relation(subject, k).is_none()).map(|k| format!("{}.{k}", subject.key())).collect()
}

/// Catalog entries of `subject` that hold stored data (not derived) but that the reader does not give.
fn unread(subject: Subject, keys: &[&'static str]) -> Vec<String> {
    let c = catalog();
    let read: BTreeSet<&str> = keys.iter().copied().collect();
    let fields = c.fields_of(subject).filter(|f| f.access != Access::Derived).map(|f| f.key);
    let relations = c.relations_of(subject).filter(|r| r.access != Access::Derived).map(|r| r.key);
    fields.chain(relations).filter(|k| !read.contains(k)).map(|k| format!("{}.{k}", subject.key())).collect()
}

fn keys(v: &project::Values) -> Vec<&'static str> {
    v.iter().map(|(k, _)| *k).collect()
}

fn one_of_each_kind() -> Vec<Object> {
    let all = vec![
        Object::Space(Space::default()),
        Object::Location(Location::default()),
        Object::Cabinet(Cabinet::default()),
        Object::Company(Company::default()),
        Object::Person(Person::default()),
        Object::Trade(Trade::default()),
        Object::Party(Party::default()),
        Object::Plant(Plant::default()),
        Object::Schematic(Schematic::default()),
        Object::Offer(Offer::default()),
        Object::Order(Order::default()),
        Object::Document(Document::default()),
        Object::Issue(Issue::default()),
        Object::ProjectArticle(ProjectArticle::default()),
        Object::DataPoint(DataPoint::default()),
        Object::Aggregate(Aggregate::default()),
        Object::Station(Station::default()),
        Object::BusSegment(BusSegment::default()),
        Object::BusDevice(BusDevice::default()),
        Object::Network(Network::default()),
        Object::Consumer(Consumer::default()),
        Object::FieldCable(FieldCable::default()),
        Object::AttributeDef(AttributeDef::default()),
    ];
    let kinds: Vec<ObjectKind> = all.iter().map(|o| o.kind()).collect();
    assert_eq!(kinds, ObjectKind::ALL, "one object of every kind, in order");
    all
}

#[test]
fn every_stored_field_of_the_project_is_in_the_catalog() {
    let mut gaps = missing(Subject::Head, &keys(&project::head_values(&Head::default())));
    gaps.extend(unread(Subject::Head, &keys(&project::head_values(&Head::default()))));
    for o in one_of_each_kind() {
        let subject = Subject::Object(o.kind());
        let k = keys(&project::object_values(o.as_ref()));
        gaps.extend(missing(subject, &k));
        gaps.extend(unread(subject, &k));
    }
    let position = keys(&project::position_values(&OfferPosition::default()));
    gaps.extend(missing(Subject::OfferPosition, &position));
    gaps.extend(unread(Subject::OfferPosition, &position));
    let issued = keys(&project::issued_values(&IssuedDoc::default()));
    gaps.extend(missing(Subject::IssuedDoc, &issued));
    gaps.extend(unread(Subject::IssuedDoc, &issued));
    assert!(gaps.is_empty(), "fields without catalog entry, or entries nobody reads: {gaps:?}");
}

#[test]
fn every_attribute_of_the_schematic_model_is_in_the_catalog() {
    let potential = Potential { name: Known::set("L1".to_string()), kind: Known::set(PotentialKind::L1), volts: None };
    let cable =
        kxmodel::Cable { id: kxmodel::CableId::from_i64(2), tag: "W1".into(), plant: String::new(), place: String::new(), attrs: CableAttrs::default(), cores: Vec::new(), placements: Vec::new() };
    let mut gaps = missing(Subject::Cable, &keys(&fields::cable_values(&cable, &|_| String::new())));
    gaps.extend(missing(Subject::Conductor, &keys(&fields::conductor_values(&ConductorAttrs::default()))));
    gaps.extend(missing(Subject::Core, &keys(&fields::conductor_values(&ConductorAttrs::default()))));
    gaps.extend(missing(Subject::Channel, &keys(&fields::channel_values(&ChannelAttrs::default()))));
    gaps.extend(missing(Subject::Potential, &keys(&fields::potential_values(&potential))));
    let device = kxmodel::Device { id: kxmodel::DeviceId::from_i64(1), tag: "-K1".into(), class: kxmodel::Class::Coil, plant: String::new(), place: String::new(), placements: Vec::new() };
    gaps.extend(missing(Subject::Device, &keys(&fields::device_values(&device))));
    assert!(gaps.is_empty(), "model attributes without catalog entry: {gaps:?}");
}

#[test]
fn every_text_field_of_a_device_resolves() {
    let c = catalog();
    let mut known = vec![Field::Tag, Field::Type, Field::Desc, Field::Place, Field::Location, Field::Pin, Field::Note, Field::Source, Field::Point, Field::Label];
    known.extend((1..=9).map(Field::Text));
    for f in known {
        let path = fields::device_text_key(&f).unwrap_or_else(|| panic!("{f:?} has no path"));
        c.resolve(Subject::Device, path).unwrap_or_else(|e| panic!("{f:?} → {path}: {e}"));
    }
    assert_eq!(fields::device_text_key(&Field::Text(10)), None);
    assert_eq!(fields::device_text_key(&Field::Other("sFoo".into())), None);
}

#[test]
fn every_relation_leads_to_a_subject_with_fields_and_keys_are_unique() {
    let c = catalog();
    for r in c.relations() {
        assert!(c.fields_of(r.to).next().is_some(), "{}.{} leads to {:?}, which has no fields", r.subject.key(), r.key, r.to);
    }
    let mut seen = BTreeSet::new();
    for (subject, key) in c.fields().iter().map(|f| (f.subject, f.key)).chain(c.relations().iter().map(|r| (r.subject, r.key))) {
        assert!(seen.insert((subject, key)), "{}.{key} twice", subject.key());
    }
    for s in Subject::all() {
        assert_eq!(Subject::from_key(s.key()), Some(s));
        assert!(c.fields_of(s).next().is_some(), "{} has no fields", s.key());
    }
}

#[test]
fn tags_are_written_on_the_sheet_only() {
    let c = catalog();
    for (subject, key) in [(Subject::Device, "tag"), (Subject::Cable, "tag")] {
        let f = c.field(subject, key).expect("tag field");
        assert_eq!(f.access, Access::SheetOnly);
        assert!(!f.access.writable());
    }
}
