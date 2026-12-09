//! Connection data of a product: file round trip and check.

use crate::common::seeded;
use kxcatalog::{Connection, Meta, Product, Terminal};
use std::collections::BTreeMap;

#[test]
fn connection_round_trips_and_is_checked() {
    let (_t, cat) = seeded("conn");
    let ty = cat.types.first().map(|t| t.meta.id.clone()).unwrap();
    let mut p = Product {
        meta: Meta::new("prod.siemens-qae2120"),
        maker: "Siemens".into(),
        typ: "QAE2120.010".into(),
        aggregate_type: ty,
        article_no: String::new(),
        supplier: String::new(),
        price: None,
        etim: String::new(),
        datasheet: String::new(),
        data: BTreeMap::new(),
        connection: None,
        features: Vec::new(),
        ..Default::default()
    };
    let c =
        Connection { signal: "Pt1000".into(), supply: String::new(), va: None, range: "-50…150 °C".into(), symbol: "ETR016".into(), terminals: Connection::parse_terminals("1:Messung, 2:Messung") };
    assert_eq!(c.terminals.len(), 2);
    assert_eq!(c.terminals_text(), "1:Messung, 2:Messung");
    assert_eq!(Connection::parse_terminals(" 1 ; 2:Y,, ").iter().map(|t| (t.name.as_str(), t.function.as_str())).collect::<Vec<_>>(), [("1", ""), ("2", "Y")]);
    p.connection = Some(c.clone());
    assert!(cat.check_product(&p).iter().all(|i| !i.text.contains("Anschluss")));
    // the file keeps the connection and a product without one stays as it was (no `connection` key)
    let json = serde_json::to_string(&p).unwrap();
    assert!(json.contains("\"connection\""));
    let q: Product = serde_json::from_str(&json).unwrap();
    assert_eq!(q.connection, Some(c));
    let mut plain = p.clone();
    plain.connection = None;
    assert!(!serde_json::to_string(&plain).unwrap().contains("connection"));
    // a duplicate and an empty label are findings
    p.connection.as_mut().unwrap().terminals.push(Terminal { name: "1".into(), function: String::new() });
    p.connection.as_mut().unwrap().terminals.push(Terminal::default());
    let texts: Vec<String> = cat.check_product(&p).into_iter().map(|i| i.text).collect();
    assert!(texts.iter().any(|t| t.contains("doppelt")) && texts.iter().any(|t| t.contains("ohne Bezeichnung")), "{texts:?}");
}
