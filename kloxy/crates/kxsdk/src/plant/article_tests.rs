//! Article connection: finding products and planning a swap.

use super::*;
use kxcatalog::Meta;
use std::collections::BTreeMap;

fn product(typ: &str, terminals: &str) -> Product {
    Product {
        meta: Meta::new("prod.x"),
        maker: "Siemens".into(),
        typ: typ.into(),
        aggregate_type: "aggr.tf".into(),
        article_no: String::new(),
        supplier: String::new(),
        price: None,
        etim: String::new(),
        datasheet: String::new(),
        data: BTreeMap::new(),
        connection: Some(Connection { signal: "Pt1000".into(), terminals: Connection::parse_terminals(terminals), ..Default::default() }),
        features: Vec::new(),
        ..Default::default()
    }
}

#[test]
fn products_are_found_by_type_and_filtered() {
    let d = std::env::temp_dir().join(format!("sgpt_aconn_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let who = kxcatalog::Author("test".into());
    kxcatalog::Catalog::init_with_seed(&d, &who).unwrap();
    let mut cat = kxcatalog::Catalog::open(&d);
    let ty = cat.types.first().map(|t| t.meta.id.clone()).unwrap();
    let mk = |maker: &str, typ: &str, ty: &str, id: &str| {
        let mut p = product(typ, "1, 2");
        p.maker = maker.into();
        p.aggregate_type = ty.into();
        p.meta = Meta::new(id);
        p
    };
    cat.save_product(mk("Siemens", "QAE2120", &ty, "prod.siemens-qae2120"), None, &who, "t").unwrap();
    cat.save_product(mk("Belimo", "01DT-1BH", &ty, "prod.belimo-01dt"), None, &who, "t").unwrap();
    assert_eq!(find_product(&cat, "qae2120").map(|p| p.maker.as_str()), Some("Siemens"));
    assert!(find_product(&cat, "nix").is_none() && find_product(&cat, " ").is_none());
    let all = products_for(&cat, Some(&ty), "");
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].maker, "Belimo", "sorted by maker");
    assert_eq!(products_for(&cat, Some(&ty), "sie 2120").len(), 1, "words in any order, any part");
    assert!(products_for(&cat, Some(&ty), "gibtsnicht").is_empty());
    assert_eq!(summary(find_product(&cat, "QAE2120").unwrap().connection.as_ref().unwrap()), "Pt1000, 2 Anschlüsse");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_plan_shows_before_and_after() {
    let mut old = product("QAE2120", "1:Messung, 2:Messung");
    old.price = Some(41.5);
    let mut new = product("01DT-1BH", "G, G0, Y");
    new.maker = "Belimo".into();
    {
        let c = new.connection.as_mut().unwrap();
        c.signal = "0–10 V".into();
        c.supply = "24 V AC/DC".into();
        c.symbol = "ETR020".into();
    }
    new.price = Some(88.0);
    let p = plan(Some(&old), "QAE2120", &new, &["1".into(), "2".into()], "ETR016", 1);
    let r = |what: &str| p.rows.iter().find(|r| r.what == what).cloned().unwrap_or_else(|| panic!("no row {what}: {:?}", p.rows));
    assert_eq!((r("Artikel").from.as_str(), r("Artikel").to.as_str()), ("Siemens QAE2120", "Belimo 01DT-1BH"));
    assert_eq!((r("Signal").from.as_str(), r("Signal").to.as_str()), ("Pt1000", "0–10 V"));
    assert_eq!((r("Speisung").from.as_str(), r("Speisung").to.as_str()), ("–", "24 V AC/DC"));
    assert_eq!((r("Preis").from.as_str(), r("Preis").to.as_str()), ("41.50", "88.00"));
    assert!(p.rows.iter().all(|r| r.what != "Leistung"), "no line where both sides are empty");
    assert_eq!(p.pins, vec![(1, "1".to_string(), "G".to_string()), (2, "2".to_string(), "G0".to_string())]);
    assert_eq!(p.symbol, Some(("ETR016".to_string(), "ETR020".to_string())));
    // 2 pins, 3 terminals; signal and supply change with a wired channel
    assert!(p.warnings.iter().any(|w| w.contains("2 Pins") && w.contains("3 Anschlüsse")), "{:?}", p.warnings);
    assert!(p.warnings.iter().any(|w| w.contains("Pt1000 → 0–10 V")));
    assert!(p.warnings.iter().any(|w| w.contains("Speisung")));
    // without a wired channel no channel warning; an unknown old article still shows the type
    let q = plan(None, "ALT-1", &new, &["1".into(), "2".into(), "3".into()], "ETR020", 0);
    assert!(q.warnings.is_empty(), "{:?}", q.warnings);
    assert_eq!(q.rows[0], Row { what: "Artikel", from: "ALT-1".into(), to: "Belimo 01DT-1BH".into() });
    assert!(q.symbol.is_none(), "same symbol: nothing to swap");
    assert!(q.rows.iter().any(|r| r.what == "Signal" && r.from == "–"));
}

#[test]
fn a_type_label_must_resolve_to_one_live_product() {
    let dir = kxtest::Temp::new("article-choice");
    let mut cat = kxcatalog::Catalog::open(dir.path());
    let mut first = product("QAE2120", "1,2");
    first.meta.status = Status::Released;
    cat.products.push(first);
    let mut second = product("qae2120", "3,5");
    second.maker = "Other".into();
    second.meta.id = "prod.other".into();
    cat.products.push(second);
    assert!(resolve_type(&cat, " QAE2120 ").is_err());
    assert!(find_product(&cat, "qae2120").is_none());
    cat.products[1].meta.status = Status::Deprecated;
    assert_eq!(find_product(&cat, "qae2120").unwrap().maker, "Siemens");
    cat.products[0].meta.status = Status::Deprecated;
    assert!(resolve_type(&cat, "QAE2120").is_err());
}
