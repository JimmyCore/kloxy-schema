//! Tests der Auswertungen (Modul `evaluations`): die neun Tabellen mit CSV, Bauteilliste je Schrank mit Preisen und als
//! Tabellenblatt, Befehl `eval.list`, `list_data`/`list_write` für „bauteile“. Läuft auf einer Kopie des Beispielprojekts
//! (Blatt 18 Schaltschrank, 20 Klemmenplan, 21 Kabelliste, 22 Stückliste, 23 Geräteliste); Preise in einem Temp-Ordner.

use kxcore::articles::ArtSources;
use kxcore::{exec_arg, Workspace};
use kxdocs::articles::{self, ArtField, ArtOrigin};
use kxdocs::evaluations::eval_kinds;
use std::path::PathBuf;

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("evaluations-{tag}"))
}

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kxcore-ev-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open_ewf(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

fn pages(w: &Workspace) -> Vec<i64> {
    w.doc.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect()
}

#[test]
fn every_evaluation_is_a_table_with_a_header_and_rows() {
    let (mut w, _p) = open("all");
    let src = ArtSources { company_dir: Some(temp("all-firma")), ..Default::default() };
    let kinds = eval_kinds();
    assert_eq!(kinds.len(), 9);
    for k in &kinds {
        let d = w.doc.eval_data(k.id, &src).unwrap_or_else(|e| panic!("{}: {e}", k.id));
        assert!(!d.headers.is_empty(), "{}", k.id);
        assert!(d.rows.iter().all(|r| r.len() == d.headers.len()), "{}: Zeilen so breit wie der Kopf", k.id);
        assert_eq!(d.kind, k.id);
        // Datenpunkte: im Beispiel sind keine Steuergeräte benannt, alles andere hat Zeilen
        if k.id != "datenpunkte" {
            assert!(!d.rows.is_empty(), "{}", k.id);
        }
    }
    // Spalten wie im alten Programm
    let adern = w.doc.eval_data("adern", &src).unwrap();
    assert_eq!(adern.headers, ["Kabel", "Typ", "Querschnitt", "Ader", "Farbe", "Von", "Nach", "Potential", "Blatt"]);
    assert!(adern.rows.iter().any(|r| !r[4].is_empty()), "Farben");
    let verb = w.doc.eval_data("verbindungen", &src).unwrap();
    assert_eq!(verb.headers, ["Blatt", "Nr.", "Potential", "Von", "Nach", "Adern"]);
    assert!(w.doc.eval_data("gibtsnicht", &src).is_err());
}

/// Reiter «Listen» (Auswertungen darin): jede Art des Reiters liefert eine Tabelle, die Auswertungen ohne
/// Listenblatt dieselbe wie `eval_data`; CSV und Excel schreiben sie auch.
#[test]
fn the_lists_tab_shows_lists_and_evaluations_alike() {
    let (mut w, _p) = open("tab");
    let src = ArtSources::default();
    for k in ["stueck", "geraete", "klemmen", "kabel", "adern", "verbindungen", "eingabe", "datenpunkte", "anlagen", "bauteile"] {
        let d = w.doc.table_data(k).unwrap_or_else(|e| panic!("{k}: {e}"));
        assert!(!d.headers.is_empty() && d.rows.iter().all(|r| r.len() == d.headers.len()), "{k}");
    }
    for k in ["adern", "verbindungen", "datenpunkte"] {
        assert_eq!(w.doc.table_data(k).unwrap().rows, w.doc.eval_data(k, &src).unwrap().rows, "{k}");
    }
    assert!(w.doc.table_data("gibtsnicht").is_err());
    let out = temp("tab-aus");
    let n = w.doc.list_export_csv("verbindungen", &out.join("v.csv")).unwrap();
    assert_eq!(n, w.doc.eval_data("verbindungen", &src).unwrap().rows.len());
    assert!(w.doc.list_export_xlsx(&["adern".into(), "klemmen".into()], &out.join("l.xlsx")).unwrap() > 0);
}

#[test]
fn the_five_csv_exports_and_the_others_are_written_for_excel() {
    let (mut w, _p) = open("csv");
    let src = ArtSources { company_dir: Some(temp("csv-firma")), ..Default::default() };
    let out = temp("csv-aus");
    for k in eval_kinds() {
        let f = out.join(format!("{}.csv", k.id));
        let n = w.doc.eval_export_csv(k.id, &f, &src).unwrap();
        let t = std::fs::read_to_string(&f).unwrap();
        assert!(t.starts_with('\u{feff}'), "{}: BOM", k.id);
        assert_eq!(t.lines().count(), n + 1, "{}: Kopf plus Zeilen", k.id);
        assert!(t.lines().all(|l| !l.is_empty()) && t.contains("\r\n"));
    }
    // der Export ändert das Schema nicht; ein nicht schreibbares Ziel ist ein Fehler
    assert!(!w.flags().can_undo && !w.doc.session.as_ref().unwrap().is_dirty());
    assert!(w.doc.eval_export_csv("adern", &out.join("kein-ordner").join("x.csv"), &src).is_err());
}

#[test]
fn parts_per_cabinet_take_prices_from_the_company_list() {
    let (mut w, _p) = open("parts");
    let dir = temp("parts-firma");
    let src = ArtSources { company_dir: Some(dir.clone()), catalog_dir: Some(dir.join("Katalog")), ..Default::default() };
    let ov = w.doc.parts_overview(&src).unwrap();
    assert_eq!(ov.price_entries, 0);
    assert!(ov.articles > 0, "Artikeldaten der Hersteller");
    let cab = ov.cabinets.iter().find(|c| c.cabinet == "TZ01").expect("Schrank +TZ01");
    assert_eq!(cab.label, "+TZ01");
    let q: usize = cab.parts.iter().map(|p| p.qty).sum();
    assert!(q >= 5 && cab.parts.len() >= 3);
    let (m0, t0) = (cab.missing_price, cab.total_price);
    assert!(m0 > 0, "ohne Firmenliste fehlen Preise");
    // Preis für einen Typ des Schranks: die Summe steigt um Anzahl x Preis, ein Preis weniger fehlt
    let part = cab.parts.iter().find(|p| p.price.is_none() && !p.typ.is_empty()).expect("ein Typ ohne Preis");
    let (typ, qty) = (part.typ.clone(), part.qty);
    let it = articles::article_add(&src.paths(), "", &typ).unwrap();
    for (f, v) in [(ArtField::Price, "100"), (ArtField::Supplier, "Elektro AG"), (ArtField::ArticleNo, "4711")] {
        articles::article_set(&src.paths(), ArtOrigin::Katalog, &it.id, 0, f, v).unwrap();
    }
    let ov2 = w.doc.parts_overview(&src).unwrap();
    assert_eq!(ov2.price_entries, 1);
    let cab2 = ov2.cabinets.iter().find(|c| c.cabinet == "TZ01").unwrap();
    let p2 = cab2.parts.iter().find(|p| p.typ == typ).unwrap();
    assert_eq!((p2.price, p2.total, p2.supplier.as_str()), (Some(100.0), Some(100.0 * qty as f64), "Elektro AG"));
    assert_eq!(cab2.missing_price, m0 - 1);
    assert!((cab2.total_price - (t0 + 100.0 * qty as f64)).abs() < 1e-6);
    // Tabelle: eine Summenzeile je Schrank, Summe stimmt
    let d = w.doc.eval_data("bauteile", &src).unwrap();
    let sum = d.rows.iter().find(|r| r[0] == "+TZ01" && r[2] == "Summe").unwrap();
    assert_eq!(sum[7], format!("{:.2}", cab2.total_price));
    let row = d.rows.iter().find(|r| r[2] == typ).unwrap();
    assert_eq!(row.last().unwrap(), "4711", "Stückliste mit Artikelnummer");
    assert_eq!(d.rows.iter().filter(|r| r[2] == "Summe").count(), ov2.cabinets.len());
}

#[test]
fn the_parts_list_is_written_as_a_table_sheet_in_one_step_and_replaced_next_time() {
    let (mut w, _p) = open("sheet");
    let src = ArtSources { company_dir: Some(temp("sheet-firma")), ..Default::default() };
    let n0 = pages(&w).len();
    let o = w.parts_write_sheet(&src).unwrap();
    assert!(o.message.contains("Bauteilliste"), "{}", o.message);
    assert!(!o.pages.is_empty() && o.rows > 0);
    assert_eq!(pages(&w).len(), n0 + o.pages.len());
    assert!(w.flags().can_undo);
    // das Blatt steht in den Listenblättern als Tabelle
    let ov = w.doc.list_overview();
    assert!(ov.sheets.iter().any(|s| s.kind == "bauteile" && s.how == "tabelle"), "{:?}", ov.sheets.iter().map(|s| (&s.kind, s.page)).collect::<Vec<_>>());
    // erneut schreiben ersetzt das Blatt
    let o2 = w.parts_write_sheet(&src).unwrap();
    assert_eq!(pages(&w).len(), n0 + o.pages.len());
    assert_eq!(o2.pages, o.pages);
    assert!(w.undo() && w.undo());
    assert_eq!(pages(&w).len(), n0);
    assert!(!w.flags().can_undo);
    // über die Listen: Daten und Tabellenblatt der Art „bauteile“
    let d = w.doc.list_data("bauteile").unwrap();
    assert_eq!(d.kind, "bauteile");
    assert!(kxdocs::lists::list_kinds().iter().any(|k| k.id == "bauteile" && k.has_data));
    let r = w.list_write("bauteile");
    assert!(r.is_ok(), "{:?}", r.err());
}

#[test]
fn the_command_shows_exports_and_writes() {
    let (mut w, _p) = open("cmd");
    let out = temp("cmd-aus");
    let r = exec_arg(&mut w, "eval.list", None);
    assert!(r.ok && r.message.contains("Kabelliste (Adern)"), "{}", r.message);
    let r = exec_arg(&mut w, "eval.list", Some("art=adern"));
    assert!(r.ok && r.message.contains("Zeilen"), "{}", r.message);
    let f = out.join("a.csv");
    let r = exec_arg(&mut w, "eval.list", Some(&format!("art=klemmen;csv={}", f.display())));
    assert!(r.ok && f.is_file(), "{}", r.message);
    let r = exec_arg(&mut w, "eval.list", Some("art=gibtsnicht"));
    assert!(!r.ok);
    // every list with a definition is a table sheet, one undo step; a list object is none
    let r = exec_arg(&mut w, "eval.list", Some("art=adern;blatt=ja"));
    assert!(r.ok && r.message.contains("Kabelliste (Adern) auf Blatt") && !r.changed.is_empty(), "{}", r.message);
    assert!(w.undo() && !w.flags().can_undo);
    let r = exec_arg(&mut w, "eval.list", Some("art=klemmen;blatt=ja"));
    assert!(!r.ok && r.message.contains("Listenobjekt"), "{}", r.message);
    // Excel and PDF from the same definition
    let (xlsx, pdf) = (out.join("a.xlsx"), out.join("a.pdf"));
    let r = exec_arg(&mut w, "eval.list", Some(&format!("art=adern;xlsx={}", xlsx.display())));
    assert!(r.ok && xlsx.is_file(), "{}", r.message);
    let r2 = exec_arg(&mut w, "eval.list", Some(&format!("art=adern;pdf={}", pdf.display())));
    assert!(r2.ok && r2.message == r.message.replace("a.xlsx", "a.pdf") && std::fs::read(&pdf).unwrap().starts_with(b"%PDF"), "{} / {}", r.message, r2.message);
    let r = exec_arg(&mut w, "eval.list", Some(&format!("art=bauteile;blatt=ja;firma={}", temp("cmd-firma").display())));
    assert!(r.ok && !r.changed.is_empty(), "{}", r.message);
    assert!(w.undo());
    assert!(!w.flags().can_undo);
}
