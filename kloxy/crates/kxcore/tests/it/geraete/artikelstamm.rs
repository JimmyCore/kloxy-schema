//! Artikelstamm: der Katalog ist der Artikelstamm der Firma. Die alte
//! Firmenliste wird einmal übernommen, Preislisten (CSV, Excel, BMEcat) gehen durch einen Leser mit gemerkter
//! Spaltenzuordnung und abwählbaren Zeilen, die Tabelle ändert Zellen, Ausgabe als CSV, Excel und BMEcat. Am
//! Beispielprojekt Mehrzweckhalle Nord (eigenes Projekt); Katalog und Firmenordner sind Temp-Ordner.

use kxcore::articles::ArtSources;
use kxcore::catalog_edit::{self as ce, ImportRequest};
use kxcore::Workspace;
use kxdocs::articles::{self, ArtField, ArtOrigin, MIGRATED};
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

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn demo(tag: &str) -> Workspace {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = temp(&format!("demo-{tag}"));
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.schemagpt.json"), dir.join("Mehrzweckhalle_Nord.schemagpt.json")).unwrap();
    let w = Workspace::open(&dir.join("Mehrzweckhalle_Nord.ewf"));
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w
}

fn item<'a>(t: &'a articles::ArticleTable, typ: &str) -> &'a articles::ArticleItem {
    t.items.iter().find(|i| i.typ == typ).unwrap_or_else(|| panic!("{typ} fehlt"))
}

#[test]
fn the_company_list_is_taken_over_once_with_line_breaks_quotes_and_windows_characters() {
    let dir = temp("uebernahme");
    let src = sources(&dir);
    // wie Excel sie unter Windows speichert: Windows-1252 (€, „ä“), eine Zelle mit Zeilenumbruch, ein geschütztes `-K1`
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(b"Typ;Preis;Lieferant;ETIM;Bezeichnung;Hersteller;Bemerkung\r\n");
    bytes.extend_from_slice(b"GV2P05;12,50;Elektro AG;ec42;\"Motorschutz\r\nschalter\";Schneider;\r\n");
    bytes.extend_from_slice(b"'-K1;1'250.50;;;Sch\xfctz 9 A;;Preis in \x80\r\n");
    std::fs::write(dir.join("schemagpt-preise.csv"), &bytes).unwrap();
    let t = articles::article_table(&src.paths());
    assert!(t.migrated.as_deref().unwrap_or("").contains("2 neu"), "{:?} {:?}", t.migrated, t.error);
    let gv = item(&t, "GV2P05");
    assert_eq!((gv.origin, gv.price, gv.etim.as_str(), gv.name.as_str()), (ArtOrigin::Katalog, Some(12.5), "EC000042", "Motorschutz\r\nschalter"));
    assert!(!gv.price_date.is_empty(), "Preis mit dem Stand der Liste");
    let k1 = item(&t, "-K1");
    assert_eq!((k1.price, k1.name.as_str(), k1.note.as_str(), k1.aggregate.as_str()), (Some(1250.5), "Schütz 9 A", "Preis in €", ""));
    assert_eq!(k1.status, kxcatalog::Status::Released, "die Liste war in Gebrauch");
    assert!(dir.join("Katalog").join(MIGRATED).is_file());
    assert_eq!(std::fs::read(dir.join("schemagpt-preise.csv")).unwrap(), bytes, "die Datei bleibt als Sicherung");
    // ein zweites Mal: nichts
    let again = articles::article_table(&src.paths());
    assert!(again.migrated.is_none());
    assert_eq!(again.items.iter().filter(|i| i.origin == ArtOrigin::Katalog).count(), 2);
    // die Bauteilliste liest Preis und Lieferant aus dem Katalog
    let prices = articles::price_map(&src.paths());
    assert_eq!(prices["GV2P05"].supplier, "Elektro AG");
}

#[test]
fn cells_are_changed_in_the_table_and_an_ewf_article_is_taken_over_on_change() {
    let dir = temp("tabelle");
    let src = sources(&dir);
    let it = articles::article_add(&src.paths(), "Schneider", "LC1D09").unwrap();
    assert!(articles::article_add(&src.paths(), "schneider", "lc1d09").is_err(), "gibt es schon");
    assert!(articles::article_add(&src.paths(), "", " ").is_err());
    let p = articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, it.version, ArtField::Price, "48,30").unwrap();
    assert_eq!(p.price, Some(48.3));
    assert_eq!(p.price_date.len(), 10, "neuer Preis, Stand heute");
    assert!(articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, it.version, ArtField::Note, "x").unwrap_err().contains("inzwischen"), "veralteter Stand");
    assert!(articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, 0, ArtField::Price, "auf Anfrage").is_err());
    assert!(articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, 0, ArtField::Etim, "ECX").is_err());
    assert_eq!(articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, 0, ArtField::Etim, "ec 66").unwrap().etim, "EC000066");
    assert!(articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, 0, ArtField::Typ, "").is_err());
    let d = articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, 0, ArtField::Status, "abgekündigt").unwrap();
    assert_eq!(d.status, kxcatalog::Status::Deprecated);
    assert!(!articles::price_map(&src.paths()).contains_key("LC1D09"), "abgekündigt zählt nicht");
    // Artikeldaten (EWF): Ändern übernimmt den Artikel in den Katalog
    let arts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Artikeldaten");
    if arts.is_dir() {
        let src = ArtSources { articles_dir: Some(arts), ..sources(&dir) };
        let t = articles::article_table(&src.paths());
        let ewf = t.items.iter().find(|i| i.origin == ArtOrigin::Artikeldaten).expect("Artikeldaten in der Tabelle").clone();
        let p = articles::article_set(&src.paths(), ArtOrigin::Artikeldaten, &ewf.id, 0, ArtField::ArticleNo, "4711").unwrap();
        assert_eq!((p.origin, p.typ.as_str(), p.article_no.as_str(), p.group.as_str()), (ArtOrigin::Katalog, ewf.typ.as_str(), "4711", ewf.group.as_str()));
        let t = articles::article_table(&src.paths());
        assert_eq!(t.items.iter().filter(|i| i.typ == ewf.typ).count(), 1, "der Katalog übersteuert die Artikeldaten");
    }
}

#[test]
fn a_supplier_list_is_read_with_a_remembered_mapping_and_unchecked_rows_stay_out() {
    let dir = temp("lieferant");
    let src = sources(&dir);
    let cat = dir.join("Katalog");
    articles::article_add(&src.paths(), "Schneider", "GV2P05").unwrap();
    // Titel, die der Import nicht kennt, und eine Titelzeile über dem Kopf (B11: kein „enthält“ mehr)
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
    // von Hand zuordnen
    let cols: BTreeMap<usize, String> = [(0, "artikelnr"), (1, "hersteller"), (2, "typ"), (3, "preis"), (4, "bezeichnung")].into_iter().map(|(i, k)| (i, k.to_string())).collect();
    let req = ImportRequest { columns: Some(cols), price_date: "2027-01-15".into(), ..req };
    let p = ce::import_preview(Some(&cat), &req).unwrap();
    assert_eq!((p.counts.new, p.counts.changed), (2, 1), "{:?}", p.rows);
    // die ABB-Zeile abwählen
    let abb = p.rows.iter().find(|r| r.title.contains("S201")).unwrap().row;
    let done = ce::import_apply(Some(&cat), &ImportRequest { skip_rows: vec![abb], ..req.clone() }).unwrap();
    assert_eq!((done.added, done.updated, done.skipped), (1, 1, 1), "{}", done.message);
    let t = articles::article_table(&src.paths());
    let gv = item(&t, "GV2P05");
    assert_eq!((gv.price, gv.price_date.as_str(), gv.article_no.as_str()), (Some(13.1), "2027-01-15", "101"));
    assert!(!t.items.iter().any(|i| i.typ == "S201-C16"));
    // die nächste Liste dieses Lieferanten: dieselbe Zuordnung, ohne Zutun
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
    let w = demo("typen");
    let n = articles::article_take_project(w.doc.session.as_ref().unwrap(), &src.paths()).unwrap();
    assert!(n > 0, "Typen des Beispielprojekts");
    let t = articles::article_table(&src.paths());
    assert_eq!(t.items.iter().filter(|i| i.origin == ArtOrigin::Katalog).count(), n);
    assert_eq!(articles::article_take_project(w.doc.session.as_ref().unwrap(), &src.paths()).unwrap(), 0, "schon alle im Katalog");
}

#[test]
fn a_device_is_placed_from_an_article_with_its_symbol_type_and_terminal_names() {
    let dir = temp("setzen");
    let src = sources(&dir);
    let lib = kxsdk::library::electrical::create_electro_library(&dir).unwrap();
    let mut w = demo("setzen");
    w.doc.book = kxcore::symbols::SymbolBook::load(&[lib]);
    // ein Schütz mit Artikelgruppe (das Symbol kommt aus der Gruppe), ein Netzgerät mit Symbol und Anschlussbild
    let k = articles::article_add(&src.paths(), "Schneider", "LC1D09").unwrap();
    articles::article_set(&src.paths(), ArtOrigin::Katalog, &k.id, 0, ArtField::Group, "K3L-10").unwrap();
    let input = ce::ProductInput { maker: "Phoenix".into(), typ: "QUINT-PS 24".into(), symbol: "FET001".into(), terminals: "L, N, +24V, 0V".into(), ..Default::default() };
    ce::save_product(Some(&dir.join("Katalog")), &input).unwrap();
    assert_eq!(w.doc.article_symbol("LC1D09", &src).unwrap(), "FEK001");
    assert_eq!(w.doc.article_symbol("QUINT-PS 24", &src).unwrap(), "FET001");
    assert!(w.doc.article_symbol("gibtsnicht", &src).is_err());
    // setzen: ein Schritt, das Gerät hat Typ und Anschlussnamen des Artikels
    let page = w.doc.session.as_ref().unwrap().page_list()[0].0;
    w.start_place_article("QUINT-PS 24", &src).unwrap();
    let len = w.doc.session.as_ref().unwrap().doc(page).unwrap().objects.len();
    let before: std::collections::HashSet<_> = w.doc.session.as_ref().unwrap().model(page).unwrap().devices.iter().map(|d| d.symbol).collect();
    let ev = |kind: &str| kxcore::InputEv { kind: kind.into(), page, x: 1237.0, y: 704.0, tol: 3.0, shift: false, alt: true, ctrl: false };
    w.input(ev("move"));
    let out = w.input(ev("down"));
    assert!(out.committed.is_some(), "{:?}", w.flags());
    let m = w.doc.session.as_ref().unwrap().model(page).unwrap();
    let d = m.devices.iter().find(|d| !before.contains(&d.symbol)).expect("neues Gerät");
    let typ = w.doc.session.as_ref().unwrap().project().and_then(|p| p.sym(d.placement.unwrap().as_i64())).and_then(|r| r.get_str("typ")).unwrap_or_default().trim().to_string();
    assert_eq!(typ, "QUINT-PS 24");
    // die Anschlüsse des Artikels der Reihe nach (das Symbol hat einen mehr, der bleibt)
    assert_eq!(d.pins.iter().take(4).map(|p| p.name.as_str()).collect::<Vec<_>>(), ["L", "N", "+24V", "0V"]);
    assert!(w.undo());
    assert_eq!(w.doc.session.as_ref().unwrap().doc(page).unwrap().objects.len(), len, "ein Rückgängig-Schritt");
}

#[test]
fn an_article_is_deleted_for_good_unless_the_open_project_uses_it_then_it_is_deprecated() {
    let dir = temp("loeschen");
    let src = sources(&dir);
    let w = demo("loeschen");
    // ein Typ, den das Projekt verwendet, und einer, den es nicht kennt
    let used = w.doc.parts_overview(&src).unwrap().cabinets.iter().flat_map(|c| c.parts.iter()).find(|p| !p.typ.trim().is_empty()).map(|p| p.typ.clone()).expect("Projekt hat Typen");
    let a = articles::article_add(&src.paths(), "Probe", &used).unwrap();
    let b = articles::article_add(&src.paths(), "Probe", "Nie verwendet 1").unwrap();
    let check = articles::article_delete_check(w.doc.session.as_ref(), &src.paths(), &[a.id.clone(), b.id.clone()]).unwrap();
    assert_eq!(check[0].action, articles::DeleteAction::Abkuendigen, "{check:?}");
    assert!(check[0].used > 0);
    assert_eq!(check[1].action, articles::DeleteAction::Loeschen);
    let r = articles::article_delete(w.doc.session.as_ref(), &src.paths(), &[a.id.clone(), b.id.clone()]).unwrap();
    assert_eq!(r.deleted.len(), 1);
    assert_eq!(r.deprecated.len(), 1);
    assert!(r.message.contains("gelöscht") && r.message.contains("abgekündigt"), "{}", r.message);
    let t = articles::article_table(&src.paths());
    assert!(!t.items.iter().any(|i| i.id == b.id), "gelöscht");
    assert_eq!(t.items.iter().find(|i| i.id == a.id).unwrap().status, kxcatalog::Status::Deprecated);
    assert!(!dir.join("Katalog").join("produkte").join(format!("{}.json", b.id)).exists());
    let log = std::fs::read_to_string(dir.join("Katalog").join("aenderungen.log")).unwrap();
    assert!(log.lines().any(|l| l.contains(&b.id) && l.contains("->v0") && l.contains("Artikel gelöscht")), "{log}");
    // ohne Projekt: alles endgültig; was es nicht gibt, ist ein Fehler
    let r = articles::article_delete(None, &src.paths(), std::slice::from_ref(&a.id)).unwrap();
    assert_eq!(r.deleted.len(), 1);
    assert!(articles::article_delete(None, &src.paths(), std::slice::from_ref(&a.id)).unwrap_err().contains("nicht im Katalog"));
    assert!(articles::article_delete(None, &src.paths(), &[]).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_symbol_search_finds_articles_by_type_number_and_maker_with_the_symbol_they_place() {
    let dir = temp("suche");
    let src = sources(&dir);
    let lib = kxsdk::library::electrical::create_electro_library(&dir).unwrap();
    let mut w = demo("suche");
    w.doc.book = kxcore::symbols::SymbolBook::load(&[lib]);
    // Motorschutz über die Artikelgruppe (FEQ001 trägt <QMS3L>), Pumpe über die Gruppe des Motors, Netzgerät mit Symbol
    let q = articles::article_add(&src.paths(), "Siemens", "3RV2011-1AA10").unwrap();
    articles::article_set(&src.paths(), ArtOrigin::Katalog, &q.id, 0, ArtField::Group, "QMS3L").unwrap();
    articles::article_set(&src.paths(), ArtOrigin::Katalog, &q.id, 0, ArtField::Name, "Motorschutzschalter 1,1-1,6 A").unwrap();
    articles::article_set(&src.paths(), ArtOrigin::Katalog, &q.id, 0, ArtField::ArticleNo, "SIE-3RV2011").unwrap();
    let p = articles::article_add(&src.paths(), "Grundfos", "MAGNA3 25-80").unwrap();
    articles::article_set(&src.paths(), ArtOrigin::Katalog, &p.id, 0, ArtField::Group, "M3L").unwrap();
    let input = ce::ProductInput { maker: "Phoenix".into(), typ: "QUINT-PS 24".into(), symbol: "FET001".into(), ..Default::default() };
    ce::save_product(Some(&dir.join("Katalog")), &input).unwrap();
    articles::article_add(&src.paths(), "Brady", "Etikett 3RV").unwrap();
    // «3RV2»: der Typ beginnt damit, das Symbol kommt aus der Artikelgruppe
    let h = w.doc.find_articles("3RV2", 10, &src);
    assert_eq!((h[0].typ.as_str(), h[0].symbol.as_str(), h[0].source), ("3RV2011-1AA10", "FEQ001", "katalog"), "{h:?}");
    // «3rv»: Typ-Anfang (Katalog vor Artikeldaten) vor einem Wort mitten im Typ; ein Artikel ohne Symbol und Gruppe
    // sagt warum. Die Artikeldaten von EWF (wenn da) haben weitere 3RV20.
    let h = w.doc.find_articles("3rv", 0, &src);
    assert_eq!(h[0].typ, "3RV2011-1AA10");
    let at = h.iter().position(|a| a.typ == "Etikett 3RV").unwrap();
    assert!(h[..at].iter().all(|a| a.typ.to_lowercase().starts_with("3rv")), "{h:?}");
    assert!(h[at].symbol.is_empty() && h[at].missing.contains("weder ein Symbol noch eine Artikelgruppe"), "{:?}", h[at]);
    assert!(h.iter().filter(|a| a.source == "artikeldaten").all(|a| a.typ.to_lowercase().contains("3rv")));
    // Hersteller, Artikelnummer, Bezeichnung; alle Wörter müssen passen
    assert_eq!(w.doc.find_articles("grundfos", 10, &src)[0].symbol, "FEM001");
    assert_eq!(w.doc.find_articles("sie-3rv", 10, &src)[0].typ, "3RV2011-1AA10");
    assert!(w.doc.find_articles("motorschutz siemens", 0, &src).iter().any(|a| a.typ == "3RV2011-1AA10"));
    assert_eq!(w.doc.find_articles("quint", 10, &src)[0].symbol, "FET001", "das Symbol am Produkt");
    assert!(w.doc.find_articles("grundfos siemens", 10, &src).is_empty());
    assert!(w.doc.find_articles("  ", 10, &src).is_empty());
    assert_eq!(w.doc.find_articles("e", 1, &src).len(), 1, "höchstens max");
    // ein Klick setzt: dasselbe Werkzeug wie «Setzen» im Reiter Artikel
    assert!(w.start_place_article("MAGNA3 25-80", &src).unwrap().contains("Typ MAGNA3 25-80"));
    // die Typwahl am Gerät nutzt dieselben Treffer (nach Typ geordnet), ohne Suchwort alle
    let t = w.type_candidates("", None, 100_000, &src);
    assert!(t.iter().any(|c| c.typ == "QUINT-PS 24") && t.len() >= 4);
    let m3l = w.type_candidates("", Some("M3L"), 500, &src);
    assert_eq!(m3l.iter().filter(|c| c.source == "katalog").map(|c| c.typ.as_str()).collect::<Vec<_>>(), ["MAGNA3 25-80"]);
    assert!(m3l.iter().all(|c| c.group.eq_ignore_ascii_case("M3L")));
    let _ = std::fs::remove_dir_all(&dir);
}
