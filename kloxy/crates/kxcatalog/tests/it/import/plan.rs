//! Planning and applying an import: what would happen, repeated imports, bad rows, races.

use super::parse::LIST;
use crate::common::{seeded, who};
use kxcatalog::import::*;
use kxcatalog::{Author, Catalog, Status};

fn opts(t: &Table) -> ImportOptions {
    ImportOptions { mapping: auto_mapping(&t.headers), ..Default::default() }
}

#[test]
fn a_plan_says_what_would_happen_and_writes_nothing() {
    let (t, c) = seeded("plan");
    let t0 = parse_table(LIST);
    let p = plan(&c, &t0, &opts(&t0));
    assert_eq!(p.counts(), (3, 0, 0, 0), "{:#?}", p.outcomes);
    assert!(c.products.is_empty() && !t.join("produkte").exists(), "planning does not write");
    let RowOutcome::New { product, row } = &p.outcomes[0] else { panic!() };
    assert_eq!(*row, 2);
    assert_eq!((product.meta.id.as_str(), product.maker.as_str(), product.aggregate_type.as_str()), ("prod.grundfos-magna3-32-80", "Grundfos", "aggr.pu"));
    assert_eq!((product.price, product.article_no.as_str(), product.supplier.as_str(), product.etim.as_str()), (Some(1250.5), "98050", "Sanitas", "EC000469"));
    // technical data by parameter; the choice is written like the catalog writes it ("FU" → "fu")
    assert_eq!(product.data.get("drive").map(|s| s.as_str()), Some("fu"));
    assert_eq!(product.data.get("power_kw").map(|s| s.as_str()), Some("0,25"));
    assert_eq!(product.meta.status, Status::Draft);
    let RowOutcome::New { product: wilo, .. } = &p.outcomes[1] else { panic!() };
    assert_eq!(wilo.supplier, "Hälg");
    assert_eq!(wilo.price, Some(389.0));
    let RowOutcome::New { product: belimo, .. } = &p.outcomes[2] else { panic!() };
    assert_eq!((belimo.aggregate_type.as_str(), belimo.price), ("aggr.kl", Some(212.0)));
}

#[test]
fn importing_twice_changes_nothing_and_a_new_price_updates_only_the_price() {
    let (t, mut c) = seeded("twice");
    let t1 = parse_table(LIST);
    let plan0 = plan(&c, &t1, &opts(&t1));
    let done = apply(&mut c, &plan0, &who(), "liste.csv");
    assert_eq!((done.added, done.updated, done.failed.len()), (3, 0, 0));
    assert!(c.check().iter().all(|i| !(i.id.starts_with("prod.") && i.severity == kxcatalog::Severity::Error)), "{:?}", c.check());
    // same list again
    let again = plan(&c, &t1, &opts(&t1));
    assert_eq!(again.counts(), (0, 0, 3, 0));
    assert_eq!(apply(&mut c, &again, &who(), "liste.csv"), Applied::default());
    // new price and an empty ETIM cell: price changes, ETIM stays
    let t2 = parse_table("Hersteller;Typ;Aggregat;Preis;ETIM\nGrundfos;Magna3 32-80;PU;1199;\n");
    let p2 = plan(&c, &t2, &opts(&t2));
    let RowOutcome::Changed { fields, product, .. } = &p2.outcomes[0] else { panic!("{:?}", p2.outcomes) };
    assert_eq!(fields, &vec!["Preis".to_string()]);
    assert_eq!((product.price, product.etim.as_str(), product.supplier.as_str()), (Some(1199.0), "EC000469", "Sanitas"));
    let done = apply(&mut c, &p2, &who(), "preise.csv");
    assert_eq!((done.added, done.updated), (0, 1));
    let again = Catalog::open(t.path());
    assert_eq!(again.product("prod.grundfos-magna3-32-80").unwrap().meta.version, 2);
    // the log tells where it came from and what changed
    let l = again.changes("prod.grundfos-magna3-32-80", 1);
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].note, "Import preise.csv: Preis");
}

#[test]
fn bad_rows_are_skipped_with_a_reason_and_do_not_stop_the_others() {
    let (_t, c) = seeded("skip");
    let t = parse_table(
        "Hersteller;Typ;Aggregat;Preis;Antrieb\n\
;Ohne Hersteller;PU;1;\n\
A;Unbekannter Typ;ZZ;1;\n\
B;Ohne Code;;1;\n\
C;Preis kaputt;PU;auf Anfrage;\n\
D;Falsche Auswahl;PU;5;turbo\n\
E;Gut;PU;7;fu\n\
E;Gut;PU;7;fu\n",
    );
    let p = plan(&c, &t, &opts(&t));
    let reasons: Vec<String> = p
        .outcomes
        .iter()
        .map(|o| match o {
            RowOutcome::Skipped { reason, row } => format!("{row}: {reason}"),
            RowOutcome::New { row, .. } => format!("{row}: neu"),
            _ => "?".into(),
        })
        .collect();
    // without maker or code: an electrical article of the company (the catalog is the article master)
    assert_eq!(reasons[0], "2: neu", "{reasons:?}");
    assert!(reasons[1].contains("„ZZ“ gibt es im Katalog nicht"), "{reasons:?}");
    assert_eq!(reasons[2], "4: neu", "{reasons:?}");
    assert!(reasons[3].contains("Preis „auf Anfrage“"), "{reasons:?}");
    assert!(reasons[4].contains("turbo") && reasons[4].contains("direkt / fu"), "{reasons:?}");
    assert_eq!(reasons[5], "7: neu");
    assert!(reasons[6].contains("schon in Zeile 7"), "{reasons:?}");
    // a default code serves rows without one
    let t = parse_table("Hersteller;Typ\nB;Ohne Code\n");
    let o = ImportOptions { mapping: auto_mapping(&t.headers), default_code: Some("pu".into()), ..Default::default() };
    assert_eq!(plan(&c, &t, &o).counts(), (1, 0, 0, 0));
}

#[test]
fn two_makers_types_with_the_same_slug_do_not_overwrite_each_other() {
    let (_t, mut c) = seeded("slug");
    let t = parse_table("Hersteller;Typ;Aggregat\nAB;X 1;PU\n");
    let plan0 = plan(&c, &t, &opts(&t));
    apply(&mut c, &plan0, &who(), "a.csv");
    // "AB" + "X-1" gives the same id as "AB" + "X 1"
    let t = parse_table("Hersteller;Typ;Aggregat\nAB;X-1;PU\n");
    let p = plan(&c, &t, &opts(&t));
    assert!(matches!(&p.outcomes[0], RowOutcome::Skipped { reason, .. } if reason.contains("gehört schon zu")), "{:?}", p.outcomes);
    assert_eq!(product_id("Müller & Söhne", "Typ ß/2"), "prod.mueller-soehne-typ-ss-2");
    assert!(product_id("", "---").is_empty());
    let empty = parse_table("Hersteller;Typ\n;---\n");
    assert_eq!(plan(&c, &empty, &opts(&empty)).counts(), (0, 0, 0, 1));
}

#[test]
fn a_product_that_somebody_else_saved_meanwhile_is_reported_not_overwritten() {
    let (d, mut c) = seeded("race");
    let t = parse_table("Hersteller;Typ;Aggregat;Preis\nAB;X 1;PU;10\n");
    let plan0 = plan(&c, &t, &opts(&t));
    apply(&mut c, &plan0, &who(), "a.csv");
    let t2 = parse_table("Hersteller;Typ;Aggregat;Preis\nAB;X 1;PU;20\n");
    let p = plan(&c, &t2, &opts(&t2));
    // another person saves the product before this import is applied
    let mut other = Catalog::open(d.path());
    let mut prod = other.product("prod.ab-x-1").unwrap().clone();
    prod.supplier = "von anderer Person".into();
    other.save_product(prod, Some(1), &Author("B".into()), "").unwrap();
    let done = apply(&mut c, &p, &who(), "b.csv");
    assert_eq!((done.added, done.updated, done.failed.len()), (0, 0, 1));
    assert!(done.failed[0].1.contains("inzwischen geändert"));
    let now = Catalog::open(d.path());
    assert_eq!((now.product("prod.ab-x-1").unwrap().price, now.product("prod.ab-x-1").unwrap().supplier.as_str()), (Some(10.0), "von anderer Person"));
}

#[test]
fn a_column_chosen_for_a_parameter_fills_it_and_a_skipped_one_does_not() {
    let (_t, c) = seeded("params");
    let t = parse_table(
        "Hersteller;Typ;Aggregat;P2 [kW];Antrieb
Grundfos;TP 40;PU;0,75;fu
",
    );
    let mut m = auto_mapping(&t.headers);
    // "P2" is not a parameter name: nothing without a choice
    let o = ImportOptions { mapping: m.clone(), ..Default::default() };
    let RowOutcome::New { product, .. } = &plan(&c, &t, &o).outcomes[0] else { panic!() };
    assert_eq!(product.data.get("power_kw"), None);
    assert_eq!(product.data.get("drive").map(String::as_str), Some("fu"));
    // chosen by hand → Leistung; "Antrieb" left out on purpose
    m.params.insert(3, "power_kw".into());
    m.skip.insert(4);
    let o = ImportOptions { mapping: m, ..Default::default() };
    let RowOutcome::New { product, .. } = &plan(&c, &t, &o).outcomes[0] else { panic!() };
    assert_eq!(product.data.get("power_kw").map(String::as_str), Some("0,75"));
    assert_eq!(product.data.get("drive"), None);
}
