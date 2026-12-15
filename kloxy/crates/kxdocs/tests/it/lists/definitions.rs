//! List definitions: the shipped lists are data on one engine and give the rows of today's lists.

use kxdocs::articles::ArtPaths;
use kxdocs::evaluations::eval_data;
use kxdocs::lists::{self as li, ListDef, Sources};
use kxewf::session::Session;
use kxsdk::project::sidecar::KProject;

fn open(tag: &str) -> (kxtest::Projekt, Session, Option<KProject>) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    let plant = KProject::load(p.path());
    (p, s, plant)
}

/// A shipped list straight from its definition.
fn list(s: &mut Session, plant: Option<&KProject>, src: &ArtPaths, def: &ListDef) -> li::ListData {
    let pot = s.potentials().unwrap();
    li::list(s, Some(&pot), Sources { plant, articles: src, project: None, channels: None, schematic: None }, def).unwrap_or_else(|e| panic!("{}: {e}", def.id))
}

/// EWF article data and an empty article master, so the parts list has prices, widths and masses.
fn articles(t: &kxtest::Temp) -> ArtPaths {
    ArtPaths { articles: Some(kxtest::vendor("MacSchema_Data/Artikeldaten")), catalog: t.join("Katalog"), company: t.path().to_path_buf() }
}

/// Today's lists whose order follows the internal ids of the register: the definitions sort by tag instead.
const ORDER_BY_ID: &[&str] = &["geraete", "kabel"];

/// Lists without rows in the sample: today's data point search finds no controller with channel pins there, and the
/// project articles live in a project file the sample list run does not read.
const EMPTY: &[&str] = &["eingabe", "datenpunkte", "projektartikel"];

/// Rows, references and editable columns of each list on the sample as the lists gave them before they became
/// definitions.
fn reference() -> serde_json::Map<String, serde_json::Value> {
    serde_json::from_str(include_str!("mehrzweckhalle-lists.json")).expect("reference rows")
}

#[test]
fn every_shipped_definition_gives_the_rows_of_todays_list() {
    let (_p, mut s, plant) = open("kxdocs-listdef-parity");
    let t = kxtest::Temp::new("kxdocs-listdef-parity");
    let src = articles(&t);
    let reference = reference();
    let mut empty: Vec<&str> = Vec::new();
    for def in li::shipped() {
        let new = list(&mut s, plant.as_ref(), &src, def);
        assert!(new.rows.iter().all(|r| r.len() == new.headers.len()), "{}: every row has every column", def.id);
        // the contents list is a list object of the file; it had no table
        if def.id == "inhalt" {
            assert_eq!(new.rows.len(), s.page_nums().len(), "one row per sheet");
            continue;
        }
        let old = &reference[&def.id];
        let old_rows: Vec<Vec<String>> = serde_json::from_value(old["rows"].clone()).unwrap();
        let old_refs: Vec<li::RowRef> = serde_json::from_value(old["refs"].clone()).unwrap();
        if old_rows.is_empty() {
            empty.push(def.id.as_str());
        }
        // the lists with references compare them too; the evaluations had none
        let with_refs = !old_refs.is_empty();
        let pair = |rows: &[Vec<String>], refs: &[li::RowRef]| {
            let mut v: Vec<(Vec<String>, Option<li::RowRef>)> = rows.iter().enumerate().map(|(i, r)| (r.clone(), refs.get(i).cloned().filter(|_| with_refs))).collect();
            if ORDER_BY_ID.contains(&def.id.as_str()) {
                v.sort_by(|a, b| a.0.cmp(&b.0));
            }
            v
        };
        let (a, b) = (pair(&new.rows, &new.refs), pair(&old_rows, &old_refs));
        for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
            assert_eq!(x, y, "{}: row {i}", def.id);
        }
        assert_eq!(a.len(), b.len(), "{}: number of rows", def.id);
        if with_refs {
            let old_edit: Vec<Option<li::ListField>> = serde_json::from_value(old["edit"].clone()).unwrap();
            assert_eq!(new.edit, old_edit, "{}: editable columns", def.id);
        }
    }
    assert_eq!(empty, EMPTY, "lists without rows in the sample");
}

#[test]
fn the_lists_of_the_workspace_are_the_definitions() {
    let (_p, mut s, plant) = open("kxdocs-listdef-calls");
    let t = kxtest::Temp::new("kxdocs-listdef-calls");
    let src = articles(&t);
    for def in li::shipped().iter().filter(|d| d.id != "inhalt") {
        let new = list(&mut s, plant.as_ref(), &src, def);
        let via = li::data(&mut s, plant.as_ref(), &def.id, &src).or_else(|_| eval_data(&mut s, plant.as_ref(), &def.id, &src)).unwrap_or_else(|e| panic!("{}: {e}", def.id));
        assert_eq!((via.rows, via.headers), (new.rows, new.headers), "{}", def.id);
    }
}

#[test]
fn every_path_of_a_shipped_definition_is_a_catalog_field() {
    for def in li::shipped() {
        let bad = def.unresolved();
        assert!(bad.is_empty(), "{}: {}", def.id, bad.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "));
    }
}

#[test]
fn every_list_with_data_and_every_evaluation_has_a_definition() {
    for k in li::list_kinds().iter().filter(|k| k.has_data) {
        assert!(li::shipped_def(k.id).is_some(), "list {} has no definition", k.id);
    }
    for k in kxdocs::evaluations::eval_kinds() {
        assert!(li::shipped_def(k.id).is_some(), "evaluation {} has no definition", k.id);
    }
}

#[test]
fn a_definition_is_text_and_reads_back_the_same() {
    for def in li::shipped() {
        let text = serde_json::to_string(def).unwrap();
        let back: ListDef = serde_json::from_str(&text).unwrap();
        assert_eq!(&back, def);
    }
}

#[test]
fn a_definition_with_an_unknown_field_is_flagged() {
    let def: ListDef = serde_json::from_str(r#"{"id":"x","title":"X","subject":"device","columns":[{"header":"Garantie","value":{"field":"garantie_bis"}}]}"#).unwrap();
    let bad = def.unresolved();
    assert_eq!(bad.len(), 1);
    assert!(bad[0].to_string().contains("garantie_bis"), "{}", bad[0]);
    let def: ListDef = serde_json::from_str(r#"{"id":"x","title":"X","subject":"wolke","columns":[]}"#).unwrap();
    assert!(def.unresolved()[0].to_string().contains("wolke"));
}

#[test]
fn records_are_filtered_grouped_sorted_and_totalled() {
    use li::{Record, Val};
    let def: ListDef = serde_json::from_str(
        r#"{"id":"x","title":"X","subject":"device",
            "filter":[{"path":"class","not_in":["cable"]}],
            "group":[{"field":"place.code"},{"field":"article"}],
            "sort":[{"value":{"field":"place.code"}},{"value":{"field":"article"},"natural":true}],
            "subtotal":{"by":1},
            "columns":[
              {"header":"Ort","value":{"field":"place.code"},"format":{"prefix":"+","empty":"(ohne Ort)"},"total":"same"},
              {"header":"Artikel","value":{"field":"article"},"total":{"text":"Summe"}},
              {"header":"Anzahl","value":"count"},
              {"header":"Preis","value":{"sum":"article_data.price"},"format":{"decimals":2},"total":"sum"},
              {"header":"Kennzeichen","value":{"join":"tag"},"format":{"prefix":"-"},"total":{"rows_without":{"path":"article_data.price","text":"{} ohne Preis"}}}]}"#,
    )
    .unwrap();
    let rec = |place: &str, article: &str, tag: &str, price: Option<f64>, class: &str| {
        let mut r = Record::new(true);
        r.text("place.code", place).text("article", article).text("tag", tag).text("class", class).number("article_data.price", price);
        r
    };
    let recs = vec![
        rec("S1", "A10", "K1", Some(2.0), "coil"),
        rec("S1", "A2", "K2", None, "coil"),
        rec("S1", "A10", "K3", Some(2.0), "coil"),
        rec("", "A2", "K4", None, "coil"),
        rec("S1", "W", "W1", Some(9.0), "cable"),
    ];
    assert_eq!(recs[0].get("article_data.price"), Some(&Val::Number(2.0)));
    let d = li::run(&def, &recs);
    let rows: Vec<Vec<&str>> = d.rows.iter().map(|r| r.iter().map(String::as_str).collect()).collect();
    assert_eq!(
        rows,
        vec![
            vec!["(ohne Ort)", "A2", "1", "", "-K4"],
            vec!["(ohne Ort)", "Summe", "", "0.00", "1 ohne Preis"],
            vec!["+S1", "A2", "1", "", "-K2"],
            vec!["+S1", "A10", "2", "4.00", "-K1, -K3"],
            vec!["+S1", "Summe", "", "4.00", "1 ohne Preis"],
        ]
    );
}
