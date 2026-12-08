//! The article master: taking over the old company list once.

use kxdocs::articles::{article_table, migrate_company_list, ArtPaths, MIGRATED};

fn paths(t: &kxtest::Temp) -> ArtPaths {
    ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() }
}

#[test]
fn an_unreadable_company_list_is_never_taken_over_and_stays_as_it_is() {
    let t = kxtest::Temp::new("kxdocs-art-guard");
    let src = paths(&t);
    let file = t.join("schemagpt-preise.csv");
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
fn a_type_is_set_on_a_device_of_the_session() {
    use kxdocs::articles::apply_type;
    let t = kxtest::Temp::new("kxdocs-art-type");
    let src = catalog(&t);
    let p = kxtest::Projekt::mehrzweckhalle("kxdocs-art-type");
    let mut s = kxewf::session::Session::open(p.path()).unwrap();
    let page = 102;
    s.ensure_loaded(page).unwrap();
    let d = s.model(page).unwrap().devices.iter().find(|d| d.placement.is_some()).cloned().expect("a device on sheet 102");
    let sym = d.placement.unwrap();
    assert_eq!(apply_type(&mut s, page, sym, d.symbol, "XY-1", &src), "Artikeltyp XY-1 gesetzt.");
    assert_eq!(kxsdk::plant::article::typ_of(&s, page, sym), "XY-1");
    assert_eq!(apply_type(&mut s, page, sym, d.symbol, "", &src), "Artikeltyp entfernt.");
}
