//! Helpers shared by all areas.

use kxcatalog::{seed, AggregateType, Author, Catalog, Meta, Product};
use std::collections::BTreeMap;

pub fn who() -> Author {
    Author("A. Muster".into())
}

/// The seed type "PU" (pump).
pub fn pump() -> AggregateType {
    seed::default_types().into_iter().find(|t| t.code == "PU").unwrap()
}

pub fn params(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
    kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Empty temp folder with a catalog seeded with the 18 types, opened.
pub fn seeded(tag: &str) -> (kxtest::Temp, Catalog) {
    let t = kxtest::Temp::new(tag);
    Catalog::init_with_seed(t.path(), &who()).unwrap();
    let c = Catalog::open(t.path());
    (t, c)
}

pub fn product(maker: &str, typ: &str, ty: &str, art: &str, price: Option<f64>) -> Product {
    Product {
        meta: Meta::new(&kxcatalog::import::product_id(maker, typ)),
        maker: maker.into(),
        typ: typ.into(),
        aggregate_type: ty.into(),
        article_no: art.into(),
        supplier: String::new(),
        price,
        etim: String::new(),
        datasheet: String::new(),
        data: params(&[("power_kw", "0,25")]),
        connection: None,
        features: Vec::new(),
        ..Default::default()
    }
}

/// Seeded catalog with three products (two pumps, one damper actuator).
pub fn filled(tag: &str) -> (kxtest::Temp, Catalog) {
    let (t, mut c) = seeded(tag);
    c.save_product(product("Grundfos", "Magna3 32-100", "aggr.pu", "99221", Some(1250.5)), None, &who(), "t").unwrap();
    c.save_product(product("Wilo", "Stratos 40/1-8", "aggr.pu", "2090", Some(980.0)), None, &who(), "t").unwrap();
    c.save_product(product("Belimo", "LM24A", "aggr.kl", "LM24A", None), None, &who(), "t").unwrap();
    (t, c)
}
