//! Tests des Datenkatalogs: Speichern, Suchen, Prüfen.

use crate::model::*;
use crate::store::{iso_from_unix, Author, Catalog, SaveError};
use crate::{seed, Severity};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mscatalog-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn who() -> Author {
    Author("A. Muster".into())
}

fn pump() -> AggregateType {
    seed::default_types().into_iter().find(|t| t.code == "PU").unwrap()
}

fn params(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
    kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[test]
fn seed_has_the_18_codes_and_checks_without_errors() {
    let types = seed::default_types();
    assert_eq!(types.len(), 18);
    let codes: Vec<&str> = types.iter().map(|t| t.code.as_str()).collect();
    for c in ["PU", "VE", "KL", "RV", "FU", "BK", "TF", "TW", "DD", "DW", "FS", "FI", "VR", "RW", "WZ", "HS", "RS", "LA"] {
        assert!(codes.contains(&c), "{c} fehlt");
    }
    assert!(types.iter().all(|t| t.meta.status == Status::Draft && valid_id(&t.meta.id)));
    let d = temp("seed");
    assert_eq!(Catalog::init_with_seed(&d, &who()).unwrap(), 18);
    let c = Catalog::open(&d);
    assert_eq!(c.types.len(), 18);
    assert!(c.problems.is_empty());
    let errors: Vec<_> = c.check().into_iter().filter(|i| i.severity == Severity::Error).collect();
    assert!(errors.is_empty(), "{errors:?}");
    // a second call does not write again
    assert_eq!(Catalog::init_with_seed(&d, &who()).unwrap(), 0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn save_raises_the_version_and_roundtrips() {
    let d = temp("roundtrip");
    let mut c = Catalog::open(&d);
    assert!(c.types.is_empty(), "missing folder = empty catalog");
    let v1 = c.save_type(pump(), None, &who(), "neu").unwrap();
    assert_eq!(v1, 1);
    let mut t = c.aggregate_type("aggr.pu").unwrap().clone();
    assert_eq!(t.meta.changed_by, "A. Muster");
    assert!(t.meta.changed_at.ends_with('Z') && t.meta.changed_at.len() == 20);
    t.name = "Umwälzpumpe".into();
    assert_eq!(c.save_type(t, Some(1), &who(), "umbenannt").unwrap(), 2);
    let again = Catalog::open(&d);
    assert_eq!(again.aggregate_type("aggr.pu").unwrap().name, "Umwälzpumpe");
    assert_eq!(again.aggregate_type("aggr.pu").unwrap().meta.version, 2);
    assert_eq!(again.aggregate_type("aggr.pu"), c.aggregate_type("aggr.pu"));
    assert!(!d.join("aggregattypen").join("aggr.pu.json.tmp~").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_second_editor_with_an_old_version_is_refused() {
    let d = temp("conflict");
    let mut a = Catalog::open(&d);
    a.save_type(pump(), None, &who(), "neu").unwrap();
    let mut b = Catalog::open(&d);
    // a saves version 2, b still works on version 1
    let mut ta = a.aggregate_type("aggr.pu").unwrap().clone();
    ta.note = "von a".into();
    a.save_type(ta, Some(1), &who(), "a").unwrap();
    let mut tb = b.aggregate_type("aggr.pu").unwrap().clone();
    tb.note = "von b".into();
    assert_eq!(b.save_type(tb, Some(1), &Author("B".into()), "b"), Err(SaveError::Conflict { on_disk: 2, expected: Some(1) }));
    // nothing was overwritten
    assert_eq!(Catalog::open(&d).aggregate_type("aggr.pu").unwrap().note, "von a");
    // a "new" entry with an existing id is a conflict too
    assert_eq!(b.save_type(pump(), None, &who(), "doppelt"), Err(SaveError::Conflict { on_disk: 2, expected: None }));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn ids_cannot_leave_the_folder() {
    let outer = temp("ids");
    let d = outer.join("Katalog");
    let mut c = Catalog::open(&d);
    for bad in ["", "../x", "a/b", "A", ".versteckt", "mit leerzeichen"] {
        let mut t = pump();
        t.meta.id = bad.into();
        assert_eq!(c.save_type(t, None, &who(), ""), Err(SaveError::BadId(bad.into())), "{bad:?}");
    }
    // nothing was written, neither inside nor next to the catalog
    assert!(!d.exists());
    assert_eq!(std::fs::read_dir(&outer).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&outer);
}

#[test]
fn deprecating_keeps_the_entry_and_the_log_tells_what_changed() {
    let d = temp("log");
    let mut c = Catalog::open(&d);
    c.save_type(pump(), None, &who(), "neu").unwrap();
    let mut n = pump();
    n.meta.id = "aggr.pu2".into();
    c.save_type(n, None, &who(), "Nachfolger").unwrap();
    c.set_type_status("aggr.pu", Status::Released, None, &who()).unwrap();
    c.set_type_status("aggr.pu", Status::Deprecated, Some("aggr.pu2".into()), &who()).unwrap();
    let t = c.aggregate_type("aggr.pu").unwrap();
    assert_eq!((t.meta.version, t.meta.status, t.meta.successor.as_deref()), (3, Status::Deprecated, Some("aggr.pu2")));
    assert!(d.join("aggregattypen").join("aggr.pu.json").exists(), "never deleted");
    // what a project that last saw version 1 has to be told
    let ch = c.changes("aggr.pu", 1);
    assert_eq!(ch.iter().map(|x| (x.from, x.to)).collect::<Vec<_>>(), vec![(1, 2), (2, 3)]);
    assert_eq!(ch[1].note, "Status: abgekündigt");
    assert!(c.changes("aggr.pu", 3).is_empty());
    assert!(c.changes("aggr.pu2", 0).len() == 1);
    // the check accepts the successor
    assert!(!c.check().iter().any(|i| i.id == "aggr.pu" && i.severity == Severity::Error));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn broken_and_misnamed_files_are_reported_not_fatal() {
    let d = temp("broken");
    let mut c = Catalog::open(&d);
    c.save_type(pump(), None, &who(), "").unwrap();
    let dir = d.join("aggregattypen");
    std::fs::write(dir.join("kaputt.json"), "{ kein json").unwrap();
    std::fs::copy(dir.join("aggr.pu.json"), dir.join("andere.json")).unwrap();
    let c = Catalog::open(&d);
    assert_eq!(c.types.len(), 1);
    assert_eq!(c.problems.len(), 2, "{:?}", c.problems);
    assert!(c.check().iter().filter(|i| i.severity == Severity::Error && i.id.is_empty()).count() == 2);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn expected_points_follow_the_parameters_and_number_per_function() {
    let t = pump();
    let codes = |p: &BTreeMap<String, String>| t.expected_points(p).iter().map(|e| e.code.clone()).collect::<Vec<_>>();
    // default = direct start: no speed points
    assert_eq!(codes(&BTreeMap::new()), vec!["S01", "B01", "A01", "B02"]);
    // with frequency converter: Y01 and X01 join
    let fu = params(&[("drive", "fu")]);
    assert_eq!(codes(&fu), vec!["S01", "B01", "A01", "B02", "Y01", "X01"]);
    let pt = t.expected_points(&fu);
    assert_eq!((pt[4].template.channel, pt[4].template.required), (Channel::Ao, true));
    assert_eq!(t.param_value("drive", &BTreeMap::new()), "direkt");
    assert_eq!(t.param_value("power_kw", &BTreeMap::new()), "");
}

#[test]
fn damper_points_depend_on_the_control_type() {
    let kl = seed::default_types().into_iter().find(|t| t.code == "KL").unwrap();
    let text = |c: &str| kl.expected_points(&params(&[("control", c)])).iter().map(|e| format!("{} {}", e.code, e.template.text)).collect::<Vec<_>>();
    assert_eq!(text("auf-zu"), vec!["S01 Auf/Zu", "B01 Endlage Auf", "B02 Endlage Zu"]);
    assert_eq!(text("3-punkt"), vec!["S01 Auf", "S02 Zu", "B01 Endlage Auf", "B02 Endlage Zu"]);
    assert_eq!(text("stetig"), vec!["Y01 Stellung Soll", "B01 Endlage Auf", "B02 Endlage Zu", "X01 Stellung Ist"]);
}

#[test]
fn check_finds_what_cannot_work() {
    let d = temp("check");
    let mut c = Catalog::open(&d);
    let mut t = pump();
    t.meta.id = "aggr.bad".into();
    t.code = "pu1".into();
    t.params.push(ParamDef { key: "drive".into(), label: "doppelt".into(), unit: String::new(), default: None, choices: vec![] });
    t.datapoints.push(DatapointTemplate { function: Function::Y, channel: Channel::Di, text: "falscher Kanal".into(), required: false, when: None });
    t.datapoints.push(DatapointTemplate {
        function: Function::X,
        channel: Channel::Ai,
        text: "ohne Parameter".into(),
        required: false,
        when: Some(Condition { param: "gibtsnicht".into(), equals: vec!["x".into()] }),
    });
    t.datapoints.push(DatapointTemplate {
        function: Function::X,
        channel: Channel::Ai,
        text: "falsche Auswahl".into(),
        required: false,
        when: Some(Condition { param: "drive".into(), equals: vec!["turbo".into()] }),
    });
    t.meta.successor = Some("gibts.nicht".into());
    c.save_type(t, None, &who(), "").unwrap();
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
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn offered_types_and_type_for_code() {
    let d = temp("offered");
    let mut c = Catalog::open(&d);
    c.save_type(pump(), None, &who(), "").unwrap();
    let mut b = pump();
    b.meta.id = "aggr.pu-neu".into();
    c.save_type(b, None, &who(), "").unwrap();
    // nothing released: the drafts are offered
    assert_eq!(c.offered_types().len(), 2);
    c.set_type_status("aggr.pu-neu", Status::Released, None, &who()).unwrap();
    // released wins, for the offer and for the code lookup
    assert_eq!(c.offered_types().iter().map(|t| t.meta.id.as_str()).collect::<Vec<_>>(), vec!["aggr.pu-neu"]);
    assert_eq!(c.type_for_code("PU").unwrap().meta.id, "aggr.pu-neu");
    c.set_type_status("aggr.pu-neu", Status::Deprecated, None, &who()).unwrap();
    assert_eq!(c.type_for_code("PU").unwrap().meta.id, "aggr.pu", "draft before deprecated");
    assert!(c.type_for_code("ZZ").is_none());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn iso_time_is_correct() {
    assert_eq!(iso_from_unix(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso_from_unix(951_782_400), "2000-02-29T00:00:00Z");
    assert_eq!(iso_from_unix(1_794_000_000 + 3_661), iso_from_unix(1_794_003_661));
    assert_eq!(iso_from_unix(1_700_000_000), "2023-11-14T22:13:20Z");
}

#[test]
fn old_files_without_optional_fields_still_load() {
    let d = temp("old");
    let dir = d.join("aggregattypen");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("aggr.xx.json"), r#"{"id":"aggr.xx","code":"XX","name":"Test"}"#).unwrap();
    let c = Catalog::open(&d);
    let t = c.aggregate_type("aggr.xx").unwrap();
    assert_eq!((t.meta.version, t.meta.status), (1, Status::Draft));
    assert!(t.datapoints.is_empty() && t.params.is_empty() && t.symbol.is_none());
    let _ = std::fs::remove_dir_all(&d);
}

// ---- import of product lists -------------------------------------------------

mod import_tests {
    use super::*;
    use crate::import::*;

    fn cat(name: &str) -> (PathBuf, Catalog) {
        let d = temp(name);
        Catalog::init_with_seed(&d, &who()).unwrap();
        (d.clone(), Catalog::open(&d))
    }

    const LIST: &str = "Hersteller;Typ;Aggregat;Artikelnummer;Preis (CHF);Lieferant;Antrieb;Leistung (kW);ETIM\r\n\
Grundfos;Magna3 32-80;PU;98050;1'250.50;Sanitas;FU;0,25;EC000469\r\n\
Wilo;Yonos Para 25/6;PU;4215512;\"389,00\";Hälg;direkt;0,05;\r\n\
Belimo;LF24-SR;KL;;212.–;Belimo AG;;;\r\n";

    fn opts(t: &Table) -> ImportOptions {
        ImportOptions { mapping: auto_mapping(&t.headers), ..Default::default() }
    }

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
        ] {
            assert_eq!(parse_number(s), Some(v), "{s:?}");
        }
        for s in ["", "auf Anfrage", "–", "."] {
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

    #[test]
    fn a_plan_says_what_would_happen_and_writes_nothing() {
        let (d, c) = cat("plan");
        let t = parse_table(LIST);
        let p = plan(&c, &t, &opts(&t));
        assert_eq!(p.counts(), (3, 0, 0, 0), "{:#?}", p.outcomes);
        assert!(c.products.is_empty() && !d.join("produkte").exists(), "planning does not write");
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
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn importing_twice_changes_nothing_and_a_new_price_updates_only_the_price() {
        let (d, mut c) = cat("twice");
        let t = parse_table(LIST);
        let plan0 = plan(&c, &t, &opts(&t));
        let done = apply(&mut c, &plan0, &who(), "liste.csv");
        assert_eq!((done.added, done.updated, done.failed.len()), (3, 0, 0));
        assert!(c.check().iter().all(|i| !(i.id.starts_with("prod.") && i.severity == Severity::Error)), "{:?}", c.check());
        // same list again
        let again = plan(&c, &t, &opts(&t));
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
        let again = Catalog::open(&d);
        assert_eq!(again.product("prod.grundfos-magna3-32-80").unwrap().meta.version, 2);
        // the log tells where it came from and what changed
        let l = again.changes("prod.grundfos-magna3-32-80", 1);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].note, "Import preise.csv: Preis");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bad_rows_are_skipped_with_a_reason_and_do_not_stop_the_others() {
        let (d, c) = cat("skip");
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
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn two_makers_types_with_the_same_slug_do_not_overwrite_each_other() {
        let (d, mut c) = cat("slug");
        let t = parse_table("Hersteller;Typ;Aggregat\nAB;X 1;PU\n");
        let plan0 = plan(&c, &t, &opts(&t));
        apply(&mut c, &plan0, &who(), "a.csv");
        // "AB" + "X-1" gives the same id as "AB" + "X 1"
        let t = parse_table("Hersteller;Typ;Aggregat\nAB;X-1;PU\n");
        let p = plan(&c, &t, &opts(&t));
        assert!(matches!(&p.outcomes[0], RowOutcome::Skipped { reason, .. } if reason.contains("gehört schon zu")), "{:?}", p.outcomes);
        assert_eq!(product_id("Müller & Söhne", "Typ ß/2"), "prod.mueller-soehne-typ-ss-2");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_product_that_somebody_else_saved_meanwhile_is_reported_not_overwritten() {
        let (d, mut c) = cat("race");
        let t = parse_table("Hersteller;Typ;Aggregat;Preis\nAB;X 1;PU;10\n");
        let plan0 = plan(&c, &t, &opts(&t));
        apply(&mut c, &plan0, &who(), "a.csv");
        let t2 = parse_table("Hersteller;Typ;Aggregat;Preis\nAB;X 1;PU;20\n");
        let p = plan(&c, &t2, &opts(&t2));
        // another person saves the product before this import is applied
        let mut other = Catalog::open(&d);
        let mut prod = other.product("prod.ab-x-1").unwrap().clone();
        prod.supplier = "von anderer Person".into();
        other.save_product(prod, Some(1), &Author("B".into()), "").unwrap();
        let done = apply(&mut c, &p, &who(), "b.csv");
        assert_eq!((done.added, done.updated, done.failed.len()), (0, 0, 1));
        assert!(done.failed[0].1.contains("inzwischen geändert"));
        let now = Catalog::open(&d);
        assert_eq!((now.product("prod.ab-x-1").unwrap().price, now.product("prod.ab-x-1").unwrap().supplier.as_str()), (Some(10.0), "von anderer Person"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_excel_workbook_is_read_with_shared_and_inline_strings_numbers_and_gaps() {
        // row 1 title, row 2 empty (not stored), row 3 header, row 4 data with a skipped column C
        let data = r#"<row r="1"><c r="A1" t="s"><v>0</v></c></row>
<row r="3"><c r="A3" t="s"><v>1</v></c><c r="B3" t="s"><v>2</v></c><c r="D3" t="inlineStr"><is><t>Preis</t></is></c></row>
<row r="4"><c r="A4" t="s"><v>3</v></c><c r="B4" t="str"><v>Magna3 32-80</v></c><c r="D4"><v>1250.5000000000002</v></c><c r="E4" t="b"><v>1</v></c><c r="F4"><v>4</v></c></row>"#;
        let bytes = crate::xlsx::testzip::workbook(data, &["Preisliste 2026", "Hersteller", "Typ", "Grundfos &amp; Co"]);
        let sheets = read_sheets("liste.xlsx", &bytes).unwrap();
        assert_eq!(sheets.len(), 1);
        assert_eq!(sheets[0].name, "Preise");
        let r = &sheets[0].rows;
        assert_eq!(r.len(), 4);
        assert_eq!(r[0], vec!["Preisliste 2026"]);
        assert!(r[1].is_empty());
        assert_eq!(r[2], vec!["Hersteller", "Typ", "", "Preis"]);
        assert_eq!(r[3], vec!["Grundfos & Co", "Magna3 32-80", "", "1250.5", "WAHR", "4"]);
        // the header is found below the title line
        assert_eq!(guess_header(r), 2);
        let t = Table::from_rows(r.clone(), 2);
        assert_eq!((t.headers.len(), t.rows.len(), t.line(0)), (4, 1, 4));
        // zu viele Zeilen (auch eine einzelne weit unten) und zu breite Teile werden abgelehnt, nicht abgeschnitten
        let far = crate::xlsx::testzip::workbook(r#"<row r="1"><c r="A1"><v>1</v></c></row><row r="300000"><c r="A300000"><v>1</v></c></row>"#, &[]);
        assert!(read_sheets("x.xlsx", &far).unwrap_err().contains("Zeilen"));
        let many: String = (1..=crate::xlsx::MAX_ROWS + 1).map(|i| format!(r#"<row><c><v>{i}</v></c></row>"#)).collect();
        assert!(read_sheets("x.xlsx", &crate::xlsx::testzip::workbook(&many, &[])).unwrap_err().contains("Zeilen"));
        let wide = crate::xlsx::testzip::workbook(r#"<row r="1"><c r="A1"><v>1</v></c><c r="XFE1"><v>2</v></c></row>"#, &[]);
        assert_eq!(read_sheets("x.xlsx", &wide).unwrap()[0].rows[0], vec!["1"]);
        // not a workbook, old format
        assert!(read_sheets("x.xlsx", b"nonsense").is_err());
        assert!(read_sheets("x.xls", b"").unwrap_err().contains(".xlsx"));
        // CSV: one sheet named after the file, all rows kept for the header choice
        let csv = read_sheets(
            "Preise Wilo.csv",
            "Liste

Hersteller;Typ
Wilo;Stratos
"
            .as_bytes(),
        )
        .unwrap();
        assert_eq!((csv[0].name.as_str(), csv[0].rows.len(), guess_header(&csv[0].rows)), ("Preise Wilo", 4, 2));
    }

    #[test]
    fn a_column_chosen_for_a_parameter_fills_it_and_a_skipped_one_does_not() {
        let (d, c) = cat("params");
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
        let _ = std::fs::remove_dir_all(&d);
    }
}
mod search_and_cache_tests {
    use super::*;
    use crate::search::{fold, HitKind, SearchOptions};

    fn product(maker: &str, typ: &str, ty: &str, art: &str, price: Option<f64>) -> Product {
        Product {
            meta: Meta::new(&crate::import::product_id(maker, typ)),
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

    fn filled(name: &str) -> (PathBuf, Catalog) {
        let d = temp(name);
        Catalog::init_with_seed(&d, &who()).unwrap();
        let mut c = Catalog::open(&d);
        c.save_product(product("Grundfos", "Magna3 32-100", "aggr.pu", "99221", Some(1250.5)), None, &who(), "t").unwrap();
        c.save_product(product("Wilo", "Stratos 40/1-8", "aggr.pu", "2090", Some(980.0)), None, &who(), "t").unwrap();
        c.save_product(product("Belimo", "LM24A", "aggr.kl", "LM24A", None), None, &who(), "t").unwrap();
        (d, c)
    }

    #[test]
    fn folding_ignores_case_and_umlauts() {
        assert_eq!(fold("Brühl Größe ÄÖÜ"), "bruhl grosse aou");
    }

    #[test]
    fn all_words_must_match_in_any_order() {
        let (d, c) = filled("search1");
        let o = SearchOptions::default();
        let ids = |q: &str| c.search(q, &o).into_iter().map(|h| h.id).collect::<Vec<_>>();
        let g = crate::import::product_id("Grundfos", "Magna3 32-100");
        assert_eq!(ids("grundfos magna"), std::slice::from_ref(&g));
        assert_eq!(ids("magna grundfos"), std::slice::from_ref(&g));
        assert!(ids("grundfos lm24a").is_empty());
        assert_eq!(ids("99221"), [g]);
        // start of a word is enough; a part in the middle of a word too (lower rank)
        assert!(ids("pump").contains(&"aggr.pu".to_string()));
        assert!(ids("umpe").contains(&"aggr.pu".to_string()));
        assert!(ids("zzz").is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_aks_code_finds_the_type_first_then_its_products() {
        let (d, c) = filled("search2");
        let hits = c.search("pu", &SearchOptions::default());
        assert_eq!(hits[0].kind, HitKind::Type);
        assert_eq!(hits[0].id, "aggr.pu");
        let products: Vec<String> = hits.iter().filter(|h| h.kind == HitKind::Product).map(|h| h.id.clone()).collect();
        assert_eq!(products.len(), 2, "{products:?}");
        assert!(products.contains(&crate::import::product_id("Grundfos", "Magna3 32-100")));
        assert!(products.contains(&crate::import::product_id("Wilo", "Stratos 40/1-8")));
        // restricted to one code
        let only = c.search("", &SearchOptions { code: Some("KL".into()), ..Default::default() });
        assert!(only.iter().all(|h| h.title.starts_with("KL") || h.title.starts_with("Belimo")), "{only:?}");
        assert!(only.iter().any(|h| h.id == "prod.belimo-lm24a"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn deprecated_entries_only_on_request_and_released_come_first() {
        let (d, mut c) = filled("search3");
        let id = crate::import::product_id("Wilo", "Stratos 40/1-8");
        let v = c.product(&id).map(|p| p.meta.version);
        let mut p = c.product(&id).unwrap().clone();
        p.meta.status = Status::Deprecated;
        c.save_product(p, v, &who(), "abgekündigt").unwrap();
        assert!(c.search("wilo", &SearchOptions::default()).is_empty());
        assert_eq!(c.search("wilo", &SearchOptions { include_deprecated: true, ..Default::default() }).len(), 1);
        // limit
        assert_eq!(c.search("", &SearchOptions { limit: Some(5), ..Default::default() }).len(), 5);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn open_cached_keeps_a_copy_and_serves_it_read_only_when_the_folder_is_gone() {
        let (d, _c) = filled("cache1");
        let cache = temp("cache1-local");
        let live = Catalog::open_cached(&d, &cache);
        assert!(live.offline_since().is_none());
        assert_eq!(live.products.len(), 3);
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 1, "one copy file");

        // drive disconnected
        std::fs::remove_dir_all(&d).unwrap();
        let mut off = Catalog::open_cached(&d, &cache);
        assert!(off.offline_since().is_some());
        assert_eq!(off.products.len(), 3);
        assert_eq!(off.types.len(), 18);
        assert!(!off.search("grundfos", &SearchOptions::default()).is_empty(), "search works offline");
        // read-only: refused, nothing written
        let t = off.types[0].clone();
        let v = t.meta.version;
        match off.save_type(t, Some(v), &who(), "x") {
            Err(SaveError::Io(m)) => assert!(m.contains("nicht erreichbar"), "{m}"),
            other => panic!("{other:?}"),
        }
        assert!(!d.exists(), "offline save must not create the folder");

        // drive is back: reload goes live again
        std::fs::create_dir_all(&d).unwrap();
        Catalog::init_with_seed(&d, &who()).unwrap();
        off.reload();
        assert!(off.offline_since().is_none());
        assert_eq!(off.products.len(), 0);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn an_empty_mounted_folder_does_not_wipe_the_copy_and_a_fresh_start_stays_empty() {
        let (d, _c) = filled("cache2");
        let cache = temp("cache2-local");
        let _ = Catalog::open_cached(&d, &cache);
        // wrong / empty mount
        let empty = temp("cache2-empty");
        // same path hash needed: emulate by emptying the real folder
        std::fs::remove_dir_all(&d).unwrap();
        std::fs::create_dir_all(&d).unwrap();
        let c = Catalog::open_cached(&d, &cache);
        assert!(c.types.is_empty() && c.offline_since().is_none());
        std::fs::remove_dir_all(&d).unwrap();
        let off = Catalog::open_cached(&d, &cache);
        assert_eq!(off.types.len(), 18, "the earlier copy survived the empty mount");
        // never seen folder, no copy: simply empty
        let fresh = Catalog::open_cached(&empty.join("nie-da"), &cache);
        assert!(fresh.types.is_empty() && fresh.offline_since().is_none());
        let _ = std::fs::remove_dir_all(&empty);
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn the_copy_is_not_rewritten_when_nothing_changed() {
        let (d, _c) = filled("cache3");
        let cache = temp("cache3-local");
        let _ = Catalog::open_cached(&d, &cache);
        let f = std::fs::read_dir(&cache).unwrap().next().unwrap().unwrap().path();
        let first = std::fs::read_to_string(&f).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let _ = Catalog::open_cached(&d, &cache);
        assert_eq!(first, std::fs::read_to_string(&f).unwrap(), "saved_at must stay");
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&cache);
    }
}

mod editor_tests {
    use super::*;

    #[test]
    fn a_type_being_edited_is_checked_before_it_is_saved() {
        let d = temp("edit_check");
        Catalog::init_with_seed(&d, &who()).unwrap();
        let c = Catalog::open(&d);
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
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn new_type_ids_are_free_and_readable() {
        let d = temp("suggest");
        Catalog::init_with_seed(&d, &who()).unwrap();
        let c = Catalog::open(&d);
        assert_eq!(c.suggest_type_id("XY", "Neu"), "aggr.xy");
        assert_eq!(c.suggest_type_id("PU", "Pumpe mit FU"), "aggr.pu-pumpe-mit-fu");
        assert_eq!(c.suggest_type_id("PU", ""), "aggr.pu-2");
        assert!(valid_id(&c.suggest_type_id("PU", "Umwälzpumpe")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_product_being_edited_is_checked_too() {
        let d = temp("edit_prod");
        Catalog::init_with_seed(&d, &who()).unwrap();
        let c = Catalog::open(&d);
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
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn connection_round_trips_and_is_checked() {
        let d = temp("conn");
        Catalog::init_with_seed(&d, &who()).unwrap();
        let cat = Catalog::open(&d);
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
        let c = Connection {
            signal: "Pt1000".into(),
            supply: String::new(),
            va: None,
            range: "-50…150 °C".into(),
            symbol: "ETR016".into(),
            terminals: Connection::parse_terminals("1:Messung, 2:Messung"),
        };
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
}

/// S6: the catalog is the article master (electrical articles without maker or aggregate type, price date, BMEcat out).
mod article_master_tests {
    use super::*;
    use crate::import::*;

    fn cat(name: &str) -> (PathBuf, Catalog) {
        let d = std::env::temp_dir().join(format!("mscatalog-art-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Catalog::init_with_seed(&d, &who()).unwrap();
        let c = Catalog::open(&d);
        (d, c)
    }

    #[test]
    fn a_company_price_list_brings_electrical_articles_and_a_row_without_maker_finds_its_product() {
        let (d, mut c) = cat("elektro");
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
        let _ = std::fs::remove_dir_all(&d);
    }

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
        let xml = crate::bmecat_write::write(&[&p, &q], "Firma");
        let back = crate::etim::parse_bmecat(&xml).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!((back[0].pid.as_str(), back[0].maker.as_str(), back[0].typ.as_str(), back[0].name.as_str()), ("BPZ:QAE2120", "Siemens & Co", "QAE2120", "Fühler <Pt1000>"));
        assert_eq!((back[0].class.as_str(), back[0].features.len(), back[0].price), ("EC001234", 1, Some(212.5)));
        assert_eq!((back[1].pid.as_str(), back[1].maker.as_str()), ("LC1D09", "Firma"));
    }
}
