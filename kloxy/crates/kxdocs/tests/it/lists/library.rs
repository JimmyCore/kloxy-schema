//! Company and project list definitions, computed columns and the preview while a list is edited.

use kxdocs::articles::ArtPaths;
use kxdocs::lists::{self as li, DefDirs, ListDef, Origin, Record, Value};
use kxewf::session::Session;

fn def(json: serde_json::Value) -> ListDef {
    serde_json::from_value(json).expect("a valid definition")
}

fn rec(values: &[(&str, &str)]) -> Record {
    let mut r = Record::new(true);
    for (p, v) in values {
        r.text(p, *v);
    }
    r
}

#[test]
fn computed_columns_count_choose_translate_and_number_the_rows() {
    let d = def(serde_json::json!({
        "id": "probe", "title": "Probe", "subject": "data_point",
        "group": [{ "field": "device.tag" }],
        "columns": [
            { "header": "Pos.", "value": "position" },
            { "header": "Gerät", "value": { "field": "device.tag" } },
            { "header": "BE", "value": { "count_if": { "path": "channel", "in": ["DI"] } } },
            { "header": "BA", "value": { "count_if": { "path": "channel", "in": ["DO"] } } },
            { "header": "Art", "value": { "if": { "when": { "path": "channel", "in": ["AI", "AO"] }, "then": { "text": "analog" }, "else": { "text": "binär" } } } },
            { "header": "Kanal", "value": { "lookup": { "path": "channel", "table": { "DI": "Digitaleingang", "AI": "Analogeingang" } } } },
            { "header": "Einheit", "value": { "text": "Stk" } }
        ]
    }));
    let recs = vec![
        rec(&[("device.tag", "M1"), ("channel", "DI")]),
        rec(&[("device.tag", "M1"), ("channel", "DI")]),
        rec(&[("device.tag", "M1"), ("channel", "DO")]),
        rec(&[("device.tag", "B1"), ("channel", "AI")]),
        rec(&[("device.tag", "Y1"), ("channel", "XX")]),
    ];
    let out = li::run(&d, &recs);
    assert_eq!(out.rows, vec![vec!["1", "M1", "2", "1", "binär", "Digitaleingang", "Stk"], vec!["2", "B1", "", "", "analog", "Analogeingang", "Stk"], vec!["3", "Y1", "", "", "binär", "XX", "Stk"],]);
    // the computed values read only their paths
    assert_eq!(d.paths(), vec!["device.tag", "device.tag", "channel", "channel", "channel", "channel"]);
}

#[test]
fn a_computed_column_survives_saving_and_reading() {
    let d = &li::presets().iter().find(|p| p.id == "funktionsliste_iso16484").expect("ISO preset").clone();
    let text = serde_json::to_string(d).unwrap();
    assert_eq!(&serde_json::from_str::<ListDef>(&text).unwrap(), d);
    let v = Value::If(Box::new(li::IfValue { when: li::Cond { path: "tag".into(), test: li::Test::Set(true) }, then: Value::Field("tag".into()), otherwise: Value::Text(String::new()) }));
    let json = serde_json::to_value(&v).unwrap();
    assert!(json["if"].get("else").is_none(), "an empty else is left out: {json}");
    assert_eq!(serde_json::from_value::<Value>(json).unwrap(), v);
}

#[test]
fn every_preset_resolves_in_the_catalog() {
    assert!(li::presets().len() >= 3);
    for p in li::presets() {
        assert!(li::problems(p).is_empty(), "{}: {:?}", p.id, li::problems(p));
        assert!(li::valid_id(&p.id), "{}", p.id);
        assert!(li::shipped_def(&p.id).is_none(), "a preset does not shadow a shipped list: {}", p.id);
    }
}

#[test]
fn a_project_definition_replaces_the_company_one_which_replaces_the_shipped_one() {
    let t = kxtest::Temp::new("kxdocs-listlib-order");
    let dirs = DefDirs::below(Some(&t.join("firma")), Some(&t.join("projekt")));
    let mut geraete = li::shipped_def("geraete").unwrap().clone();
    geraete.title = "Geräte der Firma".into();
    li::save(dirs.company.as_deref().unwrap(), &geraete).unwrap();
    let mut own = li::presets()[0].clone();
    own.id = "eigene".into();
    li::save(dirs.company.as_deref().unwrap(), &own).unwrap();
    own.title = "Eigene im Projekt".into();
    li::save(dirs.project.as_deref().unwrap(), &own).unwrap();

    let all = li::entries(&dirs);
    assert_eq!(all.len(), li::shipped().len() + 1, "replacing definitions take the place of the replaced ones");
    let g = all.iter().find(|e| e.def.id == "geraete").unwrap();
    assert_eq!((g.origin, g.replaces, g.def.title.as_str()), (Origin::Company, Some(Origin::Shipped), "Geräte der Firma"));
    assert_eq!(all.iter().position(|e| e.def.id == "geraete"), li::shipped().iter().position(|d| d.id == "geraete"), "it keeps its place");
    let e = li::entry(&dirs, "eigene").unwrap();
    assert_eq!((e.origin, e.replaces, e.def.title.as_str()), (Origin::Project, Some(Origin::Company), "Eigene im Projekt"));

    assert!(li::remove(dirs.project.as_deref().unwrap(), "eigene").unwrap());
    assert_eq!(li::entry(&dirs, "eigene").unwrap().origin, Origin::Company);
    assert!(!li::remove(dirs.project.as_deref().unwrap(), "eigene").unwrap(), "nothing left to remove");
}

#[test]
fn a_definition_with_an_unknown_field_or_a_broken_file_is_flagged_never_dropped() {
    let t = kxtest::Temp::new("kxdocs-listlib-flag");
    let dir = t.join("listen");
    let mut d = li::presets()[0].clone();
    d.id = "mit_fehler".into();
    d.columns[1].value = Value::Field("gibts_nicht".into());
    li::save(&dir, &d).unwrap();
    std::fs::write(dir.join("kaputt.json"), "{ nicht json").unwrap();
    let all = li::entries(&DefDirs { company: Some(dir), project: None });
    let bad = all.iter().find(|e| e.def.id == "mit_fehler").expect("still listed");
    assert_eq!(bad.def.columns.len(), d.columns.len(), "the column stays");
    assert!(bad.problems.iter().any(|p| p.contains("gibts_nicht")), "{:?}", bad.problems);
    let broken = all.iter().find(|e| e.def.id == "kaputt").expect("a broken file is listed");
    assert!(broken.problems[0].contains("lässt sich nicht lesen"), "{:?}", broken.problems);
}

#[test]
fn saving_refuses_what_cannot_name_a_list() {
    let t = kxtest::Temp::new("kxdocs-listlib-refuse");
    let mut d = li::presets()[0].clone();
    d.id = "Mit Leerzeichen".into();
    assert!(li::save(t.path(), &d).unwrap_err().contains("Kennung"));
    d.id = "ok".into();
    d.title = " ".into();
    assert!(li::save(t.path(), &d).unwrap_err().contains("Titel"));
    d.title = "Ok".into();
    d.columns.clear();
    assert!(li::save(t.path(), &d).unwrap_err().contains("Spalte"));
    assert_eq!(li::new_id("Kabel mit Aderfarben!", &[]), "kabel_mit_aderfarben");
    assert_eq!(li::new_id("Geräte", &["geraete"]), "geraete_2");
    assert_eq!(li::new_id("–", &[]), "liste");
}

#[test]
fn the_field_picker_offers_the_fields_two_relations_deep() {
    let core = li::fields_of(kxproject::fields::Subject::Core);
    for path in ["color", "cable.tag", "cable.article", "from.designation", "sheet.number"] {
        assert!(core.iter().any(|f| f.path == path), "{path} missing");
    }
    assert!(core.iter().any(|f| f.path == "cable.tag" && f.label.starts_with("Kabel: ")));
    assert_eq!(li::subjects(None).len(), li::list_subjects().len());
}

#[test]
fn the_preview_runs_a_preset_on_the_sample_and_tells_what_the_project_fills() {
    let p = kxtest::Projekt::mehrzweckhalle("kxdocs-listlib-preview");
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    let t = kxtest::Temp::new("kxdocs-listlib-preview");
    let src = ArtPaths { articles: None, catalog: t.join("Katalog"), company: t.path().to_path_buf() };
    let parts = li::presets().iter().find(|d| d.id == "stueckliste_iec62027").unwrap();
    let pv = li::preview(&mut s, li::Sources { plant: None, articles: &src, project: None, channels: None, schematic: None }, parts).unwrap();
    assert!(pv.problems.is_empty(), "{:?}", pv.problems);
    assert!(!pv.data.rows.is_empty(), "the sample has articles");
    let positions: Vec<String> = pv.data.rows.iter().map(|r| r[0].clone()).collect();
    assert_eq!(positions, (1..=positions.len()).map(|n| n.to_string()).collect::<Vec<_>>());
    assert!(pv.records >= pv.data.rows.len());
    assert!(pv.filled.iter().any(|(p, n)| p == "article" && *n > 0), "{:?}", pv.filled);
    assert_eq!(pv.data.edit[4], Some(li::ListField::Typ), "the type column of an own list edits like the shipped one");

    let mut broken = parts.clone();
    broken.subject = "pin".into();
    let pv = li::preview(&mut s, li::Sources { plant: None, articles: &src, project: None, channels: None, schematic: None }, &broken).unwrap();
    assert!(pv.data.rows.is_empty() && pv.problems.iter().any(|p| p.contains("Anschluss")), "{:?}", pv.problems);
}
