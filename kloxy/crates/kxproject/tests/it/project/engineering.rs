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

    // typed values
    let mut x = d.clone();
    x.set("bacnet", "Binary Output").unwrap();
    x.set("bacnet_instance", "1201").unwrap();
    x.set("alarm_class", "B").unwrap();
    assert_eq!((x.bacnet, x.bacnet_instance, x.alarm_class.as_str()), (BacnetObject::BinaryOutput, 1201, "B"));
    x.set("bacnet", "").unwrap();
    assert_eq!(x.bacnet, BacnetObject::None);
    assert!(x.set("bacnet_instance", "-1").is_err());
    assert!(x.set("plant", "H13").is_err(), "the plant is an object, set by the caller");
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

#[test]
fn the_parts_of_a_data_point_key_are_typed_too() {
    let s = sample();
    let mut d = pump_switch(&s);
    d.set("aggregate", " pu002 ").unwrap();
    d.set("number", "3").unwrap();
    assert_eq!(d.key("H12"), "H12.PU002.S03");
    d.set("function", "Messwert").unwrap();
    assert_eq!((d.function, d.io), (PointFunction::Measure, IoKind::Ai), "the channel class follows the function");
    d.set("code", "R07").unwrap();
    assert_eq!((d.code(), d.io), ("R07".to_string(), IoKind::Di));
    d.set("code", "Y").unwrap();
    assert_eq!((d.function, d.number), (PointFunction::Setpoint, 0), "a letter alone leaves the number to the caller");
    assert!(d.set("aggregate", " ").is_err());
    assert!(d.set("number", "0").is_err());
    assert!(d.set("code", "Q1").unwrap_err().contains("S01"));
    let mut bus = DataPoint { io: IoKind::Bus, ..pump_switch(&s) };
    bus.set("function", "A").unwrap();
    assert_eq!(bus.io, IoKind::Bus, "a bus value stays one");
}

#[test]
fn the_own_objects_of_a_schematic_go_into_the_project_it_joins_and_a_point_that_differs_stays() {
    let mut s = sample();
    let joined = add(&mut s.p, Object::Schematic(Schematic { name: "Halle".into(), path: "Halle.ewf".into(), ..Default::default() }), |i| match i {
        ObjectId::Schematic(x) => Some(x),
        _ => None,
    });
    // the project has H12.PU001.S01 and H12.PU001.S02
    let s01 = pump_switch(&s);
    add(&mut s.p, Object::DataPoint(s01.clone()), point);
    add(&mut s.p, Object::DataPoint(DataPoint { number: 2, text: "Pumpe Stufe 2".into(), ..s01.clone() }), point);

    // the schematic on its own: an article, the same S01, another S02, a new X01 and a point of a plant the project lacks
    let mut own = Project::new();
    let h12 = add(&mut own, Object::Plant(Plant { code: "H12".into(), ..Default::default() }), |i| match i {
        ObjectId::Plant(x) => Some(x),
        _ => None,
    });
    let l01 = add(&mut own, Object::Plant(Plant { code: "L01".into(), name: "Lüftung".into(), ..Default::default() }), |i| match i {
        ObjectId::Plant(x) => Some(x),
        _ => None,
    });
    add(&mut own, Object::ProjectArticle(ProjectArticle { article: "PG16".into(), quantity: 4.0, plant: Some(l01), ..Default::default() }), article);
    add(&mut own, Object::DataPoint(DataPoint { plant: h12, ..s01.clone() }), point);
    add(&mut own, Object::DataPoint(DataPoint { plant: h12, number: 2, text: "Pumpe schnell".into(), ..s01.clone() }), point);
    add(&mut own, Object::DataPoint(DataPoint { plant: h12, function: PointFunction::Measure, io: IoKind::Ai, text: "Vorlauf".into(), ..s01.clone() }), point);
    add(&mut own, Object::DataPoint(DataPoint { plant: l01, aggregate: "VE001".into(), ..s01.clone() }), point);

    let before = s.p.clone();
    let taken = s.p.take_objects(&own, joined).unwrap();
    assert_eq!((taken.articles, taken.points, taken.same), (1, 2, 1));
    let t = s.p.objects();
    let new_l01 = s.p.plant_of("L01", Some(joined)).expect("the plant the project lacked");
    assert_eq!((t.plants.get(new_l01).unwrap().name.as_str(), t.plants.get(new_l01).unwrap().schematic), ("Lüftung", Some(joined)));
    assert!(t.articles.iter().any(|(_, a)| a.article == "PG16" && a.plant == Some(new_l01)));
    assert!(t.data_points.iter().any(|(_, d)| d.key("H12") == "H12.PU001.X01" && d.text == "Vorlauf"));
    let s02: Vec<&str> = t.data_points.iter().filter(|(_, d)| d.code() == "S02").map(|(_, d)| d.text.as_str()).collect();
    assert_eq!(s02, ["Pumpe Stufe 2"], "the project keeps its own S02");
    // what stays with the schematic: only the S02 that differs
    let left: Vec<String> = taken.left.objects().data_points.iter().map(|(_, d)| format!("{} {}", d.code(), d.text)).collect();
    assert_eq!(left, ["S02 Pumpe schnell"]);
    assert!(taken.left.objects().articles.is_empty());

    // undo of the changes gives the project back as it was (ids are not given again)
    for d in taken.deltas.iter().rev() {
        s.p.revert(d).unwrap();
    }
    let all = |p: &Project| {
        (
            format!("{:?}", p.objects().plants.iter().collect::<Vec<_>>()),
            format!("{:?}", p.objects().articles.iter().collect::<Vec<_>>()),
            format!("{:?}", p.objects().data_points.iter().collect::<Vec<_>>()),
        )
    };
    assert_eq!(all(&s.p), all(&before));
}

#[test]
fn an_object_belongs_to_the_schematic_of_its_plant() {
    let mut s = sample();
    let schematic = |p: &mut Project, name: &str| {
        add(p, Object::Schematic(Schematic { name: name.into(), path: format!("{name}.ewf"), ..Default::default() }), |i| match i {
            ObjectId::Schematic(x) => Some(x),
            _ => None,
        })
    };
    let (a, b) = (schematic(&mut s.p, "A"), schematic(&mut s.p, "B"));
    let theirs = add(&mut s.p, Object::Plant(Plant { code: "H13".into(), schematic: Some(b), ..Default::default() }), |i| match i {
        ObjectId::Plant(x) => Some(x),
        _ => None,
    });
    let pump = pump_switch(&s);
    let in_b = add(&mut s.p, Object::DataPoint(DataPoint { plant: theirs, ..pump.clone() }), point);
    let whole = add(&mut s.p, Object::DataPoint(pump), point);
    let loose = add(&mut s.p, Object::ProjectArticle(ProjectArticle { article: "PG16".into(), quantity: 1.0, ..Default::default() }), article);
    assert!(!s.p.belongs_to(in_b.into(), Some(a)) && s.p.belongs_to(in_b.into(), Some(b)));
    assert!(s.p.belongs_to(whole.into(), Some(a)), "a plant of the whole project belongs to every schematic");
    assert!(s.p.belongs_to(loose.into(), Some(a)), "an article without a plant too");
    assert!(s.p.belongs_to(in_b.into(), None), "the own objects of a schematic without a project are all its own");
}
