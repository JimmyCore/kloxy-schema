//! Project articles and data points: objects of the project file that no sheet draws, set from what a person types,
//! kept valid by the rules of the project and saved with it.

use super::fixture::*;
use kxproject::*;

fn article(i: ObjectId) -> Option<Id<ProjectArticle>> {
    match i {
        ObjectId::ProjectArticle(x) => Some(x),
        _ => None,
    }
}

fn point(i: ObjectId) -> Option<Id<DataPoint>> {
    match i {
        ObjectId::DataPoint(x) => Some(x),
        _ => None,
    }
}

fn pump_switch(s: &Sample) -> DataPoint {
    DataPoint { plant: s.plant, aggregate: "PU001".into(), function: PointFunction::Switch, number: 1, io: IoKind::Do, text: "Pumpe Ein".into(), ..Default::default() }
}

#[test]
fn a_project_article_takes_typed_values_and_needs_an_article_and_a_quantity() {
    let mut a = ProjectArticle::default();
    a.set("article", " 3RT2015 ").unwrap();
    a.set("quantity", "2,5").unwrap();
    a.set("purpose", "Verschraubung").unwrap();
    a.set("unit", "Stk").unwrap();
    assert_eq!((a.article.as_str(), a.quantity, a.purpose, a.unit.as_str()), ("3RT2015", 2.5, ArticlePurpose::Gland, "Stk"));
    a.set("purpose", "small-material").unwrap();
    assert_eq!(a.purpose, ArticlePurpose::SmallMaterial);
    assert!(a.set("quantity", "zwei").unwrap_err().contains("keine Zahl"));
    assert!(a.set("purpose", "Werkzeug").unwrap_err().contains("Ersatzteil"));
    assert!(a.set("plant", "H12").is_err());

    let mut s = sample();
    let e = refused(&mut s.p, Edit::Add(Object::ProjectArticle(ProjectArticle { quantity: 1.0, ..Default::default() })));
    assert!(e.to_string().contains("Artikel oder einen Text"), "{e}");
    let e = refused(&mut s.p, Edit::Add(Object::ProjectArticle(ProjectArticle { article: "X1".into(), quantity: 0.0, ..Default::default() })));
    assert!(e.to_string().contains("Menge"), "{e}");
    let id = add(&mut s.p, Object::ProjectArticle(ProjectArticle { article: "X1".into(), quantity: 3.0, plant: Some(s.plant), cabinet: Some(s.cabinet), ..Default::default() }), article);
    assert_eq!(s.p.label(id.into()), "Projektartikel «Ersatzteil X1»");
    // the plant it belongs to is not removed under it
    assert!(matches!(refused(&mut s.p, Edit::Remove(s.plant.into())), EditError::InUse { .. }));
}

#[test]
fn a_data_point_has_its_key_and_keeps_function_and_channel_class_together() {
    let mut s = sample();
    let d = pump_switch(&s);
    assert_eq!((d.code(), d.key("H12")), ("S01".to_string(), "H12.PU001.S01".to_string()));
    let id = add(&mut s.p, Object::DataPoint(d.clone()), point);

    // the same key twice is refused
    let e = refused(&mut s.p, Edit::Add(Object::DataPoint(d.clone())));
    assert!(e.to_string().contains("PU001"), "{e}");
    // a switch command is a digital output or a bus value, nothing else
    let e = refused(&mut s.p, Edit::Add(Object::DataPoint(DataPoint { number: 2, io: IoKind::Ai, ..d.clone() })));
    assert!(e.to_string().contains("DO"), "{e}");
    add(&mut s.p, Object::DataPoint(DataPoint { number: 2, io: IoKind::Bus, ..d.clone() }), point);
    let e = refused(&mut s.p, Edit::Add(Object::DataPoint(DataPoint { number: 0, ..d.clone() })));
    assert!(e.to_string().contains("Nummer"), "{e}");

    // typed values; the parts of the key are not set this way
    let mut x = d.clone();
    x.set("bacnet", "Binary Output").unwrap();
    x.set("bacnet_instance", "1201").unwrap();
    x.set("alarm_class", "B").unwrap();
    assert_eq!((x.bacnet, x.bacnet_instance, x.alarm_class.as_str()), (BacnetObject::BinaryOutput, 1201, "B"));
    x.set("bacnet", "").unwrap();
    assert_eq!(x.bacnet, BacnetObject::None);
    assert!(x.set("bacnet_instance", "-1").is_err());
    assert!(x.set("number", "3").is_err() && x.set("aggregate", "PU002").is_err());
    ok(&mut s.p, Edit::Set(id.into(), Object::DataPoint(x.clone())));
    assert_eq!(s.p.objects().data_points.get(id), Some(&x));
}

#[test]
fn project_articles_and_data_points_are_saved_with_the_project_and_undone_as_one_step() {
    let mut s = sample();
    let before = s.p.clone();
    let a = ok(&mut s.p, Edit::Add(Object::ProjectArticle(ProjectArticle { article: "PG16".into(), quantity: 12.0, purpose: ArticlePurpose::Gland, ..Default::default() })));
    let pump = pump_switch(&s);
    let d = ok(&mut s.p, Edit::Add(Object::DataPoint(pump)));
    let text = s.p.to_text();
    assert!(text.contains("\"gland\"") && text.contains("\"PU001\""), "{text}");
    let back = Project::from_text(&text).expect("readable");
    assert_eq!(back, s.p);

    s.p.revert(&d.delta).unwrap();
    s.p.revert(&a.delta).unwrap();
    assert_eq!(s.p.objects().articles.len() + s.p.objects().data_points.len(), 0);
    assert_eq!(s.p.objects().plants.len(), before.objects().plants.len());
}
