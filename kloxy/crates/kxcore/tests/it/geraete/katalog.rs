//! Tests der Katalogpflege (Modul `catalog_edit`, Befehl `cat.edit`): Liste und Suche, Produkt anlegen, ändern, Status,
//! Löschen, Import aus CSV mit Spaltenzuordnung, Import aus BMEcat, Export. Der Katalog liegt immer in einem Temp-Ordner
//! (nie im Firmenordner); die Befehle laufen auf einer Kopie des Beispielprojekts.

use kxcatalog::{Author, Catalog, Status};
use kxcore::catalog_edit::{self as ce, ImportRequest, ProductInput};
use kxcore::{exec_arg, Workspace};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("catalog-edit-{tag}"))
}

/// Frischer Ordner im Temp-Verzeichnis.
fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kxcore-ce-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Katalog mit den 18 Startaggregaten (Entwurf).
fn catalog(tag: &str) -> PathBuf {
    let dir = temp(&format!("cat-{tag}")).join("Katalog");
    assert_eq!(Catalog::init_with_seed(&dir, &Author("Test".into())).unwrap(), 18);
    dir
}

fn pump(maker: &str, typ: &str) -> ProductInput {
    ProductInput {
        maker: maker.into(),
        typ: typ.into(),
        aggregate_type: "aggr.pu".into(),
        article_no: "A-1".into(),
        price: Some(1234.5),
        data: BTreeMap::from([("power_kw".to_string(), "0,25".to_string())]),
        ..Default::default()
    }
}

#[test]
fn creates_changes_and_searches_a_product() {
    let dir = catalog("crud");
    let s = ce::save_product(Some(&dir), &pump("Grundfos", "Magna3 32-80")).unwrap();
    assert!(s.created);
    assert_eq!((s.id.as_str(), s.version), ("prod.grundfos-magna3-32-80", 1));

    // Suche: Wörter in beliebiger Reihenfolge, Gross/Klein egal; der Typ steht dabei
    let l = ce::list(Some(&dir), "magna GRUNDFOS", None, false);
    assert_eq!(l.products.len(), 1);
    let p = &l.products[0];
    assert_eq!((p.maker.as_str(), p.type_label.as_str(), p.price), ("Grundfos", "PU Pumpe", Some(1234.5)));
    assert_eq!(p.data.get("power_kw").map(String::as_str), Some("0,25"));
    assert_eq!(p.status, Status::Draft);
    assert_eq!(ce::list(Some(&dir), "xyz", None, false).products.len(), 0);
    assert_eq!(l.total_products, 1);
    assert_eq!(l.types.len(), 0, "die Suche nach dem Produkt findet keinen Typ");
    assert_eq!(ce::list(Some(&dir), "", None, false).types.len(), 18);

    // ändern: Stand mitgeben, Anschlussbild dazu
    let mut edit = ce::input_of(&Catalog::open(&dir).products[0]);
    edit.price = Some(1300.0);
    edit.signal = "0–10 V".into();
    edit.terminals = "1:+24 V, 2:GND, 3:Signal".into();
    let s2 = ce::save_product(Some(&dir), &edit).unwrap();
    assert!(!s2.created);
    assert_eq!(s2.version, 2);
    let cat = Catalog::open(&dir);
    let q = cat.product(&s.id).unwrap();
    assert_eq!(q.price, Some(1300.0));
    let c = q.connection.as_ref().unwrap();
    assert_eq!((c.signal.as_str(), c.terminals.len(), c.terminals[2].function.as_str()), ("0–10 V", 3, "Signal"));
    // das Änderungsprotokoll kennt beide Schritte
    assert_eq!(cat.log().iter().filter(|x| x.id == s.id).count(), 2);

    // Konflikt: wer vom alten Stand ausgeht, wird abgelehnt
    edit.version = Some(1);
    edit.price = Some(1.0);
    let e = ce::save_product(Some(&dir), &edit).unwrap_err();
    assert!(e.contains("geändert") || e.contains("Stand"), "{e}");
    assert_eq!(Catalog::open(&dir).product(&s.id).unwrap().price, Some(1300.0));
}

#[test]
fn refuses_what_would_break_the_catalog() {
    let dir = catalog("refuse");
    assert!(ce::save_product(Some(&dir), &ProductInput { aggregate_type: "aggr.pu".into(), ..Default::default() }).unwrap_err().contains("Typ"));
    let mut bad = pump("Grundfos", "X");
    bad.aggregate_type = "gibt-es-nicht".into();
    assert!(ce::save_product(Some(&dir), &bad).unwrap_err().contains("gibt es im Katalog nicht"));
    // der AKS-Code genügt statt der Kennung
    let mut by_code = pump("Wilo", "Stratos");
    by_code.aggregate_type = "pu".into();
    assert_eq!(ce::save_product(Some(&dir), &by_code).unwrap().id, "prod.wilo-stratos");
    // nochmal neu anlegen: die Kennung ist vergeben
    let again = ce::save_product(Some(&dir), &by_code).unwrap_err();
    assert!(again.contains("gibt es schon"), "{again}");
    assert_eq!(Catalog::open(&dir).products.len(), 1);
}

#[test]
fn deprecates_and_deletes_only_drafts_for_good() {
    let dir = catalog("delete");
    let id = ce::save_product(Some(&dir), &pump("Grundfos", "Alpha")).unwrap().id;
    ce::set_status(Some(&dir), "produkt", &id, Status::Released, None).unwrap();
    // freigegeben: endgültiges Löschen geht nicht
    let e = ce::delete_product(Some(&dir), &id, true, None).unwrap_err();
    assert!(e.contains("Entwurf"), "{e}");
    assert!(dir.join("produkte").join(format!("{id}.json")).is_file());
    // „Löschen“ kündigt ab, die Datei bleibt, die Liste blendet es aus
    let m = ce::delete_product(Some(&dir), &id, false, None).unwrap();
    assert!(m.contains("abgekündigt"), "{m}");
    assert_eq!(Catalog::open(&dir).product(&id).unwrap().meta.status, Status::Deprecated);
    assert_eq!(ce::list(Some(&dir), "", None, false).products.len(), 0);
    assert_eq!(ce::list(Some(&dir), "", None, true).products.len(), 1);
    // ein Entwurf lässt sich ganz entfernen, mit Protokollzeile
    let draft = ce::save_product(Some(&dir), &pump("Wilo", "Yonos")).unwrap().id;
    ce::delete_product(Some(&dir), &draft, true, None).unwrap();
    let cat = Catalog::open(&dir);
    assert!(cat.product(&draft).is_none());
    assert!(cat.log().iter().any(|c| c.id == draft && c.note.contains("gelöscht")));
    // ein Nachfolger muss es geben
    assert!(ce::set_status(Some(&dir), "produkt", &id, Status::Deprecated, Some("prod.gibts-nicht")).unwrap_err().contains("Nachfolger"));
    // Aggregattypen: freigeben
    ce::set_status(Some(&dir), "typ", "aggr.pu", Status::Released, None).unwrap();
    assert_eq!(Catalog::open(&dir).aggregate_type("aggr.pu").unwrap().meta.status, Status::Released);
}

fn write_csv(dir: &Path, name: &str, text: &str) -> String {
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    p.display().to_string()
}

#[test]
fn imports_a_csv_after_a_preview_and_again_without_changes() {
    let dir = catalog("csv");
    let files = temp("csv-files");
    let csv = "Preisliste 2026;;;;\nHersteller;Modell;Aggregat;Leistung [kW];Netto;Bemerkung\nGrundfos;Magna3 32-80;PU;0,25;1'250.50;egal\nWilo;Stratos 40;PU;0,4;980;\n;ohne Hersteller;PU;;;\nWilo;Preisfehler;PU;;auf Anfrage;\n";
    let file = write_csv(&files, "preise.csv", csv);
    let req = ImportRequest { file: file.clone(), ..Default::default() };

    let p = ce::import_preview(Some(&dir), &req).unwrap();
    assert_eq!(p.kind, "tabelle");
    // die Kopfzeile wird hinter der Titelzeile gefunden, die Spalten nach ihren Titeln gelesen
    assert_eq!(p.header, 1);
    assert_eq!(p.headers[..3], ["Hersteller", "Modell", "Aggregat"]);
    assert_eq!(p.columns[0], "hersteller");
    assert_eq!(p.columns[1], "typ");
    assert_eq!(p.columns[2], "aggregat");
    assert_eq!(p.columns[4], "preis");
    assert_eq!(p.columns[3], "", "„Leistung“ ist ein Parameter des Typs und wird nach dem Titel gelesen");
    // eine Zeile ohne Hersteller ist ein Artikel wie jeder andere (der Katalog ist der Artikelstamm)
    assert_eq!((p.counts.new, p.counts.changed, p.counts.skipped), (3, 0, 1));
    assert_eq!(p.rows.len(), 4);
    assert_eq!(p.rows[0].outcome, "neu");
    assert_eq!(p.rows[2].outcome, "neu", "{:?}", p.rows[2]);
    assert!(p.rows[3].detail.contains("Preis"), "{:?}", p.rows[3]);
    assert!(p.meanings.iter().any(|m| m.key == "param:power_kw"));
    // die Vorschau schreibt nichts
    assert!(Catalog::open(&dir).products.is_empty());

    let done = ce::import_apply(Some(&dir), &req).unwrap();
    assert_eq!((done.added, done.updated, done.skipped), (3, 0, 1), "{}", done.message);
    let cat = Catalog::open(&dir);
    let m = cat.product("prod.grundfos-magna3-32-80").unwrap();
    assert_eq!(m.price, Some(1250.5));
    assert_eq!(m.data.get("power_kw").map(String::as_str), Some("0,25"));
    assert_eq!(m.aggregate_type, "aggr.pu");

    // dieselbe Liste nochmal: nichts ändert sich; neuer Preis: genau dieses Feld
    let again = ce::import_preview(Some(&dir), &req).unwrap();
    assert_eq!((again.counts.new, again.counts.changed, again.counts.unchanged), (0, 0, 3));
    let file2 = write_csv(&files, "preise2.csv", &csv.replace("980", "999"));
    let changed = ce::import_preview(Some(&dir), &ImportRequest { file: file2.clone(), ..Default::default() }).unwrap();
    assert_eq!(changed.counts.changed, 1);
    assert_eq!(changed.rows[1].detail, "Preis");
    let done2 = ce::import_apply(Some(&dir), &ImportRequest { file: file2, ..Default::default() }).unwrap();
    assert_eq!((done2.added, done2.updated), (0, 1));
    assert_eq!(Catalog::open(&dir).product("prod.wilo-stratos-40").unwrap().price, Some(999.0));
}

#[test]
fn the_column_assignment_of_the_dialog_wins_over_the_titles() {
    let dir = catalog("map");
    let files = temp("map-files");
    // Spaltentitel, die niemand erkennt; Typ steht ohne Aggregatspalte, der Code kommt aus der Vorgabe
    let file = write_csv(&files, "komisch.csv", "Firma;Bezeichnung;P2;Preis EUR\nGrundfos;Magna3;0,25;100\nWilo;Stratos;0,4;200\n");
    let auto = ce::import_preview(Some(&dir), &ImportRequest { file: file.clone(), default_code: "PU".into(), ..Default::default() }).unwrap();
    assert_eq!(auto.counts.skipped, 2, "ohne Zuordnung fehlen Hersteller und Typ");
    let cols = BTreeMap::from([(0, "hersteller".to_string()), (1, "typ".to_string()), (2, "param:power_kw".to_string()), (3, "preis".to_string())]);
    let req = ImportRequest { file, default_code: "PU".into(), columns: Some(cols), ..Default::default() };
    let p = ce::import_preview(Some(&dir), &req).unwrap();
    assert_eq!((p.counts.new, p.counts.skipped), (2, 0), "{:?}", p.rows);
    assert_eq!(p.columns, ["hersteller", "typ", "param:power_kw", "preis"]);
    ce::import_apply(Some(&dir), &req).unwrap();
    let cat = Catalog::open(&dir);
    let p = cat.product("prod.wilo-stratos").unwrap();
    assert_eq!((p.price, p.data.get("power_kw").map(String::as_str)), (Some(200.0), Some("0,4")));
    // eine Spalte ignorieren
    let skip = BTreeMap::from([(0, "hersteller".to_string()), (1, "typ".to_string()), (2, "skip".to_string()), (3, "skip".to_string())]);
    let q = ce::import_preview(Some(&dir), &ImportRequest { file: req.file.clone(), default_code: "PU".into(), columns: Some(skip), ..Default::default() }).unwrap();
    assert_eq!(q.counts.changed, 0, "die ignorierten Spalten ändern nichts");
}

const BMECAT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<BMECAT version="2005" xmlns="http://www.bmecat.org/bmecat/2005">
  <HEADER><SUPPLIER><SUPPLIER_NAME>Siemens Schweiz</SUPPLIER_NAME></SUPPLIER></HEADER>
  <T_NEW_CATALOG>
    <PRODUCT>
      <SUPPLIER_PID>BPZ:QAE2120.010</SUPPLIER_PID>
      <PRODUCT_DETAILS><DESCRIPTION_SHORT>Anlegefühler Pt1000</DESCRIPTION_SHORT><MANUFACTURER_TYPE_DESCR>QAE2120.010</MANUFACTURER_TYPE_DESCR><MANUFACTURER_NAME>Siemens</MANUFACTURER_NAME></PRODUCT_DETAILS>
      <PRODUCT_FEATURES>
        <REFERENCE_FEATURE_SYSTEM_NAME>ETIM-7.0</REFERENCE_FEATURE_SYSTEM_NAME>
        <REFERENCE_FEATURE_GROUP_ID>EC001234</REFERENCE_FEATURE_GROUP_ID>
        <FEATURE><FNAME>EF000300</FNAME><FVALUE>24</FVALUE><FUNIT>V</FUNIT></FEATURE>
      </PRODUCT_FEATURES>
    </PRODUCT>
    <PRODUCT>
      <SUPPLIER_PID>X-2</SUPPLIER_PID>
    </PRODUCT>
  </T_NEW_CATALOG>
</BMECAT>"#;

#[test]
fn imports_bmecat_with_the_etim_assignment_of_the_company() {
    let dir = catalog("bme");
    let files = temp("bme-files");
    // die Zuordnung der Firma: EF000300 ist die Speisung
    let map = kxcatalog::etim::EtimMap { rules: vec![kxcatalog::etim::Rule { class: String::new(), feature: "EF000300".into(), target: "supply".into(), values: BTreeMap::new(), with_unit: true }] };
    map.save(&dir).unwrap();
    let file = write_csv(&files, "siemens.xml", BMECAT);
    let req = ImportRequest { file: file.clone(), type_id: "aggr.pu".into(), apply_map: true, ..Default::default() };
    let p = ce::import_preview(Some(&dir), &req).unwrap();
    assert_eq!((p.kind.as_str(), p.articles, p.counts.new), ("bmecat", 2, 2));
    assert!(p.rows[0].detail.contains("EC001234"), "{:?}", p.rows[0]);
    assert!(Catalog::open(&dir).products.is_empty(), "die Vorschau schreibt nichts");
    // ein Typ, den es nicht gibt: Fehler mit Hinweis (ohne Typ: Elektroartikel)
    assert!(ce::import_apply(Some(&dir), &ImportRequest { type_id: "gibt-es-nicht".into(), ..req.clone() }).unwrap_err().contains("Aggregattyp"));

    let done = ce::import_apply(Some(&dir), &req).unwrap();
    assert_eq!((done.added, done.updated, done.unchanged), (2, 0, 0), "{}", done.message);
    let cat = Catalog::open(&dir);
    let a = cat.product("prod.siemens-qae2120-010").unwrap();
    assert_eq!((a.etim.as_str(), a.article_no.as_str(), a.features.len()), ("EC001234", "BPZ:QAE2120.010", 1));
    assert_eq!(a.connection.as_ref().unwrap().supply, "24 V");
    assert_eq!(a.meta.status, Status::Draft);
    // noch einmal: nichts Neues
    let p2 = ce::import_preview(Some(&dir), &req).unwrap();
    assert_eq!((p2.counts.new, p2.counts.changed, p2.counts.unchanged), (0, 0, 2));
    // was jemand eingetragen hat, bleibt
    let mut mine = ce::input_of(Catalog::open(&dir).product("prod.siemens-qae2120-010").unwrap());
    mine.supply = "230 V".into();
    ce::save_product(Some(&dir), &mine).unwrap();
    ce::import_apply(Some(&dir), &req).unwrap();
    assert_eq!(Catalog::open(&dir).product("prod.siemens-qae2120-010").unwrap().connection.as_ref().unwrap().supply, "230 V");
    // freigegeben importieren
    let other = catalog("bme-release");
    let r = ce::import_apply(Some(&other), &ImportRequest { release: true, apply_map: false, ..req }).unwrap();
    assert_eq!(r.added, 2);
    assert_eq!(Catalog::open(&other).products[0].meta.status, Status::Released);
    // keine BMEcat-Datei
    let bad = write_csv(&files, "kaputt.xml", "<foo/>");
    assert!(ce::import_preview(Some(&dir), &ImportRequest { file: bad, type_id: "aggr.pu".into(), ..Default::default() }).is_err());
    assert!(ce::import_preview(Some(&dir), &ImportRequest { file: files.join("gibt-es-nicht.csv").display().to_string(), ..Default::default() }).unwrap_err().contains("nicht lesbar"));
}

#[test]
fn exports_a_csv_that_reads_back_without_changes() {
    let dir = catalog("export");
    ce::save_product(Some(&dir), &pump("Grundfos", "Magna3 32-80")).unwrap();
    let mut w = pump("Wilo", "Stratos; mit \"Strichpunkt\"");
    w.price = None;
    ce::save_product(Some(&dir), &w).unwrap();
    let files = temp("export-files");
    let file = files.join("katalog.csv");
    assert_eq!(ce::export_csv(Some(&dir), &file, "", None, false).unwrap(), 2);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with('\u{feff}'), "UTF-8 mit BOM für Excel");
    assert!(text.lines().next().unwrap().contains("Hersteller;Typ;Aggregat;Artikel-Nr."));
    assert!(text.contains("\"Stratos; mit \"\"Strichpunkt\"\"\""), "{text}");
    // nur nach Suche
    assert_eq!(ce::export_csv(Some(&dir), &file, "wilo", None, false).unwrap(), 1);
    // wieder einlesen: alles unverändert
    ce::export_csv(Some(&dir), &file, "", None, false).unwrap();
    let p = ce::import_preview(Some(&dir), &ImportRequest { file: file.display().to_string(), ..Default::default() }).unwrap();
    assert_eq!((p.counts.new, p.counts.changed, p.counts.unchanged, p.counts.skipped), (0, 0, 2, 0), "{:?}", p.rows);
}

#[test]
fn the_command_does_everything_by_text() {
    let proj = work_copy("cmd");
    let mut w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let dir = catalog("cmd");
    let files = temp("cmd-files");
    let k = format!("katalog={}", dir.display());
    let run = |w: &mut Workspace, a: &str| exec_arg(w, "cat.edit", Some(&format!("{k};{a}")));

    let r = run(&mut w, "aktion=anlegen;hersteller=Grundfos;typ=Alpha 25-60;aggregat=PU;preis=312,50;daten=power_kw:0,06|voltage_v:230;signal=Kontakt;klemmen=L,N,PE");
    assert!(r.ok, "{}", r.message);
    let cat = Catalog::open(&dir);
    let p = cat.product("prod.grundfos-alpha-25-60").unwrap();
    assert_eq!((p.price, p.data.len(), p.connection.as_ref().unwrap().terminals.len()), (Some(312.5), 2, 3));

    let r = run(&mut w, "aktion=aendern;id=prod.grundfos-alpha-25-60;preis=300;lieferant=Elkom");
    assert!(r.ok, "{}", r.message);
    let p = Catalog::open(&dir).product("prod.grundfos-alpha-25-60").cloned().unwrap();
    assert_eq!((p.price, p.supplier.as_str(), p.meta.version, p.data.len()), (Some(300.0), "Elkom", 2, 2), "Felder, die nicht genannt sind, bleiben");

    let r = run(&mut w, "aktion=liste;suche=alpha");
    assert!(r.ok && r.message.contains("Grundfos Alpha"), "{}", r.message);

    let r = run(&mut w, "aktion=status;id=prod.grundfos-alpha-25-60;status=freigegeben");
    assert!(r.ok, "{}", r.message);
    let r = run(&mut w, "aktion=loeschen;id=prod.grundfos-alpha-25-60;endgueltig=ja");
    assert!(!r.ok && r.message.contains("Entwurf"), "{}", r.message);
    let r = run(&mut w, "aktion=loeschen;id=prod.grundfos-alpha-25-60");
    assert!(r.ok && r.message.contains("abgekündigt"), "{}", r.message);

    // Export und Import mit Vorschau
    let csv = files.join("k.csv").display().to_string();
    let r = run(&mut w, &format!("aktion=export;datei={csv};abgekuendigt=ja"));
    assert!(r.ok && r.message.starts_with("1 Produkte"), "{}", r.message);
    let r = run(&mut w, &format!("aktion=import;datei={csv}"));
    assert!(r.ok && r.message.contains("0 neu") && r.message.contains("anwenden=ja"), "{}", r.message);

    // Fehler bleiben Meldungen, der Kern ändert nichts am Schema
    let before = w.doc.gen;
    assert!(!run(&mut w, "aktion=aendern;id=gibt-es-nicht").ok);
    assert!(!run(&mut w, "aktion=anlegen;hersteller=A;typ=B;aggregat=ZZ").ok);
    assert!(!run(&mut w, "aktion=quatsch").ok);
    assert!(!run(&mut w, "aktion=anlegen;hersteller=A;typ=B;aggregat=PU;preis=viel").ok);
    assert_eq!(w.doc.gen, before);
    assert!(!w.flags().dirty, "Katalogpflege ändert das Schema nicht");
    assert!(kxcore::commands::spec("cat.edit").is_some());
}

#[test]
fn reads_the_json_the_window_sends() {
    // Spaltennummern kommen als Schlüssel eines JSON-Objekts, der Stand als null
    let req: ImportRequest = serde_json::from_value(serde_json::json!({"file": "x.csv", "sheet": 0, "header": null, "columns": {"0": "hersteller", "3": "param:power_kw"}, "default_code": "PU", "type_id": "", "release": false, "apply_map": true})).unwrap();
    let c = req.columns.unwrap();
    assert_eq!((c[&0].as_str(), c[&3].as_str(), req.header), ("hersteller", "param:power_kw", None));
    let p: ProductInput =
        serde_json::from_value(serde_json::json!({"id": "", "version": null, "maker": "A", "typ": "B", "aggregate_type": "aggr.pu", "price": null, "data": {"power_kw": "1"}, "status": "released"}))
            .unwrap();
    assert_eq!((p.version, p.status, p.price), (None, Some(Status::Released), None));
    // die Antwort an das Fenster
    let dir = catalog("json");
    let list = serde_json::to_value(ce::list(Some(&dir), "pumpe", None, false)).unwrap();
    assert_eq!(list["types"][0]["code"], "PU");
    assert_eq!(list["types"][0]["status"], "draft");
}

#[test]
fn a_changed_price_list_requires_a_fresh_preview_before_writing() {
    let t = kxtest::Temp::new("preview-changed");
    let file = t.path().join("supplier.csv");
    let dir = t.path().join("catalog");
    std::fs::write(&file, "Typ;Preis\nA;10\n").unwrap();
    let mut req = ImportRequest { file: file.display().to_string(), ..Default::default() };
    req.preview_id = Some(ce::import_preview(Some(&dir), &req).unwrap().preview_id);
    std::fs::write(&file, "Typ;Preis\nA;99\n").unwrap();
    assert!(ce::import_apply(Some(&dir), &req).unwrap_err().contains("Vorschau"));
    assert!(!dir.exists());
}

#[test]
fn a_concurrent_import_invalidates_the_preview_even_if_the_file_is_unchanged() {
    let t = kxtest::Temp::new("preview-catalog-changed");
    let file = t.path().join("supplier.csv");
    let dir = t.path().join("catalog");
    std::fs::write(&file, "Hersteller;Typ;Preis\nABB;A;10\n").unwrap();
    let mut req = ImportRequest { file: file.display().to_string(), ..Default::default() };
    req.preview_id = Some(ce::import_preview(Some(&dir), &req).unwrap().preview_id);
    ce::import_apply(Some(&dir), &req).unwrap();
    assert!(ce::import_apply(Some(&dir), &req).unwrap_err().contains("Vorschau"));
    let cat = kxcatalog::Catalog::open(&dir);
    assert_eq!(cat.products.len(), 1);
    assert_eq!(cat.products[0].meta.version, 1);
}
