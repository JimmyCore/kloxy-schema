//! The consistency check of the catalog and of an entry before it is saved.

use crate::common::{params, pump, seeded, who};
use kxcatalog::{Catalog, Channel, Condition, DatapointTemplate, Function, Meta, ParamDef, Product, Severity, Status};
use std::collections::BTreeMap;

#[test]
fn check_finds_what_cannot_work() {
    let t = kxtest::Temp::new("check");
    let mut c = Catalog::open(t.path());
    let mut ty = pump();
    ty.meta.id = "aggr.bad".into();
    ty.code = "pu1".into();
    ty.params.push(ParamDef { key: "drive".into(), label: "doppelt".into(), unit: String::new(), default: None, choices: vec![] });
    ty.datapoints.push(DatapointTemplate { function: Function::Y, channel: Channel::Di, text: "falscher Kanal".into(), required: false, when: None, key: String::new(), signal: String::new() });
    ty.datapoints.push(DatapointTemplate {
        function: Function::X,
        channel: Channel::Ai,
        text: "ohne Parameter".into(),
        required: false,
        when: Some(Condition { param: "gibtsnicht".into(), equals: vec!["x".into()] }),
        key: String::new(),
        signal: String::new(),
    });
    ty.datapoints.push(DatapointTemplate {
        function: Function::X,
        channel: Channel::Ai,
        text: "falsche Auswahl".into(),
        required: false,
        when: Some(Condition { param: "drive".into(), equals: vec!["turbo".into()] }),
        key: String::new(),
        signal: String::new(),
    });
    ty.meta.successor = Some("gibts.nicht".into());
    c.save_type(ty, None, &who(), "").unwrap();
    let p = Product {
        meta: Meta::new("prod.x"),
        maker: String::new(),
        typ: String::new(),
        aggregate_type: "weg".into(),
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
    c.save_product(p, None, &who(), "").unwrap();
    let texts: Vec<String> = c.check().into_iter().filter(|i| i.severity == Severity::Error).map(|i| i.text).collect();
    for want in ["AKS-Code", "Schlüssel leer oder doppelt", "unbekannten Parameter", "keine Auswahl", "Nachfolger „gibts.nicht“", "Aggregattyp „weg“", "Typ fehlt"] {
        assert!(texts.iter().any(|t| t.contains(want)), "fehlt: {want}\n{texts:#?}");
    }
    // the wrong channel is a warning, not an error
    assert!(c.check().iter().any(|i| i.severity == Severity::Warning && i.text.contains("passen nicht zusammen")));
}

#[test]
fn a_type_being_edited_is_checked_before_it_is_saved() {
    let (_t, c) = seeded("edit_check");
    let mut t = pump();
    assert!(c.check_type(&t).iter().all(|i| i.severity != Severity::Error), "{:?}", c.check_type(&t));
    t.meta.id = "Aggr PU".into();
    t.code = "P".into();
    t.datapoints[0].text.clear();
    let errs: Vec<String> = c.check_type(&t).into_iter().filter(|i| i.severity == Severity::Error).map(|i| i.text).collect();
    assert!(errs.iter().any(|e| e.contains("Kennung")) && errs.iter().any(|e| e.contains("AKS-Code")) && errs.iter().any(|e| e.contains("Text fehlt")), "{errs:?}");
    // the same code released twice is worth a warning
    let mut a = pump();
    a.meta.status = Status::Released;
    let mut c2 = c;
    c2.save_type(a.clone(), Some(1), &who(), "frei").unwrap();
    let mut b = pump();
    b.meta.id = "aggr.pu-fu".into();
    b.meta.status = Status::Released;
    assert!(c2.check_type(&b).iter().any(|i| i.text.contains("auch bei")), "{:?}", c2.check_type(&b));
}

#[test]
fn a_product_being_edited_is_checked_too() {
    let (_t, c) = seeded("edit_prod");
    let p = Product {
        meta: Meta::new("prod.x-y"),
        maker: "X".into(),
        typ: "".into(),
        aggregate_type: "aggr.zz".into(),
        article_no: String::new(),
        supplier: String::new(),
        price: None,
        etim: String::new(),
        datasheet: String::new(),
        data: params(&[("foo", "1")]),
        connection: None,
        features: Vec::new(),
        ..Default::default()
    };
    let errs: Vec<String> = c.check_product(&p).into_iter().map(|i| i.text).collect();
    assert!(errs.iter().any(|e| e.contains("aggr.zz")) && errs.iter().any(|e| e.contains("Typ fehlt")), "{errs:?}");
}
