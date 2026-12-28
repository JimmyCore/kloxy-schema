//! The article master: taking over the old company list once.

use kxdocs::articles::{article_table, migrate_company_list, ArtPaths, MIGRATED};

fn paths(t: &kxtest::Temp) -> ArtPaths {
    ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() }
}

#[test]
fn an_unreadable_company_list_is_never_taken_over_and_stays_as_it_is() {
    let t = kxtest::Temp::new("kxdocs-art-guard");
    let src = paths(&t);
    let file = t.join(kxsdk::api::files::former::PRICE_LIST);
    // the list is broken (no type column): nothing taken over, nothing marked, the table says so
    let broken = "Name;Wert\r\nx;1\r\n";
    std::fs::write(&file, broken).unwrap();
    let err = migrate_company_list(&src).unwrap_err();
    assert!(err.contains("nicht lesbar"), "{err}");
    let table = article_table(&src);
    assert!(table.error.as_deref().unwrap_or("").contains("Typ"), "{:?}", table.error);
    assert!(!t.join("Katalog").join(MIGRATED).exists());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), broken, "the file is unchanged");
    // repaired: taken over once, never again
    std::fs::write(&file, "Typ;Preis\r\nZ1;5\r\n").unwrap();
    assert!(migrate_company_list(&src).unwrap().unwrap().contains("1 neu"));
    assert!(migrate_company_list(&src).unwrap().is_none());
    assert!(file.is_file(), "the file stays as a backup");
}

/// Catalog with two articles in a temp folder, no EWF article data.
fn catalog(t: &kxtest::Temp) -> ArtPaths {
    use kxdocs::articles::{article_add, article_set, ArtField, ArtOrigin};
    let src = paths(t);
    let a = article_add(&src, "Siemens", "3RV2011-1AA10").unwrap();
    article_set(&src, ArtOrigin::Katalog, &a.id, 0, ArtField::Group, "QMS3L").unwrap();
    article_set(&src, ArtOrigin::Katalog, &a.id, 0, ArtField::Name, "Motorschutzschalter").unwrap();
    let b = article_add(&src, "Grundfos", "MAGNA3 25-80").unwrap();
    article_set(&src, ArtOrigin::Katalog, &b.id, 0, ArtField::Group, "M3L").unwrap();
    src
}

#[test]
fn the_search_ranks_by_type_and_finds_products_and_their_group() {
    use kxdocs::articles::{best_matches, find_product, symbol_and_group, type_candidates};
    let t = kxtest::Temp::new("kxdocs-art-search");
    let src = catalog(&t);
    let hits = best_matches("3rv", 0, &src);
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].cand.typ.as_str(), hits[0].cand.source), ("3RV2011-1AA10", "katalog"));
    assert!(best_matches("  ", 0, &src).is_empty());
    assert_eq!(type_candidates("", None, 10, &src).iter().map(|c| c.typ.as_str()).collect::<Vec<_>>(), ["3RV2011-1AA10", "MAGNA3 25-80"]);
    assert_eq!(type_candidates("", Some("m3l"), 10, &src).len(), 1, "only the group, any case");
    assert_eq!(find_product(&src, "magna3 25-80").map(|p| p.maker), Some("Grundfos".to_string()));
    assert!(find_product(&src, "nix").is_none());
    assert_eq!(symbol_and_group("MAGNA3 25-80", &src).unwrap(), (String::new(), "M3L".to_string()));
    assert!(symbol_and_group("nix", &src).unwrap_err().contains("weder"));
}

#[test]
fn a_type_is_set_on_a_device_of_the_schematic() {
    use kxdocs::articles::apply_type;
    use kxmodel::edit::{Book, Store};
    let t = kxtest::Temp::new("kxdocs-art-type");
    let src = catalog(&t);
    let p = kxtest::Projekt::mehrzweckhalle("kxdocs-art-type");
    let mut s = crate::dokumente::lists::twin_store(p.path());
    let page = 102;
    let model = |s: &kxkxp::store::Project| s.sheet_of(page).and_then(|id| Store::sheet(s, id)).expect("sheet 102");
    let d = model(&s).devices.iter().find(|d| d.placement.is_some()).cloned().expect("a device on sheet 102");
    let sym = d.placement.unwrap();
    let typ = |s: &kxkxp::store::Project| model(s).placement(sym).map(|d| d.article.clone()).unwrap_or_default();
    assert_eq!(apply_type(&mut s, page, d.symbol, "XY-1", &src).as_deref(), Ok("Artikeltyp XY-1 gesetzt."));
    assert_eq!(typ(&s), "XY-1");
    assert_eq!(apply_type(&mut s, page, d.symbol, "", &src).as_deref(), Ok("Artikeltyp entfernt."));
    assert_eq!(typ(&s), "");
}

#[test]
fn the_company_list_is_taken_over_once_with_line_breaks_quotes_and_windows_characters() {
    use kxdocs::articles::{price_map, ArtOrigin};
    let t = kxtest::Temp::new("kxdocs-art-takeover");
    let src = paths(&t);
    // as Excel saves it on Windows: Windows-1252 (€, "ä"), a cell with a line break, a protected `-K1`
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(b"Typ;Preis;Lieferant;ETIM;Bezeichnung;Hersteller;Bemerkung\r\n");
    bytes.extend_from_slice(b"GV2P05;12,50;Elektro AG;ec42;\"Motorschutz\r\nschalter\";Schneider;\r\n");
    bytes.extend_from_slice(b"'-K1;1'250.50;;;Sch\xfctz 9 A;;Preis in \x80\r\n");
    std::fs::write(t.join(kxsdk::api::files::former::PRICE_LIST), &bytes).unwrap();
    let table = article_table(&src);
    assert!(table.migrated.as_deref().unwrap_or("").contains("2 neu"), "{:?} {:?}", table.migrated, table.error);
    let item = |typ: &str| table.items.iter().find(|i| i.typ == typ).unwrap_or_else(|| panic!("{typ} missing")).clone();
    let gv = item("GV2P05");
    assert_eq!((gv.origin, gv.price, gv.etim.as_str(), gv.name.as_str()), (ArtOrigin::Katalog, Some(12.5), "EC000042", "Motorschutz\r\nschalter"));
    assert!(!gv.price_date.is_empty(), "the price carries the date of the list");
    let k1 = item("-K1");
    assert_eq!((k1.price, k1.name.as_str(), k1.note.as_str(), k1.aggregate.as_str()), (Some(1250.5), "Schütz 9 A", "Preis in €", ""));
    assert_eq!(k1.status, kxcatalog::Status::Released, "the list was in use");
    assert!(t.join("Katalog").join(MIGRATED).is_file());
    assert_eq!(std::fs::read(t.join(kxsdk::api::files::former::PRICE_LIST)).unwrap(), bytes, "the file stays as a backup");
    // a second time: nothing
    let again = article_table(&src);
    assert!(again.migrated.is_none());
    assert_eq!(again.items.iter().filter(|i| i.origin == ArtOrigin::Katalog).count(), 2);
    // the parts list reads price and supplier from the catalog
    assert_eq!(price_map(&src)["GV2P05"].supplier, "Elektro AG");
}

#[test]
fn long_article_names_with_a_shared_prefix_remain_distinct() {
    let t = kxtest::Temp::new("article-key");
    let src = paths(&t);
    let prefix = "Long".repeat(18);
    let a = kxdocs::articles::article_add(&src, "Maker", &format!("{prefix}A")).unwrap();
    let b = kxdocs::articles::article_add(&src, "Maker", &format!("{prefix}B")).unwrap();
    assert_ne!(a.id, b.id);
    assert!(kxcatalog::model::valid_id(&b.id));
}

#[test]
fn cells_are_changed_in_the_table_and_an_ewf_article_is_taken_over_on_change() {
    use kxdocs::articles::{article_add, article_set, price_map, ArtField, ArtOrigin};
    let t = kxtest::Temp::new("kxdocs-art-cells");
    let src = paths(&t);
    let it = article_add(&src, "Schneider", "LC1D09").unwrap();
    assert!(article_add(&src, "schneider", "lc1d09").is_err(), "exists already");
    assert!(article_add(&src, "", " ").is_err());
    let p = article_set(&src, ArtOrigin::Katalog, &it.id, it.version, ArtField::Price, "48,30").unwrap();
    assert_eq!(p.price, Some(48.3));
    assert_eq!(p.price_date.len(), 10, "new price, dated today");
    assert!(article_set(&src, ArtOrigin::Katalog, &it.id, it.version, ArtField::Note, "x").unwrap_err().contains("inzwischen"), "outdated version");
    assert!(article_set(&src, ArtOrigin::Katalog, &it.id, 0, ArtField::Price, "auf Anfrage").is_err());
    assert!(article_set(&src, ArtOrigin::Katalog, &it.id, 0, ArtField::Etim, "ECX").is_err());
    assert_eq!(article_set(&src, ArtOrigin::Katalog, &it.id, 0, ArtField::Etim, "ec 66").unwrap().etim, "EC000066");
    assert!(article_set(&src, ArtOrigin::Katalog, &it.id, 0, ArtField::Typ, "").is_err());
    let d = article_set(&src, ArtOrigin::Katalog, &it.id, 0, ArtField::Status, "abgekündigt").unwrap();
    assert_eq!(d.status, kxcatalog::Status::Deprecated);
    assert!(!price_map(&src).contains_key("LC1D09"), "deprecated does not count");
    // EWF article data: changing an article takes it over into the catalog
    let src = ArtPaths { articles: Some(kxtest::vendor("MacSchema_Data/Artikeldaten")), ..src };
    let table = article_table(&src);
    let ewf = table.items.iter().find(|i| i.origin == ArtOrigin::Artikeldaten).expect("article data in the table").clone();
    let p = article_set(&src, ArtOrigin::Artikeldaten, &ewf.id, 0, ArtField::ArticleNo, "4711").unwrap();
    assert_eq!((p.origin, p.typ.as_str(), p.article_no.as_str(), p.group.as_str()), (ArtOrigin::Katalog, ewf.typ.as_str(), "4711", ewf.group.as_str()));
    let table = article_table(&src);
    assert_eq!(table.items.iter().filter(|i| i.typ == ewf.typ).count(), 1, "the catalog overrides the article data");
}
