//! Article master in the core: price lists (CSV, Excel, BMEcat) go through a reader with a remembered column
//! mapping and rows that can be unchecked, output as CSV, Excel and BMEcat, and the articles of the open project
//! (take over its types, place a device from an article, delete or deprecate, search). On the sample project
//! Mehrzweckhalle Nord; catalog and company folder are temp folders. The table itself is tested in kxdocs.

use kxcore::articles::ArtSources;
use kxcore::catalog_edit::{self as ce, ImportRequest};
use kxcore::Workspace;
use kxdocs::articles::{self, ArtField, ArtOrigin};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kxcore-stamm-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sources(dir: &Path) -> ArtSources {
    ArtSources { company_dir: Some(dir.to_path_buf()), catalog_dir: Some(dir.join("Katalog")), ..Default::default() }
}

/// Working copy of Mehrzweckhalle Nord, opened; hold the copy as `_p`.
fn demo(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("stamm-{tag}"));
    let w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, p)
}

fn item<'a>(t: &'a articles::ArticleTable, typ: &str) -> &'a articles::ArticleItem {
    t.items.iter().find(|i| i.typ == typ).unwrap_or_else(|| panic!("{typ} missing"))
}

#[test]
fn a_supplier_list_is_read_with_a_remembered_mapping_and_unchecked_rows_stay_out() {
    let dir = temp("lieferant");
    let src = sources(&dir);
    let cat = dir.join("Katalog");
    articles::article_add(&src.paths(), "Schneider", "GV2P05").unwrap();
    // titles the import does not know, and a title row above the header
    let f = dir.join("preise-elektro-ag.csv");
    std::fs::write(
        &f,
        "Preisliste Elektro AG 2027\r\nE-Nr;Fabrikat;Teil;Netto CHF;Text\r\n101;Schneider;GV2P05;13.10;Motorschutz\r\n102;Schneider;LC1D09;48.30;Schütz\r\n103;ABB;S201-C16;9.90;LS\r\n",
    )
    .unwrap();
    let req = ImportRequest { file: f.display().to_string(), ..Default::default() };
    let p = ce::import_preview(Some(&cat), &req).unwrap();
    assert_eq!(p.header, 1, "Kopfzeile unter dem Titel");
    assert!(!p.remembered);
    // map by hand
    let cols: BTreeMap<usize, String> = [(0, "artikelnr"), (1, "hersteller"), (2, "typ"), (3, "preis"), (4, "bezeichnung")].into_iter().map(|(i, k)| (i, k.to_string())).collect();
    let req = ImportRequest { columns: Some(cols), price_date: "2027-01-15".into(), ..req };
    let p = ce::import_preview(Some(&cat), &req).unwrap();
    assert_eq!((p.counts.new, p.counts.changed), (2, 1), "{:?}", p.rows);
    // uncheck the ABB row
    let abb = p.rows.iter().find(|r| r.title.contains("S201")).unwrap().row;
    let done = ce::import_apply(Some(&cat), &ImportRequest { skip_rows: vec![abb], ..req.clone() }).unwrap();
    assert_eq!((done.added, done.updated, done.skipped), (1, 1, 1), "{}", done.message);
    let t = articles::article_table(&src.paths());
    let gv = item(&t, "GV2P05");
    assert_eq!((gv.price, gv.price_date.as_str(), gv.article_no.as_str()), (Some(13.1), "2027-01-15", "101"));
    assert!(!t.items.iter().any(|i| i.typ == "S201-C16"));
    // the next list of this supplier: the same mapping, without doing anything
    let p = ce::import_preview(Some(&cat), &ImportRequest { file: f.display().to_string(), ..Default::default() }).unwrap();
    assert!(p.remembered);
    assert_eq!(p.columns[2], "typ");
    assert_eq!((p.counts.new, p.counts.changed, p.counts.unchanged), (1, 0, 2), "{:?}", p.rows);
}

#[test]
fn articles_go_out_as_csv_excel_and_bmecat_and_read_back_unchanged() {
    let dir = temp("ausgabe");
    let src = sources(&dir);
    let cat = dir.join("Katalog");
    for (m, t, price) in [("Schneider", "GV2P05", "12.50"), ("", "Klemme 2.5", "0.80")] {
        let it = articles::article_add(&src.paths(), m, t).unwrap();
        articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, 0, ArtField::Price, price).unwrap();
        articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, 0, ArtField::Name, "Zeile; mit \"Zeichen\"").unwrap();
    }
    for ext in ["csv", "xlsx"] {
        let f = dir.join(format!("artikel.{ext}"));
        assert_eq!(articles::article_export(&src.paths(), &[], &f).unwrap(), 2);
        let p = ce::import_preview(Some(&cat), &ImportRequest { file: f.display().to_string(), ..Default::default() }).unwrap();
        assert_eq!((p.counts.new, p.counts.changed, p.counts.unchanged), (0, 0, 2), "{ext}: {:?}", p.rows);
    }
    let x = dir.join("artikel.xml");
    assert_eq!(articles::article_export(&src.paths(), &[], &x).unwrap(), 2);
    let back = kxcatalog::etim::parse_bmecat(&std::fs::read_to_string(&x).unwrap()).unwrap();
    assert_eq!(back.iter().map(|a| (a.typ.as_str(), a.price)).collect::<Vec<_>>(), vec![("Klemme 2.5", Some(0.8)), ("GV2P05", Some(12.5))]);
    assert!(articles::article_export(&src.paths(), &[], &dir.join("artikel.pdf")).is_err());
}

#[test]
fn the_types_of_the_project_come_into_the_article_master_once() {
    let dir = temp("projekt");
    let src = sources(&dir);
    let (mut w, _p) = demo("typen");
    let n = w.doc.take_project_articles(&src).unwrap();
    assert!(n > 0, "Typen des Beispielprojekts");
    let t = articles::article_table(&src.paths());
    assert_eq!(t.items.iter().filter(|i| i.origin == ArtOrigin::Katalog).count(), n);
    assert_eq!(w.doc.take_project_articles(&src).unwrap(), 0, "schon alle im Katalog");
}

#[test]
fn a_device_is_placed_from_an_article_with_its_symbol_type_and_terminal_names() {
    let dir = temp("setzen");
    let src = sources(&dir);
    let lib = kxsdk::api::library::electrical::create_electro_library(&dir, kxadapter::ewf::write_library).unwrap();
    let (mut w, _p) = demo("setzen");
    w.doc.book = kxcore::symbols::SymbolBook::load(&[lib]);
    // a contactor with an article group (the symbol comes from the group), a power supply with symbol and connection picture
    let k = articles::article_add(&src.paths(), "Schneider", "LC1D09").unwrap();
    articles::article_set(&src.paths(), ArtOrigin::Katalog, &k.id, 0, ArtField::Group, "K3L-10").unwrap();
    let input = ce::ProductInput { maker: "Phoenix".into(), typ: "QUINT-PS 24".into(), symbol: "FET001".into(), terminals: "L, N, +24V, 0V".into(), ..Default::default() };
    ce::save_product(Some(&dir.join("Katalog")), &input).unwrap();
    assert_eq!(w.doc.article_symbol("LC1D09", &src).unwrap(), "FEK001");
    assert_eq!(w.doc.article_symbol("QUINT-PS 24", &src).unwrap(), "FET001");
    assert!(w.doc.article_symbol("gibtsnicht", &src).is_err());
    // placing: one step, the device has the type and the pin names of the article
    let page = w.doc.book_pages()[0].0;
    w.start_place_article("QUINT-PS 24", &src).unwrap();
    let len = w.doc.model(page).unwrap().order.len();
    let before: std::collections::HashSet<_> = w.doc.model(page).unwrap().devices.iter().map(|d| d.symbol).collect();
    let ev = |kind: &str| kxcore::InputEv { kind: kind.into(), page, x: 1237.0, y: 704.0, tol: 3.0, shift: false, alt: true, ctrl: false };
    w.input(ev("move"));
    let out = w.input(ev("down"));
    assert!(out.committed.is_some(), "{:?}", w.flags());
    let m = w.doc.model(page).unwrap();
    let d = m.devices.iter().find(|d| !before.contains(&d.symbol)).expect("neues Gerät");
    let typ = w.doc.devices().placement(d.placement.unwrap()).map(|p| p.article.trim().to_string()).unwrap_or_default();
    assert_eq!(typ, "QUINT-PS 24");
    // the pins of the article in order (the symbol has one more, which stays)
    assert_eq!(d.pins.iter().take(4).map(|p| p.name.as_str()).collect::<Vec<_>>(), ["L", "N", "+24V", "0V"]);
    assert!(w.undo());
    assert_eq!(w.doc.model(page).unwrap().order.len(), len, "ein Rückgängig-Schritt");
}

#[test]
fn an_article_is_deleted_for_good_unless_the_open_project_uses_it_then_it_is_deprecated() {
    let dir = temp("loeschen");
    let src = sources(&dir);
    let (mut w, _p) = demo("loeschen");
    // a type the project uses, and one it does not know
    let used = w.doc.parts_overview(&src).unwrap().cabinets.iter().flat_map(|c| c.parts.iter()).find(|p| !p.typ.trim().is_empty()).map(|p| p.typ.clone()).expect("Projekt hat Typen");
    let a = articles::article_add(&src.paths(), "Probe", &used).unwrap();
    let b = articles::article_add(&src.paths(), "Probe", "Nie verwendet 1").unwrap();
    let check = articles::article_delete_check_used(&w.doc.used_article_types(&src), &src.paths(), &[a.id.clone(), b.id.clone()]).unwrap();
    assert_eq!(check[0].action, articles::DeleteAction::Abkuendigen, "{check:?}");
    assert!(check[0].used > 0);
    assert_eq!(check[1].action, articles::DeleteAction::Loeschen);
    let r = articles::article_delete_used(&w.doc.used_article_types(&src), &src.paths(), &[a.id.clone(), b.id.clone()]).unwrap();
    assert_eq!(r.deleted.len(), 1);
    assert_eq!(r.deprecated.len(), 1);
    assert!(r.message.contains("gelöscht") && r.message.contains("abgekündigt"), "{}", r.message);
    let t = articles::article_table(&src.paths());
    assert!(!t.items.iter().any(|i| i.id == b.id), "gelöscht");
    assert_eq!(t.items.iter().find(|i| i.id == a.id).unwrap().status, kxcatalog::Status::Deprecated);
    assert!(!dir.join("Katalog").join("produkte").join(format!("{}.json", b.id)).exists());
    let log = std::fs::read_to_string(dir.join("Katalog").join("aenderungen.log")).unwrap();
    assert!(log.lines().any(|l| l.contains(&b.id) && l.contains("->v0") && l.contains("Artikel gelöscht")), "{log}");
    // without a project: all for good; what does not exist is an error
    let r = articles::article_delete_used(&Default::default(), &src.paths(), std::slice::from_ref(&a.id)).unwrap();
    assert_eq!(r.deleted.len(), 1);
    assert!(articles::article_delete_used(&Default::default(), &src.paths(), std::slice::from_ref(&a.id)).unwrap_err().contains("nicht im Katalog"));
    assert!(articles::article_delete_used(&Default::default(), &src.paths(), &[]).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_symbol_search_finds_articles_by_type_number_and_maker_with_the_symbol_they_place() {
    let dir = temp("suche");
    let src = sources(&dir);
    let lib = kxsdk::api::library::electrical::create_electro_library(&dir, kxadapter::ewf::write_library).unwrap();
    let (mut w, _p) = demo("suche");
    w.doc.book = kxcore::symbols::SymbolBook::load(&[lib]);
    // motor protection through the article group (FEQ001 carries <QMS3L>), pump through the group of the motor, power supply with a symbol
    let q = articles::article_add(&src.paths(), "Siemens", "3RV2011-1AA10").unwrap();
    articles::article_set(&src.paths(), ArtOrigin::Katalog, &q.id, 0, ArtField::Group, "QMS3L").unwrap();
    articles::article_set(&src.paths(), ArtOrigin::Katalog, &q.id, 0, ArtField::Name, "Motorschutzschalter 1,1-1,6 A").unwrap();
    articles::article_set(&src.paths(), ArtOrigin::Katalog, &q.id, 0, ArtField::ArticleNo, "SIE-3RV2011").unwrap();
    let p = articles::article_add(&src.paths(), "Grundfos", "MAGNA3 25-80").unwrap();
    articles::article_set(&src.paths(), ArtOrigin::Katalog, &p.id, 0, ArtField::Group, "M3L").unwrap();
    let input = ce::ProductInput { maker: "Phoenix".into(), typ: "QUINT-PS 24".into(), symbol: "FET001".into(), ..Default::default() };
    ce::save_product(Some(&dir.join("Katalog")), &input).unwrap();
    articles::article_add(&src.paths(), "Brady", "Etikett 3RV").unwrap();
    // «3RV2»: the type starts with it, the symbol comes from the article group
    let h = w.doc.find_articles("3RV2", 10, &src);
    assert_eq!((h[0].typ.as_str(), h[0].symbol.as_str(), h[0].source), ("3RV2011-1AA10", "FEQ001", "katalog"), "{h:?}");
    // «3rv»: start of the type (catalog before article data) before a word in the middle of the type; an article without symbol and group
    // says why. The article data of EWF (if present) have more 3RV20.
    let h = w.doc.find_articles("3rv", 0, &src);
    assert_eq!(h[0].typ, "3RV2011-1AA10");
    let at = h.iter().position(|a| a.typ == "Etikett 3RV").unwrap();
    assert!(h[..at].iter().all(|a| a.typ.to_lowercase().starts_with("3rv")), "{h:?}");
    assert!(h[at].symbol.is_empty() && h[at].missing.contains("weder ein Symbol noch eine Artikelgruppe"), "{:?}", h[at]);
    assert!(h.iter().filter(|a| a.source == "artikeldaten").all(|a| a.typ.to_lowercase().contains("3rv")));
    // maker, article number, designation; all words must match
    assert_eq!(w.doc.find_articles("grundfos", 10, &src)[0].symbol, "FEM001");
    assert_eq!(w.doc.find_articles("sie-3rv", 10, &src)[0].typ, "3RV2011-1AA10");
    assert!(w.doc.find_articles("motorschutz siemens", 0, &src).iter().any(|a| a.typ == "3RV2011-1AA10"));
    assert_eq!(w.doc.find_articles("quint", 10, &src)[0].symbol, "FET001", "das Symbol am Produkt");
    assert!(w.doc.find_articles("grundfos siemens", 10, &src).is_empty());
    assert!(w.doc.find_articles("  ", 10, &src).is_empty());
    assert_eq!(w.doc.find_articles("e", 1, &src).len(), 1, "höchstens max");
    // one click places: the same tool as «Setzen» in the tab Artikel
    assert!(w.start_place_article("MAGNA3 25-80", &src).unwrap().contains("Typ MAGNA3 25-80"));
    // the type choice at the device uses the same hits (by type), without a search word all
    let t = kxcore::articles::type_candidates("", None, 100_000, &src);
    assert!(t.iter().any(|c| c.typ == "QUINT-PS 24") && t.len() >= 4);
    let m3l = kxcore::articles::type_candidates("", Some("M3L"), 500, &src);
    assert_eq!(m3l.iter().filter(|c| c.source == "katalog").map(|c| c.typ.as_str()).collect::<Vec<_>>(), ["MAGNA3 25-80"]);
    assert!(m3l.iter().all(|c| c.group.eq_ignore_ascii_case("M3L")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_parts_and_the_used_types_of_a_kloxy_project_are_overviewed_and_taken_over() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let dir = temp("kloxy");
    let src = sources(&dir);
    let p = kxtest::Projekt::mehrzweckhalle("stamm-kloxy");
    let mut w = kxcore::Workspace::open(p.path());
    assert!(w.doc.is_open() && w.doc.kloxy.is_some(), "{:?}", w.doc.error);
    let ov = w.doc.parts_overview(&src).unwrap();
    let rows: Vec<_> = ov.cabinets.iter().map(|c| (c.cabinet.clone(), c.parts.iter().map(|p| (p.typ.clone(), p.qty)).collect::<Vec<_>>())).collect();
    let used = w.doc.used_article_types(&src);
    // the types the catalog lacks are taken over, then deleting one of them only deprecates it
    let n = w.doc.take_project_articles(&src).unwrap();
    let typ = ov.cabinets.iter().flat_map(|c| c.parts.iter()).find(|p| !p.typ.trim().is_empty()).map(|p| p.typ.clone()).expect("the project has types");
    let id = articles::article_table(&src.paths()).items.iter().find(|i| i.typ == typ).expect("taken over").id.clone();
    let r = articles::article_delete_used(&used, &src.paths(), &[id]).unwrap();
    assert!(!rows.is_empty() && n > 0 && r.deprecated.len() == 1, "{rows:?} {n} {:?}", r.deprecated);
    assert!(r.deleted.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ambiguous_motor_graphics_and_missing_named_symbols_require_a_choice() {
    let dir = temp("motor-choice");
    let src = sources(&dir);
    let mut library = kxsdk::api::library::electrical::library();
    let motors = library.groups.iter_mut().find(|g| g.code == "M").unwrap();
    let mut second = motors.symbols.iter().find(|(id, _)| id == "001").unwrap().1.clone();
    second.id = "FEM999".into();
    second.name = "Motor Variante".into();
    motors.symbols.push(("999".into(), second));
    let lib = kxadapter::ewf::write_library(&dir, &library).unwrap();
    let (mut w, _p) = demo("motor-choice");
    w.doc.book = kxcore::symbols::SymbolBook::load(&[lib]);
    for (typ, symbol) in [("Motor offen", ""), ("Motor gewählt", "FEM999"), ("Motor fehlt", "FEM404")] {
        let input = ce::ProductInput { maker: "Test".into(), typ: typ.into(), symbol: symbol.into(), ..Default::default() };
        let id = ce::save_product(Some(&dir.join("Katalog")), &input).unwrap().id;
        articles::article_set(&src.paths(), ArtOrigin::Katalog, &id, 0, ArtField::Group, "M3L").unwrap();
    }
    let issue = w.doc.article_symbol("Motor offen", &src).unwrap_err();
    assert!(issue.contains("FEM001") && issue.contains("FEM999"), "{issue}");
    assert_eq!(w.doc.article_symbol("Motor gewählt", &src).unwrap(), "FEM999");
    assert!(w.doc.article_symbol("Motor fehlt", &src).unwrap_err().contains("FEM404"));
    let hits = w.doc.find_articles("Motor offen", 10, &src);
    assert!(hits[0].symbol.is_empty());
    for maker in ["Testrot", "Testblau"] {
        let input = ce::ProductInput { maker: maker.into(), typ: "Motor doppelt".into(), symbol: "FEM999".into(), ..Default::default() };
        ce::save_product(Some(&dir.join("Katalog")), &input).unwrap();
    }
    let filtered = w.doc.find_articles("Testblau", 10, &src);
    assert_eq!(filtered.len(), 1);
    assert!(filtered[0].symbol.is_empty() && filtered[0].missing.contains("Mehrere"));
    assert!(w.start_place_article("Motor doppelt", &src).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn product_evidence_requires_a_saved_observation_and_current_catalog_role() {
    use kxcatalog::equipment::evidence::{Fact, Observation, Variant};
    use kxcore::users::{Role, SignedIn, SignedInHere};
    let dir = temp("variant");
    let path = dir.join("Katalog");
    let root = Some(path.as_path());
    let _author = SignedInHere::enter(SignedIn::named("anna", "Anna Muster", &[Role::Catalog]));
    let mut input = ce::ProductInput { maker: "Test".into(), typ: "Antrieb".into(), order_number: Some("AX".into()), ..Default::default() };
    let saved = ce::save_product(root, &input).unwrap();
    input.id = saved.id;
    input.version = Some(saved.version);
    let item = Observation {
        variant: Variant { maker: "Test".into(), order: "AX".into(), series: "A".into(), market: "CH".into(), revision: "1".into() },
        source: "Testblatt".into(),
        page: 3,
        fact: Fact::Signal { function: "Y".into(), code: "2-10V".into() },
    };
    let save = |request: &ce::ProductInput| ce::save_from_form(root, request);
    input.evidence_edit = Some(ce::EvidenceEdit { add: vec![item.clone()], review: vec![item.clone()] });
    assert!(save(&input).is_err());
    input.evidence_edit.as_mut().unwrap().review.clear();
    assert!(ce::save_product(root, &input).is_err());
    {
        let _draw = SignedInHere::enter(SignedIn::named("max", "Max", &[Role::Draw]));
        assert!(save(&input).is_err());
    }
    let observed = save(&input).unwrap();
    assert!(observed.warnings.iter().any(|msg| msg.contains("noch nicht geprüft")));
    input.evidence_edit = Some(ce::EvidenceEdit { add: vec![], review: vec![item.clone()] });
    assert!(save(&input).is_err());
    input.version = Some(observed.version);
    let mut replay = input.clone();
    replay.evidence_edit = Some(ce::EvidenceEdit { add: vec![item.clone()], review: vec![] });
    assert_eq!(save(&replay).unwrap().version, observed.version);
    let _checker = SignedInHere::enter(SignedIn::named("eva", "Eva Muster", &[Role::Catalog]));
    input.version = Some(save(&input).unwrap().version);
    assert!(save(&input).is_err());
    let catalog = kxcatalog::Catalog::open(&path);
    let p = &catalog.products[0];
    assert_eq!(p.evidence.len(), 1);
    assert_eq!(p.evidence[0].reviewer(), Some("Eva Muster"));
    assert_eq!(p.verified_facts(&item.variant).unwrap(), vec![&item.fact]);
}
