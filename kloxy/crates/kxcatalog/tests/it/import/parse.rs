//! Reading product lists: numbers, text encodings, delimited tables, column detection.

use kxcatalog::import::*;

pub const LIST: &str = "Hersteller;Typ;Aggregat;Artikelnummer;Preis (CHF);Lieferant;Antrieb;Leistung (kW);ETIM\r\n\
Grundfos;Magna3 32-80;PU;98050;1'250.50;Sanitas;FU;0,25;EC000469\r\n\
Wilo;Yonos Para 25/6;PU;4215512;\"389,00\";Hälg;direkt;0,05;\r\n\
Belimo;LF24-SR;KL;;212.–;Belimo AG;;;\r\n";

#[test]
fn numbers_in_swiss_german_and_english_forms() {
    for (s, v) in [
        ("1'250.50", 1250.5),
        ("1’250.50", 1250.5),
        ("1.250,50", 1250.5),
        ("1,250.50", 1250.5),
        ("12,5", 12.5),
        ("CHF 389.–", 389.0),
        ("212.-", 212.0),
        ("1 250,00", 1250.0),
        ("1.234.567", 1234567.0),
        ("-3,5", -3.5),
        ("7", 7.0),
        ("CHF .50", 0.5),
        ("Fr. 1'020.50", 1020.50),
        ("45,-", 45.0),
        (",25", 0.25),
        ("1.25e-2", 0.0125),
        ("−3,5", -3.5),
    ] {
        assert_eq!(parse_number(s), Some(v), "{s:?}");
    }
    for s in ["", "auf Anfrage", "–", ".", "12,3,4", "10 CHF / 2", "1e999", "12..3", "2.4.6", &"9".repeat(400)] {
        assert_eq!(parse_number(s), None, "{s:?}");
    }
}

#[test]
fn text_in_the_encodings_excel_writes() {
    let s = "Hälg;Größe";
    assert_eq!(decode_text(s.as_bytes()), s);
    let mut bom = vec![0xEF, 0xBB, 0xBF];
    bom.extend(s.as_bytes());
    assert_eq!(decode_text(&bom), s);
    // Windows-1252: ä = E4, ö = F6, € = 80
    assert_eq!(decode_text(&[0x48, 0xE4, 0x6C, 0x67, 0x80]), "Hälg€");
    // UTF-16 LE with BOM
    let u16le: Vec<u8> = [0xFF, 0xFE].into_iter().chain(s.encode_utf16().flat_map(|c| c.to_le_bytes())).collect();
    assert_eq!(decode_text(&u16le), s);
    let u16be: Vec<u8> = [0xFE, 0xFF].into_iter().chain(s.encode_utf16().flat_map(|c| c.to_be_bytes())).collect();
    assert_eq!(decode_text(&u16be), s);
}

#[test]
fn tables_with_any_delimiter_quotes_and_line_breaks() {
    let semi = parse_table("a;b;c\r\n1;\"x;y\";3\r\n\r\n4;5;6");
    assert_eq!(semi.headers, vec!["a", "b", "c"]);
    assert_eq!(semi.rows, vec![vec!["1", "x;y", "3"], vec!["4", "5", "6"]]);
    let tab = parse_table("\u{feff}a\tb\n1\t2,5\n");
    assert_eq!((tab.headers.clone(), tab.rows.clone()), (vec!["a".to_string(), "b".to_string()], vec![vec!["1".to_string(), "2,5".to_string()]]));
    let comma = parse_table("a,b\n\"he said \"\"hi\"\"\",\"two\nlines\"\n");
    assert_eq!(comma.rows, vec![vec!["he said \"hi\"", "two\nlines"]]);
    assert_eq!(parse_table(""), Table::default());
    assert_eq!(parse_table("only;headers").rows.len(), 0);
}

#[test]
fn columns_are_found_by_name() {
    let t = parse_table(LIST);
    let m = auto_mapping(&t.headers);
    let f = |i: usize| m.fields.get(&i).copied();
    assert_eq!(
        (f(0), f(1), f(2), f(3), f(4), f(5), f(8)),
        (Some(Field::Maker), Some(Field::Typ), Some(Field::AggregateCode), Some(Field::ArticleNo), Some(Field::Price), Some(Field::Supplier), Some(Field::Etim))
    );
    // parameter columns are not mapped (they are matched per aggregate type)
    assert_eq!((f(6), f(7)), (None, None));
    // the first column of a kind wins
    let m = auto_mapping(&["Preis".to_string(), "Preis netto".to_string()]);
    assert_eq!(m.fields.len(), 1);
    // wholesaler words for the price; a price unit is not a price
    for h in ["Bruttopreis CHF", "Listenpreis", "Netto", "VK-Preis"] {
        assert_eq!(auto_mapping(&[h.to_string()]).fields.get(&0), Some(&Field::Price), "{h}");
    }
    assert_eq!(auto_mapping(&["Preiseinheit".to_string()]).fields.get(&0), None);
}
