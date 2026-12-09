//! The catalog as article master: electrical articles without maker or aggregate type, price date.

use crate::common::{seeded, who};
use kxcatalog::import::*;
use kxcatalog::Severity;

#[test]
fn a_company_price_list_brings_electrical_articles_and_a_row_without_maker_finds_its_product() {
    let (_t, mut c) = seeded("elektro");
    // the old company list: no maker, no aggregate type; a cell with a line break, a quote inside
    let t = parse_table(
        "Typ;Preis;Lieferant;ETIM;Bezeichnung;Hersteller;Bemerkung\nGV2P05;12,50;Elektro AG;EC000042;\"Motorschutz\nschalter\";;\nLC1D09;30;;;\"Schütz \"\"9 A\"\"\";Schneider;nur Lager\n",
    );
    let o = ImportOptions { mapping: auto_mapping(&t.headers), price_date: Some("2026-12-01".into()), ..Default::default() };
    let p = plan(&c, &t, &o);
    assert_eq!(p.counts(), (2, 0, 0, 0), "{:?}", p.outcomes);
    let r = apply(&mut c, &p, &who(), "liste.csv");
    assert_eq!((r.added, r.failed.len()), (2, 0));
    let gv = c.product("prod.gv2p05").expect("ohne Hersteller: Kennung aus dem Typ");
    assert_eq!((gv.aggregate_type.as_str(), gv.price, gv.price_date.as_str(), gv.name.as_str()), ("", Some(12.5), "2026-12-01", "Motorschutz\nschalter"));
    let lc = c.product("prod.schneider-lc1d09").unwrap();
    assert_eq!((lc.name.as_str(), lc.note.as_str()), ("Schütz \"9 A\"", "nur Lager"));
    assert!(c.check_product(gv).iter().all(|i| i.severity != Severity::Error), "ein Elektroartikel ist gültig");
    // a supplier's list with maker: the product without maker gets it, no second product
    let t = parse_table("Hersteller;Artikel;Preis netto\nSchneider;GV2P05;13.00\n;LC1D09;30\n");
    let o = ImportOptions { mapping: auto_mapping(&t.headers), price_date: Some("2027-01-01".into()), ..Default::default() };
    let p = plan(&c, &t, &o);
    assert_eq!(p.counts(), (0, 1, 1, 0), "{:?}", p.outcomes);
    apply(&mut c, &p, &who(), "lieferant.csv");
    let gv = c.product("prod.gv2p05").unwrap();
    assert_eq!((gv.maker.as_str(), gv.price, gv.price_date.as_str()), ("Schneider", Some(13.0), "2027-01-01"));
    assert_eq!(c.products.iter().filter(|p| p.typ == "GV2P05").count(), 1);
    assert_eq!(c.product("prod.schneider-lc1d09").unwrap().price_date, "2026-12-01", "unveränderter Preis behält seinen Stand");
}
