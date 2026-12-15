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
    let devices = li::preview(&mut s, src0, li::shipped_def("geraete").unwrap()).unwrap().data;
    let col = |h: &str| devices.headers.iter().position(|x| x == h).unwrap();
    let mut codes: Vec<String> = devices.rows.iter().map(|r| r[col("Anlage")].trim_start_matches('=').to_string()).filter(|c| !c.is_empty()).collect();
    codes.sort();
    codes.dedup();
    assert!(!codes.is_empty());

    // a project that does not know the plants of the devices offers none of them and says so
    let mut other = Project::new();
    other.apply(&Edit::Add(Object::Plant(Plant { code: "ZZ9".into(), ..Plant::default() }))).unwrap();
    let over = Schematics { devices: vec![Book::devices(&s)], session: None };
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
    let mut over = Schematics { devices: vec![Book::devices(&s)], session: Some(&mut s) };
    let now = offers::values_now(&mut over, src, &p, &offer).unwrap();
    let total: f64 = now.iter().map(|(q, _)| q).sum();
    let all = offers::count(&mut over, src, &p, &Count { what: Counted::Devices, plant: None, article: String::new() }).unwrap();
    assert!(total > 0.0 && total <= all, "{total} of {all}");
    assert!(now.iter().all(|(q, pr)| *q >= 1.0 && pr.is_none()), "no prices in an empty article master");

    // sent with prices by hand for what the master lacks, then the model differs by one device
    offer.positions.iter_mut().for_each(|x| x.price = Price::Manual(Money(10_000)));
    let mut unpriced = offer.clone();
    unpriced.positions[0].price = Price::Article { number: "X".into(), frozen: None };
    assert!(unpriced.freeze(&now).unwrap_err().contains("Artikelstamm"));
    offer.freeze(&now).unwrap();
    offer.status = OfferStatus::Sent;
    assert!(offers::compare(&offer, &offers::values_now(&mut over, src, &p, &offer).unwrap()).is_empty(), "nothing changed yet");
    if let Quantity::Counted { frozen, .. } = &mut offer.positions[0].quantity {
        *frozen = Some(now[0].0 + 1.0);
    }
    let diff = offers::compare(&offer, &offers::values_now(&mut over, src, &p, &offer).unwrap());
    assert_eq!(diff.len(), 1);
    assert_eq!((diff[0].index, diff[0].quantity_now, diff[0].delta), (0, now[0].0, Money(-10_000)));

    // a count of sheets and data points per plant runs
    let plant = p.objects().plants.iter().next().map(|(id, _)| id);
    for what in [Counted::Sheets, Counted::DataPoints, Counted::Terminals, Counted::Cables] {
        offers::count(&mut over, src, &p, &Count { what, plant, article: String::new() }).unwrap();
    }
}

#[test]
fn the_counts_of_an_offer_agree_with_the_rows_of_the_lists() {
    let pr = kxtest::Projekt::mehrzweckhalle("kxdocs-offers-count");
    let mut s = Session::open(pr.path()).unwrap();
    let t = kxtest::Temp::new("kxdocs-offers-count");
    let paths = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let src = Sources { plant: None, articles: &paths, project: None, channels: None, schematic: None };
    let rows = |s: &mut Session, id: &str| li::preview(s, src, li::shipped_def(id).unwrap()).unwrap().data.rows.len();
    let (devices, cables, terminals) = (rows(&mut s, "geraete"), rows(&mut s, "kabel"), rows(&mut s, "klemmen"));
    assert!(devices > 0 && terminals > 0);
    let p = Project::new();
    let mut over = Schematics { devices: vec![Book::devices(&s)], session: None };
    let mut count = |what| offers::count(&mut over, src, &p, &Count { what, plant: None, article: String::new() }).unwrap() as usize;
    assert_eq!((count(Counted::Devices), count(Counted::Cables), count(Counted::Terminals)), (devices, cables, terminals));

    // sheets and data points need the lists of an EWF schematic
    let e = offers::count(&mut over, src, &p, &Count { what: Counted::Sheets, plant: None, article: String::new() }).unwrap_err();
    assert!(e.contains("EWF"), "{e}");

    // the same schematic twice counts its devices once, its terminals twice
    let mut twice = Schematics { devices: vec![Book::devices(&s), Book::devices(&s)], session: None };
    let n = |what| Count { what, plant: None, article: String::new() };
    assert_eq!(offers::count(&mut twice, src, &p, &n(Counted::Devices)).unwrap() as usize, devices);
    assert_eq!(offers::count(&mut twice, src, &p, &n(Counted::Terminals)).unwrap() as usize, 2 * terminals);
}
