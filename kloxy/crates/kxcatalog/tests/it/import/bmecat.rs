//! BMEcat export of products and reading it back.

use kxcatalog::{EtimFeature, Meta, Product};

#[test]
fn products_go_out_as_bmecat_and_come_back() {
    let mut p = Product {
        meta: Meta::new("prod.a"),
        maker: "Siemens & Co".into(),
        typ: "QAE2120".into(),
        article_no: "BPZ:QAE2120".into(),
        price: Some(212.5),
        name: "Fühler <Pt1000>".into(),
        etim: "EC001234".into(),
        ..Default::default()
    };
    p.features.push(EtimFeature { id: "EF000200".into(), value: "-50".into(), unit: "CEL".into() });
    let q = Product { meta: Meta::new("prod.b"), typ: "LC1D09".into(), ..Default::default() };
    let xml = kxcatalog::bmecat_write::write(&[&p, &q], "Firma");
    let back = kxcatalog::etim::parse_bmecat(&xml).unwrap();
    assert_eq!(back.len(), 2);
    assert_eq!((back[0].pid.as_str(), back[0].maker.as_str(), back[0].typ.as_str(), back[0].name.as_str()), ("BPZ:QAE2120", "Siemens & Co", "QAE2120", "Fühler <Pt1000>"));
    assert_eq!((back[0].class.as_str(), back[0].features.len(), back[0].price), ("EC001234", 1, Some(212.5)));
    assert_eq!((back[1].pid.as_str(), back[1].maker.as_str()), ("LC1D09", "Firma"));
}
