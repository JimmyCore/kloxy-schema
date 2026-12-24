//! Freeze the public actuator vocabulary and compare the two production callers.
use kxcatalog::{
    equipment::evidence::{Contact, Fact, Observation, Variant},
    Author, Catalog, ConnRole, Current, Meta, Product, Status,
};
use kxcore::{articles::ArtSources, jobs::HeatingJob};
use serde_json::json;

#[test]
fn actuator_queries_agree_on_orders_uncertainty_and_refusals() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("catalogue-parity");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.join("Company"));
    let mut w = HeatingJob::open_example_copy(temp.path(), "project", "h01-ch").unwrap();
    let task = w.ai_new_task(1).unwrap();
    let sources = ArtSources::default();
    let dir = sources.paths().catalog;
    assert!(dir.starts_with(temp.path()), "{dir:?}");
    let mut cat = Catalog::open(&dir);
    let mut product = Product { meta: Meta::new("prod.training24"), maker: "Belimo".into(), typ: "Drehantrieb".into(), order_number: "TEST-A24".into(), ..Default::default() };
    product.meta.status = Status::Released;
    let variant = Variant { maker: product.maker.clone(), series: "Training".into(), order: product.order_number.clone(), market: "CH".into(), revision: "1".into() };
    let mut facts = vec![Fact::Supply { millivolts: 24000, current: Current::AcDc }, Fact::Signal { function: "Y".into(), code: "2-10V".into() }];
    for (name, function, role) in [("1", "G0", ConnRole::Zero), ("2", "G", ConnRole::Plus), ("3", "Y", ConnRole::SignalIn), ("5", "U", ConnRole::SignalOut)] {
        facts.push(Fact::Endpoint { kind: Contact::Lead, name: name.into(), function: function.into(), role });
    }
    for fact in facts {
        let claim = Observation { variant: variant.clone(), source: "Synthetic".into(), page: 1, fact };
        product.observe(vec![claim.clone()]).unwrap();
        product.review_observation(&claim, "Fixture").unwrap();
    }
    let author = Author("Fixture".into());
    cat.save_product(product, None, &author, "").unwrap();
    let mut bus = Product { meta: Meta::new("prod.trainingbus"), maker: "Belimo".into(), typ: "Drehantrieb Bus".into(), order_number: "TEST-A24-BUS".into(), ..Default::default() };
    bus.meta.status = Status::Released;
    cat.save_product(bus, None, &author, "").unwrap();
    for maker in ["Nord", "West"] {
        let mut other =
            Product { meta: Meta::new(&format!("prod.twin{}", maker.to_lowercase())), maker: maker.into(), typ: format!("Modell {maker}"), order_number: "TEST-TWIN".into(), ..Default::default() };
        other.meta.status = Status::Released;
        cat.save_product(other, None, &author, "").unwrap();
    }
    drop(cat);
    let twins = w.doc.find_articles("TEST-TWIN", 20, &sources);
    let agent = w.ai_tool(task, "search_article_master", &json!({"query":"TEST-TWIN"})).unwrap().0;
    assert_eq!(twins.len(), 2);
    assert_eq!(agent["found"], 2);
    for (i, twin) in twins.iter().enumerate() {
        assert!(twin.symbol.is_empty() && !twin.missing.is_empty());
        let matched = &agent["articles"][i]["match"];
        assert_eq!(matched["ambiguous"], true);
        assert!(matched["clarification"].as_str().unwrap().contains("Hersteller"));
    }
    let cases = [
        ("TEST-A24", Some("TEST-A24")),
        ("24 V 2–10 V", Some("TEST-A24")),
        ("4 Adern Stellsig", Some("TEST-A24")),
        ("Belimo stetig, vier Anschlüsse, mit Stellsignal", Some("TEST-A24")),
        ("Belmio stetig", Some("TEST-A24")),
        ("TEST-A24-BUS", Some("TEST-A24-BUS")),
        ("TEST-A24-BUS stetig", None),
        ("TEST-A24 TEST-A24-BUS", None),
        ("TEST-A24-BUS TEST-A24", None),
        ("230 V", None),
        ("0–10 V", None),
        ("TEST-A25", None),
    ];
    let table = kxdocs::articles::article_table(&sources.paths());
    let warm = kxdocs::articles::ArticleIndex::new(&table);
    let mut cold_ns = 0;
    let mut warm_ns = 0;
    for (query, expected) in cases {
        let start = std::time::Instant::now();
        let cold = kxdocs::articles::ArticleIndex::new(&table).query(query);
        cold_ns += start.elapsed().as_nanos();
        let start = std::time::Instant::now();
        let hits = warm.query(query);
        warm_ns += start.elapsed().as_nanos();
        let orders = hits.iter().map(|h| h.order()).collect::<Vec<_>>();
        assert_eq!(orders, cold.iter().map(|h| h.order()).collect::<Vec<_>>());
        let desktop = w.doc.find_articles(query, 20, &sources);
        let agent = w.ai_tool(task, "search_article_master", &json!({"query":query})).unwrap().0;
        let expected: Vec<_> = expected.into_iter().collect();
        assert_eq!(orders, expected, "{query}");
        assert_eq!(desktop.iter().map(|h| h.order.as_str()).collect::<Vec<_>>(), expected, "{query}");
        assert_eq!(agent["found"], expected.len(), "{query}");
        if expected.is_empty() {
            assert!(agent["note"].as_str().unwrap().contains("Kein Artikel"));
        }
        for (i, order) in expected.iter().enumerate() {
            let matched = &agent["articles"][i]["match"];
            assert_eq!(matched["order"], *order);
            assert_eq!(matched["review"], if *order == "TEST-A24" { "reviewedFields" } else { "unverified" });
            assert_eq!(matched["reason"], desktop[i].reason);
            if matched["approximate"] == true {
                assert!(desktop[i].symbol.is_empty() && !desktop[i].missing.is_empty());
                assert!(!matched["clarification"].as_str().unwrap().is_empty());
            }
        }
    }
    eprintln!("public catalogue queries={} rebuild_ns={cold_ns} warm_ns={warm_ns}", cases.len());
}
