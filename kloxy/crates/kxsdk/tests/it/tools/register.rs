//! The register: every tool once, schema from the argument type, permissions, call by name.

use super::fx::Fx;
use kxsdk::tools::registry::Need;
use kxsdk::tools::tools;
use serde_json::json;

#[test]
fn every_tool_is_registered_once_with_its_schema() {
    let all = tools();
    let mut names: Vec<&str> = all.iter().map(|t| t.name).collect();
    names.sort();
    let n = names.len();
    names.dedup();
    assert_eq!(names.len(), n, "doppelt im Register");
    for t in &all {
        let s = t.schema();
        let props = s["properties"].as_object().unwrap_or_else(|| panic!("{}: ohne properties", t.name));
        for r in s["required"].as_array().unwrap() {
            assert!(props.contains_key(r.as_str().unwrap()), "{}: Pflicht '{r}' ohne Eigenschaft", t.name);
        }
        let text = s.to_string();
        assert!(!text.contains("$ref") && !text.contains("\"default\"") && !text.contains("\"format\""), "{}: {text}", t.name);
        assert!(!t.doc.trim().is_empty(), "{}: ohne Beschreibung", t.name);
    }
    let need = |n: &str| all.iter().find(|t| t.name == n).unwrap().need;
    assert_eq!(need("get_page"), Need::Read);
    assert_eq!(need("draw_wire"), Need::Draw);
    assert_eq!(need("list_plants"), Need::Any);
    assert_eq!(need("set_device_tag"), Need::DrawOrTag);
    // read only: no tool that draws
    assert!(all.iter().filter(|t| t.allowed(true, false, false)).all(|t| matches!(t.need, Need::Read | Need::Any)));
    // typicals set fields the model does not see
    assert!(tools().iter().find(|t| t.name == "place_field_feeder").unwrap().schema()["properties"].get("stub").is_none());
    assert!(tools().iter().find(|t| t.name == "add_page").unwrap().schema()["required"] == json!(["title"]));

    let mut fx = Fx::sample("register", 101);
    assert_eq!(fx.err("gibts_nicht", json!({})), "Unbekanntes Werkzeug 'gibts_nicht'");
}
