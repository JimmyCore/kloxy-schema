//! Reading and matching the look of sheets.

use super::fx::Fx;
use serde_json::json;

#[test]
fn the_font_size_of_a_sheet_can_be_made_like_another_sheet() {
    let mut fx = Fx::new_a3("at-style");
    fx.session.as_mut().unwrap().ensure_loaded(11).unwrap();
    // what sheet 11 looks like: the usual style per kind of text
    let (v, _) = fx.ok("page_styles", json!({"page": 11}));
    let ken = v["texts"].as_array().unwrap().iter().find(|t| t["kind"] == "sKen").expect("tags on sheet 11").clone();
    let usual = ken["usual"]["size"].as_f64().unwrap();
    assert!(usual > 3.0 && v["wire_width"].as_f64().is_some(), "{v}");
    // on sheet 10 change the tags of one device (single texts: set_style)
    let (pg, _) = fx.ok("get_page", json!({"overview": true}));
    let dev = pg["devices"].as_array().unwrap().iter().find(|d| !d["tag"].as_str().unwrap_or("").is_empty()).expect("a device with a tag")["handle"].as_u64().unwrap();
    assert!(fx.err("set_style", json!({"handles": [dev]})).contains("Nichts zu ändern"));
    let (v, line) = fx.ok("set_style", json!({"handles": [dev], "kind": "sKen", "size": usual + 7.0, "bold": true}));
    assert!(v["changed_texts"].as_u64().unwrap() >= 1 && line.starts_with("Schrift geändert"), "{v}");
    let odd = |fx: &mut Fx| -> bool {
        let (v, _) = fx.ok("page_styles", json!({"page": 10}));
        let k = v["texts"].as_array().unwrap().iter().find(|t| t["kind"] == "sKen").unwrap().clone();
        std::iter::once(&k["usual"]).chain(k["others"].as_array().unwrap().iter()).any(|x| x["size"].as_f64() == Some(usual + 7.0))
    };
    assert!(odd(&mut fx), "the changed size is visible");
    // "make the font like on sheet 11": one call
    let (v, line) = fx.ok("match_style", json!({"like_page": 11}));
    assert!(v["applied"].as_u64().unwrap() >= 1, "{v}");
    assert!(line.starts_with("Stil wie Blatt 11 auf 10"), "{line}");
    assert!(v["model"].as_array().unwrap().iter().any(|m| m.as_str().unwrap().starts_with("Kennzeichen")), "{v}");
    assert!(!odd(&mut fx), "after matching the changed size is gone");
    // a second time changes nothing; model sheet = target is refused
    assert_eq!(fx.ok("match_style", json!({"like_page": 11})).0["applied"], 0);
    assert!(fx.err("match_style", json!({"like_page": 10})).contains("dasselbe Blatt"));
    assert!(fx.err("match_style", json!({})).contains("like_page"));
}
