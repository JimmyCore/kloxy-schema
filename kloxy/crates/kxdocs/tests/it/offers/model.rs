//! Positions from the model: one per plant and article, counted the way the device list counts; a sent offer against
//! the model now shows the changed quantities.

use kxdocs::articles::ArtPaths;
use kxdocs::lists::{self as li, Sources};
use kxdocs::offers;
use kxewf::session::Session;
use kxproject::{Count, Counted, Edit, Money, Object, Offer, OfferStatus, Plant, Price, Project, Quantity};

#[test]
fn positions_come_from_the_devices_of_each_plant_and_a_sent_offer_shows_what_changed() {
    let pr = kxtest::Projekt::mehrzweckhalle("kxdocs-offers");
    let mut s = Session::open(pr.path()).unwrap();
    let t = kxtest::Temp::new("kxdocs-offers");
    let paths = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let src0 = Sources { plant: None, articles: &paths, project: None };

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
    let (none, notes) = offers::from_model(&mut s, Sources { project: Some(&other), ..src0 }, &other).unwrap();
    assert!(none.is_empty());
    assert!(notes.iter().any(|n| n.contains(&format!("={}", codes[0]))), "{notes:?}");

    // the project knows the plants
    let mut p = Project::new();
    for c in &codes {
        p.apply(&Edit::Add(Object::Plant(Plant { code: c.clone(), ..Plant::default() }))).unwrap();
    }
    let src = Sources { plant: None, articles: &paths, project: Some(&p) };
    let (positions, _) = offers::from_model(&mut s, src, &p).unwrap();
    assert!(!positions.is_empty());
    assert!(positions.iter().all(|x| x.plant.is_some() && x.unit == "St" && matches!(&x.price, Price::Article { number, .. } if !number.is_empty())));

    // the quantities add up to the devices with an article
    let mut offer = Offer { number: "2026-001".into(), version: 1, positions, ..Offer::default() };
    let now = offers::values_now(&mut s, src, &p, &offer).unwrap();
    let total: f64 = now.iter().map(|(q, _)| q).sum();
    let all = offers::count(&mut s, src, &p, &Count { what: Counted::Devices, plant: None, article: String::new() }).unwrap();
    assert!(total > 0.0 && total <= all, "{total} of {all}");
    assert!(now.iter().all(|(q, pr)| *q >= 1.0 && pr.is_none()), "no prices in an empty article master");

    // sent with prices by hand for what the master lacks, then the model differs by one device
    offer.positions.iter_mut().for_each(|x| x.price = Price::Manual(Money(10_000)));
    let mut unpriced = offer.clone();
    unpriced.positions[0].price = Price::Article { number: "X".into(), frozen: None };
    assert!(unpriced.freeze(&now).unwrap_err().contains("Artikelstamm"));
    offer.freeze(&now).unwrap();
    offer.status = OfferStatus::Sent;
    assert!(offers::compare(&offer, &offers::values_now(&mut s, src, &p, &offer).unwrap()).is_empty(), "nothing changed yet");
    if let Quantity::Counted { frozen, .. } = &mut offer.positions[0].quantity {
        *frozen = Some(now[0].0 + 1.0);
    }
    let diff = offers::compare(&offer, &offers::values_now(&mut s, src, &p, &offer).unwrap());
    assert_eq!(diff.len(), 1);
    assert_eq!((diff[0].index, diff[0].quantity_now, diff[0].delta), (0, now[0].0, Money(-10_000)));

    // a count of sheets and data points per plant runs
    let plant = p.objects().plants.iter().next().map(|(id, _)| id);
    for what in [Counted::Sheets, Counted::DataPoints, Counted::Terminals, Counted::Cables] {
        offers::count(&mut s, src, &p, &Count { what, plant, article: String::new() }).unwrap();
    }
}
