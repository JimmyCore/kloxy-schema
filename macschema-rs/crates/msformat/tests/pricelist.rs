//! Preislisten-Zeilen: Prüfung von ETIM-Klassen und Preisangaben.

use msformat::pricelist::*;

fn row(typ: &str, price: &str, etim: &str) -> Row {
    Row { typ: typ.into(), price: price.into(), etim: etim.into(), ..Default::default() }
}

#[test]
fn etim_format() {
    assert_eq!(check_etim(""), None);
    assert_eq!(check_etim("EC000042"), None);
    assert!(check_etim("EC42").is_some());
    assert!(check_etim("EX000042").is_some());
    assert!(check_etim("EC00004a").is_some());
    assert_eq!(tidy_etim("ec 42"), "EC000042");
    assert_eq!(tidy_etim("42"), "EC000042");
    assert_eq!(tidy_etim("EC000066"), "EC000066");
    assert_eq!(tidy_etim("etwas anderes"), "etwasanderes");
}

#[test]
fn csv_round_trip_keeps_quotes_and_semicolons() {
    let rows = vec![
        Row {
            typ: "LC1D32P7".into(),
            price: "1'250.5".into(),
            supplier: "Muster; AG".into(),
            etim: "EC000066".into(),
            name: "Schütz \"AC-3\" 32 A".into(),
            maker: "Schneider".into(),
            note: String::new(),
        },
        row("A9F74210", "12,50", ""),
    ];
    let text = to_csv(&rows);
    assert!(text.starts_with('\u{feff}'));
    let back = parse(text.trim_start_matches('\u{feff}')).unwrap();
    assert_eq!(back.len(), 2);
    assert_eq!(back[0].supplier, "Muster; AG");
    assert_eq!(back[0].name, "Schütz \"AC-3\" 32 A");
    assert_eq!(back[0].price_value(), Some(1250.5));
    assert_eq!(back[1].price_value(), Some(12.5));
    // also readable with the BOM, as `decode` removes it
    assert_eq!(parse(&decode(text.as_bytes())).unwrap(), back);
}

#[test]
fn old_file_and_foreign_lists_read_by_column_name() {
    let old = "Typ;Preis;Lieferant;ETIM\r\nLC1D32P7;100.00;Muster AG;EC000066\r\n";
    let r = parse(old).unwrap();
    assert_eq!((r[0].typ.as_str(), r[0].supplier.as_str(), r[0].etim.as_str()), ("LC1D32P7", "Muster AG", "EC000066"));
    let foreign = "Artikelnummer\tNetto-Preis\tHersteller\n\nXY1\t12,50\tABB\n";
    let r = parse(foreign).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!((r[0].typ.as_str(), r[0].maker.as_str(), r[0].price_value()), ("XY1", "ABB", Some(12.5)));
    assert!(parse("Foo;Bar\n1;2\n").is_err());
    // latin-1 from Excel
    assert_eq!(decode(b"Sch\xfctz"), "Schütz");
}

#[test]
fn merge_never_deletes() {
    let mut rows = vec![Row { typ: "A".into(), price: "10".into(), supplier: "Alt AG".into(), etim: "EC000001".into(), ..Default::default() }];
    let new = vec![Row { typ: "A".into(), price: "12".into(), ..Default::default() }, row("B", "5", "")];
    let n = merge(&mut rows, new);
    assert_eq!(n, MergeCount { added: 1, updated: 1 });
    assert_eq!(rows[0].price, "12");
    assert_eq!(rows[0].supplier, "Alt AG");
    assert_eq!(rows[0].etim, "EC000001");
    assert_eq!(rows.len(), 2);
    // same again changes nothing
    let n = merge(&mut rows, vec![row("A", "12", "")]);
    assert_eq!(n, MergeCount { added: 0, updated: 0 });
}

#[test]
fn problems_found() {
    let rows = vec![row("A", "10", "EC000001"), row("A", "x", "EC1"), row("B", "-3", ""), row("", "", "bad")];
    let p = problems(&rows);
    let texts: Vec<&str> = p.iter().map(|x| x.1.as_str()).collect();
    assert!(texts.iter().any(|t| t.contains("mehrfach")));
    assert!(texts.iter().any(|t| t.contains("nicht lesbar")));
    assert!(texts.iter().any(|t| t.contains("negativer")));
    assert!(texts.iter().any(|t| t.contains("EC000042")));
    // empty type is ignored
    assert!(!p.iter().any(|x| x.0 == 3));
}

#[test]
fn map_is_by_type() {
    let m = to_map(&[Row { typ: " A ".into(), price: "9.5".into(), name: "N".into(), maker: "M".into(), ..Default::default() }]);
    let e = &m["A"];
    assert_eq!((e.price, e.name.as_str(), e.maker.as_str()), (Some(9.5), "N", "M"));
}
