//! List definitions: the shipped lists are data on one engine and give the rows of today's lists.

use kxdocs::lists::{self as li, ListDef};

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
