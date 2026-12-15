//! Project articles and data points of the project file in the lists of the schematic: an article counts in the bill
//! of materials by its quantity, a data point joins the one drawn with its key or is a row of its own with its channel.

use kxdocs::articles::ArtPaths;
use kxdocs::lists::{self as li, Sources};
use kxewf::session::Session;
use kxproject::{ArticlePurpose, DataPoint, Edit, IoKind, Object, ObjectId, Plant, PointFunction, Project, ProjectArticle};
use std::collections::BTreeMap;

fn add(p: &mut Project, o: Object) -> ObjectId {
    p.apply(&Edit::Add(o)).unwrap().new.unwrap()
}

fn plant(p: &mut Project, code: &str) -> kxproject::Id<Plant> {
    match add(p, Object::Plant(Plant { code: code.into(), name: code.into(), ..Plant::default() })) {
        ObjectId::Plant(x) => x,
        _ => unreachable!(),
    }
}

#[test]
fn a_project_article_counts_in_the_bill_of_materials_by_its_quantity() {
    let pr = kxtest::Projekt::mehrzweckhalle("kxdocs-project-articles");
    let mut s = Session::open(pr.path()).unwrap();
    let t = kxtest::Temp::new("kxdocs-project-articles");
    let paths = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let def = li::shipped_def("stueck").unwrap();
    let before = li::preview(&mut s, Sources { plant: None, articles: &paths, project: None, channels: None, schematic: None }, def).unwrap().data;
    let col = |h: &str| before.headers.iter().position(|x| x == h).unwrap();
    let drawn = before.rows[0][col("Artikel")].clone();
    let drawn_count: f64 = before.rows[0][col("Anzahl")].parse().unwrap();

    let mut p = Project::new();
    let h = plant(&mut p, "H12");
    add(&mut p, Object::ProjectArticle(ProjectArticle { article: "PG16".into(), quantity: 12.0, purpose: ArticlePurpose::Gland, plant: Some(h), ..Default::default() }));
    add(&mut p, Object::ProjectArticle(ProjectArticle { article: drawn.clone(), quantity: 2.0, ..Default::default() }));
    let src = Sources { plant: None, articles: &paths, project: Some(&p), channels: None, schematic: None };
    let after = li::preview(&mut s, src, def).unwrap().data;
    let row = |a: &str| after.rows.iter().find(|r| r[col("Artikel")] == a).unwrap_or_else(|| panic!("row {a}: {:?}", after.rows)).clone();
    assert_eq!(after.rows.len(), before.rows.len() + 1, "one new article, the other joins its devices");
    assert_eq!(row("PG16")[col("Anzahl")], "12");
    assert_eq!(row("PG16")[col("Benennung")], "Verschraubung");
    assert_eq!(row(&drawn)[col("Anzahl")].parse::<f64>().unwrap(), drawn_count + 2.0, "spare parts add to the drawn devices");

    // the list of project articles, with the object behind each row
    let def = li::shipped_def("projektartikel").unwrap();
    let own = li::run(def, &li::records_of(&mut s, src, def).unwrap());
    assert_eq!(own.rows.len(), 2);
    let col = |h: &str| own.headers.iter().position(|x| x == h).unwrap();
    let pg = own.rows.iter().position(|r| r[col("Artikel")] == "PG16").unwrap();
    assert_eq!((own.rows[pg][col("Zweck")].as_str(), own.rows[pg][col("Menge")].as_str(), own.rows[pg][col("Anlage")].as_str()), ("Verschraubung", "12", "H12"));
    assert!(matches!(own.refs[pg].objects[..], [ObjectId::ProjectArticle(_)]), "{:?}", own.refs[pg]);

    // a schematic without a project file has none
    let none = li::preview(&mut s, Sources { plant: None, articles: &paths, project: None, channels: None, schematic: None }, def).unwrap();
    assert!(none.data.rows.is_empty());
}

#[test]
fn a_data_point_of_the_project_joins_the_drawn_one_or_is_a_row_with_its_channel() {
    let t = kxtest::Temp::new("kxdocs-project-points");
    let paths = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let def = li::shipped_def("datenpunkte").unwrap();
    // a data point read from the drawing: plant, the aggregate column with its title, the code
    let mut drawn = li::Record::new(true);
    drawn.text("plant.code", "=H12").text("aggregate", "PU001 Pumpe Heizgruppe").text("code", "S01").text("function", "Schaltbefehl").text("channel", "DO");

    let mut p = Project::new();
    let h = plant(&mut p, "H12");
    // the same key as the drawn one: it gives its text to that row
    add(&mut p, Object::DataPoint(DataPoint { plant: h, aggregate: "PU001".into(), function: PointFunction::Switch, number: 1, io: IoKind::Do, text: "Pumpe Ein".into(), ..Default::default() }));
    // a new one: a row of its own, with the channel the PLC project binds it to
    add(&mut p, Object::DataPoint(DataPoint { plant: h, aggregate: "VE901".into(), function: PointFunction::Measure, number: 1, io: IoKind::Ai, text: "Abluft".into(), ..Default::default() }));
    let channels = BTreeMap::from([("H12.VE901.X01".to_string(), "A10 3".to_string())]);
    let src = Sources { plant: None, articles: &paths, project: Some(&p), channels: Some(&channels), schematic: None };
    let list = li::run(def, &li::with_project_objects(def, src, vec![drawn]));
    let col = |h: &str| list.headers.iter().position(|x| x == h).unwrap();
    let cells = |i: usize, cols: &[&str]| cols.iter().map(|c| list.rows[i][col(c)].clone()).collect::<Vec<_>>();
    assert_eq!(list.rows.len(), 2, "{:?}", list.rows);
    let joined = list.rows.iter().position(|r| r[col("Datenpunkt")] == "S01").unwrap();
    assert_eq!(cells(joined, &["Aggregat", "Text", "Kanal"]), ["PU001 Pumpe Heizgruppe", "Pumpe Ein", "DO"]);
    assert!(matches!(list.refs[joined].objects[..], [ObjectId::DataPoint(_)]), "the drawn row is the object too");
    let own = list.rows.iter().position(|r| r[col("Aggregat")] == "VE901").unwrap();
    assert_eq!(cells(own, &["Anlage", "Datenpunkt", "Kanal", "Steuergerät:Anschluss", "Text"]), ["H12", "X01", "AI", "A10 3", "Abluft"]);
    assert!(matches!(list.refs[own].objects[..], [ObjectId::DataPoint(_)]));
}
