//! Every shipped list on the sample project, opened as its kloxy twin, against a reference checked in next to this file.
//! The further terminals of the strip -101X1 are drawn without a main symbol in the sample, so the connection list names
//! them `Sym 2` and so on; it is how the sample is, not what a terminal of the app looks like.
//! Write the reference anew after a change that is meant: `KX_WRITE_LISTS=1 cargo test -p kxcore --test it listen::golden`.

use kxcore::settings::SettingsHere;
use kxcore::Workspace;
use kxdocs::lists as li;
use serde_json::{json, Value};
use std::path::Path;

fn reference_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/listen/mehrzweckhalle-lists.json")
}

/// What every shipped list gives on the sample: headers, rows, the devices each row points to and the editable columns.
fn lists_of_the_sample() -> Value {
    let _settings = SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("lists-golden");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = Workspace::open(p.path());
    assert!(w.doc.twin.is_some(), "{:?}", w.info().error);
    let mut all = serde_json::Map::new();
    for def in li::shipped() {
        let d = w.doc.table_data(&def.id).unwrap_or_else(|e| panic!("{}: {e}", def.id));
        assert!(d.rows.iter().all(|r| r.len() == d.headers.len()), "{}: every row has every column", def.id);
        all.insert(def.id.clone(), json!({ "headers": d.headers, "rows": d.rows, "refs": d.refs, "edit": d.edit }));
    }
    Value::Object(all)
}

#[test]
fn every_shipped_list_on_the_sample_twin_is_the_checked_in_reference() {
    let now = serde_json::to_string_pretty(&lists_of_the_sample()).expect("the lists as text") + "\n";
    let path = reference_path();
    if std::env::var_os("KX_WRITE_LISTS").is_some() {
        std::fs::write(&path, &now).expect("the reference is written");
    }
    let file = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(!file.is_empty(), "{} is missing: KX_WRITE_LISTS=1 cargo test -p kxcore --test it listen::golden", path.display());
    let (old, new): (Value, Value) = (serde_json::from_str(&file).expect("the reference reads"), serde_json::from_str(&now).expect("now reads"));
    for (id, now) in new.as_object().unwrap() {
        assert_eq!(old.get(id), Some(now), "list {id} differs from the reference (KX_WRITE_LISTS=1 writes it anew when that is meant)");
    }
    assert_eq!(old.as_object().unwrap().len(), new.as_object().unwrap().len(), "the shipped lists and the reference have the same lists");
}
