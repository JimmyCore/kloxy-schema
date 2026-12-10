use kxproject::fields::{catalog, FieldType, ModelWrite, PathError, Subject};
use kxproject::ObjectKind;

#[test]
fn a_path_follows_relations_across_schematic_and_project() {
    let c = catalog();
    let r = c.resolve(Subject::Terminal, "cable.tag").expect("terminal cable tag");
    assert_eq!(r.steps.len(), 1);
    assert_eq!(r.field.label, "Kennzeichen");
    let r = c.resolve(Subject::Device, "place.cabinet.builder.company.name").expect("from a device to the company that builds its cabinet");
    assert_eq!(r.steps.iter().map(|s| s.key).collect::<Vec<_>>(), ["place", "cabinet", "builder", "company"]);
    assert_eq!(r.field.subject, Subject::Object(ObjectKind::Company));
}

#[test]
fn a_path_over_a_relation_to_many_gives_several_values() {
    let c = catalog();
    assert!(c.resolve(Subject::Object(ObjectKind::Offer), "positions.price").expect("offer prices").many());
    assert!(!c.resolve(Subject::Object(ObjectKind::Plant), "cabinet.name").expect("plant cabinet").many());
}

#[test]
fn only_own_writable_fields_are_written_from_a_row() {
    let c = catalog();
    let article = c.resolve(Subject::Device, "article").expect("article");
    assert!(article.writable());
    assert_eq!(article.field.access, kxproject::fields::Access::Model(ModelWrite::Article));
    // the name of the cabinet is written at the cabinet, not in a device row
    assert!(!c.resolve(Subject::Device, "place.cabinet.name").expect("cabinet name").writable());
    assert!(!c.resolve(Subject::Device, "tag").expect("tag").writable());
    assert!(c.resolve(Subject::Object(ObjectKind::Plant), "name").expect("plant name").writable());
    assert!(!c.resolve(Subject::Object(ObjectKind::Plant), "status").expect("plant status").writable());
}

#[test]
fn a_wrong_path_says_where_it_breaks() {
    let c = catalog();
    assert_eq!(c.resolve(Subject::Terminal, "cabel.tag"), Err(PathError::Unknown { subject: Subject::Terminal, segment: "cabel".into() }));
    assert_eq!(c.resolve(Subject::Terminal, "cable"), Err(PathError::EndsOnRelation { subject: Subject::Terminal, segment: "cable".into() }));
    assert_eq!(c.resolve(Subject::Terminal, "number.x"), Err(PathError::FieldInside { subject: Subject::Terminal, segment: "number".into() }));
    assert_eq!(c.resolve(Subject::Terminal, ""), Err(PathError::Empty));
    let e = c.resolve(Subject::Terminal, "cabel.tag").expect_err("typo");
    assert_eq!(e.to_string(), "«cabel» gibt es bei Klemme nicht.");
}

#[test]
fn an_absolute_path_starts_with_its_subject() {
    let c = catalog();
    let (s, r) = c.resolve_absolute("plant.cabinet.location.code").expect("absolute path");
    assert_eq!(s, Subject::Object(ObjectKind::Plant));
    assert_eq!(r.field.subject, Subject::Object(ObjectKind::Location));
    assert!(c.resolve_absolute("nothing.code").is_err());
}

#[test]
fn choices_carry_codes_and_labels() {
    let c = catalog();
    let FieldType::Choice(options) = &c.field(Subject::Core, "color").expect("core colour").ty else { panic!("core colour is a choice") };
    assert!(options.contains(&("GNYE", "grün-gelb")), "{options:?}");
    let FieldType::Choice(phases) = &c.field(Subject::Head, "phase").expect("phase").ty else { panic!("phase is a choice") };
    assert!(phases.contains(&("53", "53 Inbetriebnahme, Abschluss")));
}
