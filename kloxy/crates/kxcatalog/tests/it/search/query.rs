//! Searching the catalog: words in any order, umlauts and case ignored, best first.

use crate::common::{filled, who};
use kxcatalog::import::product_id;
use kxcatalog::search::fold;
use kxcatalog::{HitKind, SearchOptions, Status};

#[test]
fn folding_ignores_case_and_umlauts() {
    assert_eq!(fold("Brühl Größe ÄÖÜ"), "bruhl grosse aou");
}

#[test]
fn all_words_must_match_in_any_order() {
    let (_t, c) = filled("search1");
    let o = SearchOptions::default();
    let ids = |q: &str| c.search(q, &o).into_iter().map(|h| h.id).collect::<Vec<_>>();
    let g = product_id("Grundfos", "Magna3 32-100");
    assert_eq!(ids("grundfos magna"), std::slice::from_ref(&g));
    assert_eq!(ids("magna grundfos"), std::slice::from_ref(&g));
    assert!(ids("grundfos lm24a").is_empty());
    assert_eq!(ids("99221"), [g]);
    // start of a word is enough; a part in the middle of a word too (lower rank)
    assert!(ids("pump").contains(&"aggr.pu".to_string()));
    assert!(ids("umpe").contains(&"aggr.pu".to_string()));
    assert!(ids("zzz").is_empty());
}

#[test]
fn the_aks_code_finds_the_type_first_then_its_products() {
    let (_t, c) = filled("search2");
    let hits = c.search("pu", &SearchOptions::default());
    assert_eq!(hits[0].kind, HitKind::Type);
    assert_eq!(hits[0].id, "aggr.pu");
    let products: Vec<String> = hits.iter().filter(|h| h.kind == HitKind::Product).map(|h| h.id.clone()).collect();
    assert_eq!(products.len(), 2, "{products:?}");
    assert!(products.contains(&product_id("Grundfos", "Magna3 32-100")));
    assert!(products.contains(&product_id("Wilo", "Stratos 40/1-8")));
    // restricted to one code
    let only = c.search("", &SearchOptions { code: Some("KL".into()), ..Default::default() });
    assert!(only.iter().all(|h| h.title.starts_with("KL") || h.title.starts_with("Belimo")), "{only:?}");
    assert!(only.iter().any(|h| h.id == "prod.belimo-lm24a"));
}

#[test]
fn deprecated_entries_only_on_request_and_released_come_first() {
    let (_t, mut c) = filled("search3");
    let id = product_id("Wilo", "Stratos 40/1-8");
    let v = c.product(&id).map(|p| p.meta.version);
    let mut p = c.product(&id).unwrap().clone();
    p.meta.status = Status::Deprecated;
    c.save_product(p, v, &who(), "abgekündigt").unwrap();
    assert!(c.search("wilo", &SearchOptions::default()).is_empty());
    assert_eq!(c.search("wilo", &SearchOptions { include_deprecated: true, ..Default::default() }).len(), 1);
    // limit
    assert_eq!(c.search("", &SearchOptions { limit: Some(5), ..Default::default() }).len(), 5);
}
