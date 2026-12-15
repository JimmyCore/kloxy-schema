//! Positions from the model: one per plant and article, counted the way the device list counts; a sent offer against
//! the model now shows the changed quantities.

use kxdocs::articles::ArtPaths;
use kxdocs::lists::{self as li, Sources};
use kxdocs::offers::{self, Schematics};
use kxewf::session::Session;
use kxmodel::edit::Book;
use kxproject::{Count, Counted, Edit, Money, Object, Offer, OfferStatus, Plant, Price, Project, Quantity};

#[test]
fn positions_come_from_the_devices_of_each_plant_and_a_sent_offer_shows_what_changed() {
    let pr = kxtest::Projekt::mehrzweckhalle("kxdocs-offers");
    let mut s = Session::open(pr.path()).unwrap();
    let t = kxtest::Temp::new("kxdocs-offers");
    let paths = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let src0 = Sources { plant: None, articles: &paths, project: None, channels: None, schematic: None };

    // the plants of the sample's devices with an article, from the device list
    let devices = crate::dokumente::lists::preview(&mut s, src0, li::shipped_def("geraete").unwrap()).unwrap().data;
    let col = |h: &str| devices.headers.iter().position(|x| x == h).unwrap();
    let mut codes: Vec<String> = devices.rows.iter().map(|r| r[col("Anlage")].trim_start_matches('=').to_string()).filter(|c| !c.is_empty()).collect();
    codes.sort();
    codes.dedup();
    assert!(!codes.is_empty());

    // a project that does not know the plants of the devices offers none of them and says so
    let mut other = Project::new();
    other.apply(&Edit::Add(Object::Plant(Plant { code: "ZZ9".into(), ..Plant::default() }))).unwrap();
    let over = Schematics { devices: vec![(None, Book::devices(&s))] };
    let (none, notes) = offers::from_model(&over, Sources { project: Some(&other), ..src0 }, &other).unwrap();
    assert!(none.is_empty());
    assert!(notes.iter().any(|n| n.contains(&format!("={}", codes[0]))), "{notes:?}");

    // the project knows the plants
    let mut p = Project::new();
    for c in &codes {
        p.apply(&Edit::Add(Object::Plant(Plant { code: c.clone(), ..Plant::default() }))).unwrap();
    }
    let src = Sources { plant: None, articles: &paths, project: Some(&p), channels: None, schematic: None };
    let (positions, _) = offers::from_model(&over, src, &p).unwrap();
    assert!(!positions.is_empty());
    assert!(positions.iter().all(|x| x.plant.is_some() && x.unit == "St" && matches!(&x.price, Price::Article { number, .. } if !number.is_empty())));

    // the quantities add up to the devices with an article
    let mut offer = Offer { number: "2026-001".into(), version: 1, positions, ..Offer::default() };
    let over = Schematics { devices: vec![(None, Book::devices(&s))] };
    let now = offers::values_now(&over, src, &p, &offer).unwrap();
    let total: f64 = now.iter().map(|(q, _)| q).sum();
    let all = offers::count(&over, &p, &Count { what: Counted::Devices, plant: None, article: String::new() }).unwrap();
    assert!(total > 0.0 && total <= all, "{total} of {all}");
    assert!(now.iter().all(|(q, pr)| *q >= 1.0 && pr.is_none()), "no prices in an empty article master");

    // sent with prices by hand for what the master lacks, then the model differs by one device
    offer.positions.iter_mut().for_each(|x| x.price = Price::Manual(Money(10_000)));
    let mut unpriced = offer.clone();
    unpriced.positions[0].price = Price::Article { number: "X".into(), frozen: None };
    assert!(unpriced.freeze(&now).unwrap_err().contains("Artikelstamm"));
    offer.freeze(&now).unwrap();
    offer.status = OfferStatus::Sent;
    assert!(offers::compare(&offer, &offers::values_now(&over, src, &p, &offer).unwrap()).is_empty(), "nothing changed yet");
    if let Quantity::Counted { frozen, .. } = &mut offer.positions[0].quantity {
        *frozen = Some(now[0].0 + 1.0);
    }
    let diff = offers::compare(&offer, &offers::values_now(&over, src, &p, &offer).unwrap());
    assert_eq!(diff.len(), 1);
    assert_eq!((diff[0].index, diff[0].quantity_now, diff[0].delta), (0, now[0].0, Money(-10_000)));

    // a count of terminals and cables per plant runs
    let plant = p.objects().plants.iter().next().map(|(id, _)| id);
    for what in [Counted::Terminals, Counted::Cables] {
        offers::count(&over, &p, &Count { what, plant, article: String::new() }).unwrap();
    }
}

#[test]
fn the_counts_of_an_offer_agree_with_the_rows_of_the_lists() {
    let pr = kxtest::Projekt::mehrzweckhalle("kxdocs-offers-count");
    let mut s = Session::open(pr.path()).unwrap();
    let t = kxtest::Temp::new("kxdocs-offers-count");
    let paths = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let src = Sources { plant: None, articles: &paths, project: None, channels: None, schematic: None };
    let rows = |s: &mut Session, id: &str| crate::dokumente::lists::preview(s, src, li::shipped_def(id).unwrap()).unwrap().data.rows.len();
    let (devices, cables, terminals) = (rows(&mut s, "geraete"), rows(&mut s, "kabel"), rows(&mut s, "klemmen"));
    assert!(devices > 0 && terminals > 0);
    let p = Project::new();
    let over = Schematics { devices: vec![(None, Book::devices(&s))] };
    let count = |what| offers::count(&over, &p, &Count { what, plant: None, article: String::new() }).unwrap() as usize;
    assert_eq!((count(Counted::Devices), count(Counted::Cables), count(Counted::Terminals)), (devices, cables, terminals));

    // sheets are not counted from the model
    let e = offers::count(&over, &p, &Count { what: Counted::Sheets, plant: None, article: String::new() }).unwrap_err();
    assert!(e.contains("nicht"), "{e}");

    // the same schematic twice counts its devices once, its terminals twice
    let twice = Schematics { devices: vec![(None, Book::devices(&s)), (None, Book::devices(&s))] };
    let n = |what| Count { what, plant: None, article: String::new() };
    assert_eq!(offers::count(&twice, &p, &n(Counted::Devices)).unwrap() as usize, devices);
    assert_eq!(offers::count(&twice, &p, &n(Counted::Terminals)).unwrap() as usize, 2 * terminals);
}

#[test]
fn project_articles_and_data_points_count_in_an_offer_and_an_article_keeps_its_unit() {
    use kxproject::{DataPoint, IoKind, PointFunction, ProjectArticle};
    let pr = kxtest::Projekt::mehrzweckhalle("kxdocs-offers-objects");
    let s = Session::open(pr.path()).unwrap();
    let t = kxtest::Temp::new("kxdocs-offers-objects");
    let paths = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let over = Schematics { devices: vec![(None, Book::devices(&s))] };

    // a project that knows the plants of the devices
    let mut p = Project::new();
    let codes: std::collections::BTreeSet<String> = Book::devices(&s).devices().iter().map(|d| d.plant.trim().trim_start_matches('=').to_string()).filter(|c| !c.is_empty()).collect();
    for c in &codes {
        p.apply(&Edit::Add(Object::Plant(Plant { code: c.clone(), ..Plant::default() }))).unwrap();
    }
    // the prices come from the article master; the project is the argument the counts run on
    let src = Sources { plant: None, articles: &paths, project: None, channels: None, schematic: None };
    let (positions, _) = offers::from_model(&over, src, &p).unwrap();
    let first = positions[0].clone();
    let Quantity::Counted { count, .. } = &first.quantity else { panic!("a counted position") };
    let drawn = offers::count(&over, &p, count).unwrap();

    // three more of the same article in the project file count with the drawn devices
    let plant = first.plant;
    let article = |article: &str, quantity: f64, unit: &str, plant| Object::ProjectArticle(ProjectArticle { article: article.into(), quantity, unit: unit.into(), plant, ..Default::default() });
    let Price::Article { number, .. } = &first.price else { panic!("an article position") };
    p.apply(&Edit::Add(article(number, 3.0, "", plant))).unwrap();
    assert_eq!(offers::count(&over, &p, count).unwrap(), drawn + 3.0);

    // a cable listed in metres is its own position in metres
    p.apply(&Edit::Add(article("KAB-NYM-3x1.5", 12.0, "m", plant))).unwrap();
    let (positions, _) = offers::from_model(&over, src, &p).unwrap();
    let cable = positions.iter().find(|x| matches!(&x.price, Price::Article { number, .. } if number == "KAB-NYM-3x1.5")).expect("a position for the listed cable");
    assert_eq!(cable.unit, "m");
    let Quantity::Counted { count: c, .. } = &cable.quantity else { panic!() };
    assert_eq!(offers::count(&over, &p, c).unwrap(), 12.0);

    // listed once more without a plant: one position over the whole project, nothing counted twice
    p.apply(&Edit::Add(article("KAB-NYM-3x1.5", 5.0, "m", None))).unwrap();
    let (positions, _) = offers::from_model(&over, src, &p).unwrap();
    let cables: Vec<_> = positions.iter().filter(|x| matches!(&x.price, Price::Article { number, .. } if number == "KAB-NYM-3x1.5")).collect();
    assert_eq!((cables.len(), cables[0].plant), (1, None));
    let Quantity::Counted { count: c, .. } = &cables[0].quantity else { panic!() };
    assert_eq!(offers::count(&over, &p, c).unwrap(), 17.0);

    // data points are counted from the project file, per plant
    let plant = plant.expect("a plant of the project");
    for (aggregate, number) in [("PU001", 1), ("PU002", 1)] {
        p.apply(&Edit::Add(Object::DataPoint(DataPoint { plant, aggregate: aggregate.into(), function: PointFunction::Switch, number, io: IoKind::Do, ..Default::default() }))).unwrap();
    }
    let points = |plant| offers::count(&over, &p, &Count { what: Counted::DataPoints, plant, article: String::new() }).unwrap();
    assert_eq!(points(Some(plant)), 2.0);
    assert_eq!(points(None), 2.0);
}

#[test]
fn a_device_counts_once_per_plant_and_the_same_code_in_two_schematics_is_two_plants_unless_codes_are_unique_in_the_project() {
    use kxproject::{PlantScope, Schematic};
    let pr = kxtest::Projekt::mehrzweckhalle("kxdocs-offers-schematics");
    let s = Session::open(pr.path()).unwrap();
    let codes: std::collections::BTreeSet<String> = Book::devices(&s).devices().iter().map(|d| d.plant.trim().trim_start_matches('=').to_string()).filter(|c| !c.is_empty()).collect();
    let all = |scope: PlantScope| {
        let mut p = Project::new();
        let mut head = p.head().clone();
        head.plant_scope = scope;
        p.apply(&Edit::SetHead(head)).unwrap();
        let mut ids = Vec::new();
        for name in ["Nord", "Süd"] {
            let id = match p.apply(&Edit::Add(Object::Schematic(Schematic { name: name.into(), path: format!("{name}.ewf"), ..Default::default() }))).unwrap().new {
                Some(kxproject::ObjectId::Schematic(id)) => id,
                other => panic!("{other:?}"),
            };
            for c in &codes {
                let home = p.plant_home(Some(id));
                if p.plant_of(c, Some(id)).is_none() {
                    p.apply(&Edit::Add(Object::Plant(Plant { code: c.clone(), schematic: home, ..Plant::default() }))).unwrap();
                }
            }
            ids.push(id);
        }
        let over = Schematics { devices: ids.iter().map(|id| (Some(*id), Book::devices(&s))).collect() };
        let n = offers::count(&over, &p, &Count { what: Counted::Devices, plant: None, article: String::new() }).unwrap();
        // a count for the plant of one schematic counts only its devices
        let one = p.plant_of(codes.iter().next().unwrap(), Some(ids[0])).unwrap();
        let in_one = offers::count(&over, &p, &Count { what: Counted::Devices, plant: Some(one), article: String::new() }).unwrap();
        (n, in_one)
    };
    let (per_schematic, one_a) = all(PlantScope::Schematic);
    let (in_project, one_b) = all(PlantScope::Project);
    assert_eq!(per_schematic, 2.0 * in_project, "the copy's devices belong to its own plants");
    assert_eq!(one_a, one_b, "one plant holds the same devices either way");
    assert!(in_project > 0.0);
}
