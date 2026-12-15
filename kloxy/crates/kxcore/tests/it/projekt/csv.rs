//! CSV exports never write cells a spreadsheet would read as a formula, and read back unchanged.

use kxcatalog::Author;
use kxcatalog::Catalog;
use kxcore::catalog_edit as ce;
use kxcore::catalog_edit::ImportRequest;
use kxcore::catalog_edit::ProductInput;
use kxcore::projdata;
use kxcore::Workspace;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("review-fixes2-{tag}"))
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kxcore-rf2-t-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn assert_no_formula_cells(text: &str, what: &str) -> usize {
    let mut guarded = 0;
    for line in text.lines() {
        for c in line.split(';') {
            let c = c.trim_matches('"').trim_start_matches('\u{feff}');
            guarded += c.starts_with("'-") as usize;
            assert!(!c.starts_with(['=', '+', '@']) && (!c.starts_with('-') || c.replace(',', ".").parse::<f64>().is_ok()), "{what}: Zelle {c:?} wäre eine Formel");
        }
    }
    guarded
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

/// Zellen einer CSV (einfach: ohne Anführungszeichen mit Strichpunkt darin).
fn cells(csv: &str) -> Vec<String> {
    csv.trim_start_matches('\u{feff}').lines().flat_map(|l| l.split(';').map(|c| c.trim_matches('"').to_string()).collect::<Vec<_>>()).collect()
}

fn assert_no_formula(csv: &str, what: &str) {
    for c in cells(csv) {
        let numeric = c.replace(',', ".").parse::<f64>().is_ok();
        assert!(!c.starts_with(['=', '+', '@', '\t', '\r']) && (!c.starts_with('-') || numeric), "{what}: Zelle {c:?} wäre eine Formel");
    }
}

#[test]
fn csv_cells_that_excel_would_read_as_formulas_are_protected_and_come_back_unchanged() {
    use kxcatalog::pricelist::{guard_cell, unguard_cell};
    assert_eq!(guard_cell("-K1"), "'-K1");
    assert_eq!(guard_cell("=H12"), "'=H12");
    assert_eq!(guard_cell("+41 79"), "'+41 79");
    assert_eq!(guard_cell("@SUM(A1)"), "'@SUM(A1)");
    assert_eq!(guard_cell("-5.00"), "-5.00", "reine Zahlen bleiben");
    assert_eq!(guard_cell("K1"), "K1");
    assert_eq!(unguard_cell("'-K1"), "-K1");
    assert_eq!(unguard_cell("'Hallo"), "'Hallo", "ein gewöhnlicher Apostroph bleibt");
    // Artikel als CSV: geschützt, und der Import liest dieselben Werte zurück
    let adir = temp("csv-formula-artikel");
    let asrc = kxcore::articles::ArtSources { company_dir: Some(adir.clone()), catalog_dir: Some(adir.join("Katalog")), ..Default::default() };
    let it = kxdocs::articles::article_add(&asrc.paths(), "+Maker", "-K1").unwrap();
    use kxdocs::articles::{ArtField as F, ArtOrigin::Katalog};
    for (f, v) in [(F::Supplier, "=cmd|calc!A0"), (F::Name, "@Name"), (F::Note, "-"), (F::Price, "12.50")] {
        kxdocs::articles::article_set(&asrc.paths(), Katalog, &it.id, 0, f, v).unwrap();
    }
    let csv = adir.join("artikel.csv");
    kxdocs::articles::article_export(&asrc.paths(), &[], &csv).unwrap();
    let text = std::fs::read_to_string(&csv).unwrap();
    assert_no_formula_cells(&text, "Artikel");
    assert!(text.contains("'-K1") && text.contains("'=cmd"), "{text}");
    let req = kxcore::catalog_edit::ImportRequest { file: csv.display().to_string(), ..Default::default() };
    let p = kxcore::catalog_edit::import_preview(Some(&adir.join("Katalog")), &req).unwrap();
    assert_eq!((p.counts.new, p.counts.changed, p.counts.unchanged), (0, 0, 1), "{:?}", p.rows);
    // Auswertungen und E/A-Liste: keine Zelle beginnt mit = + - @ (ausser Zahlen)
    let proj = work_copy("csv-formula");
    let mut w = Workspace::open(proj.path());
    let src = kxcore::articles::ArtSources { company_dir: Some(temp("csv-formula-firma")), ..Default::default() };
    let out = temp("csv-formula-aus");
    let mut guarded = 0;
    for k in kxdocs::evaluations::eval_kinds() {
        let f = out.join(format!("{}.csv", k.id));
        w.doc.eval_export_csv(k.id, &f, &src).unwrap();
        guarded += assert_no_formula_cells(&std::fs::read_to_string(&f).unwrap(), k.id);
    }
    assert!(guarded > 0, "die Kennzeichen mit „-“ sind geschützt");
    let io = out.join("io.csv");
    w.doc.io_export(&io).unwrap();
    assert_no_formula_cells(&std::fs::read_to_string(&io).unwrap(), "E/A-Liste");
}

#[test]
fn catalog_export_protects_formula_cells_and_reads_back_unchanged() {
    let dir = temp("cat-csv").join("Katalog");
    Catalog::init_with_seed(&dir, &Author("Test".into())).unwrap();
    let input = ProductInput {
        maker: "=Cmd|calc".into(),
        typ: "-K1 Pumpe".into(),
        aggregate_type: "aggr.pu".into(),
        article_no: "@SUM(A1)".into(),
        supplier: "+41 79".into(),
        price: Some(-12.5),
        data: BTreeMap::from([("power_kw".to_string(), "0,25".to_string())]),
        ..Default::default()
    };
    ce::save_product(Some(&dir), &input).unwrap();
    let file = temp("cat-csv-out").join("katalog.csv");
    assert_eq!(ce::export_csv(Some(&dir), &file, "", None, false).unwrap(), 1);
    let text = std::fs::read_to_string(&file).unwrap();
    assert_no_formula(&text, "Katalog");
    assert!(text.contains("'=Cmd|calc") && text.contains("'-K1 Pumpe") && text.contains("'@SUM(A1)") && text.contains("'+41 79"), "{text}");
    assert!(text.contains("-12.50"), "reine Zahlen bleiben ohne Apostroph: {text}");
    // Tabulator am Anfang (Excel: Formel) ist ebenfalls geschützt
    assert_eq!(kxcatalog::pricelist::csv_field("\t=1+1"), "'\t=1+1");
    assert_eq!(kxcatalog::pricelist::unguard_cell("'\t=1+1"), "\t=1+1");
    // zurück: nichts hat sich geändert, und es ist kein Apostroph in den Daten gelandet
    let p = ce::import_preview(Some(&dir), &ImportRequest { file: file.display().to_string(), ..Default::default() }).unwrap();
    assert_eq!((p.counts.new, p.counts.changed, p.counts.unchanged, p.counts.skipped), (0, 0, 1, 0), "{:?}", p.rows);
    ce::import_apply(Some(&dir), &ImportRequest { file: file.display().to_string(), ..Default::default() }).unwrap();
    let cat = Catalog::open(&dir);
    assert!(
        cat.products.iter().all(|p| !p.maker.starts_with('\'') && !p.typ.starts_with('\'') && !p.article_no.starts_with('\'') && !p.supplier.starts_with('\'')),
        "{:?}",
        cat.products.iter().map(|p| (&p.maker, &p.typ)).collect::<Vec<_>>()
    );
    assert_eq!(cat.products.len(), 1);
}

#[test]
fn translation_csv_protects_formula_cells() {
    let (mut w, _p) = open("tr-csv");
    // ein Text mit „=“ am Anfang, wie ein Betriebsmittel-Kennzeichen mit Anlage
    super::apply_edit(&mut w, 102, |sheet| kxmodel::edit::Edit::AddText { sheet, at: [300.0, 300.0], text: "=L01.KL01".into(), size: 3.5 });
    let dir = temp("tr-csv-dir");
    // Sprache, die Excel als Formel läse
    let table = dir.join("Texte_zz.txt");
    std::fs::write(&table, "=HYPERLINK(\"http://x\")\n\n*Datum\n>-Date\n").unwrap();
    let csv = dir.join("fehlend.csv");
    let r = projdata::proj_translate(&mut w, Some(&format!("sprache={};aktion=fehlend;ziel={}", table.display(), csv.display())));
    assert!(r.ok, "{}", r.message);
    let text = std::fs::read_to_string(&csv).unwrap();
    assert_no_formula(&text, "Übersetzung");
    assert!(text.contains("Deutsch;\"'=HYPERLINK"), "{text}");
    assert!(text.contains("\n'=L"), "Texte mit „=“ am Anfang (Betriebsmittel-Kennzeichen) sind geschützt: {text}");
}
