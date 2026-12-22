//! Public synthetic briefs go through the same proposal preview as an agent request.
use crate::listen::engineering_plants::open;
use kxcore::engineering_plants::NewPlantIn;
use kxsdk::api::plant::sheet_plan::{default_width, plan_sheets};
use kxsdk::api::standard::drawing::Standard;
use kxsdk::api::standard::sheet_structure::{SheetRole, SheetStructure};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expectations {
    standard: String,
    version: u32,
    cases: BTreeMap<String, BTreeMap<String, ExpectedItem>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedItem {
    kind: String,
    parent: Option<String>,
    name: Option<String>,
    quantity: Option<u32>,
    #[serde(default)]
    facts: BTreeMap<String, Value>,
    #[serde(default)]
    open: Vec<String>,
}

fn company() -> Standard {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/ki/public_planning/company");
    let standard = Standard::try_load(&dir).unwrap().unwrap();
    assert_eq!(standard.new_schematic_format, "kloxy");
    assert!(standard.check_grid && standard.check_wires && standard.check_terminals);
    assert_eq!((standard.grid, standard.wire_width, standard.terminal_tolerance), (10.0, 1.0, 20.0));
    assert_eq!(standard.log.last().unwrap().version, standard.version);
    standard
}

fn check_items(preview: &Value, expected: &BTreeMap<String, ExpectedItem>) {
    assert_eq!(preview["items"].as_array().unwrap().len(), expected.len());
    for (id, rule) in expected {
        let entry = item(preview, id);
        assert_eq!(entry["kind"], rule.kind, "{id}");
        if let Some(parent) = &rule.parent {
            assert_eq!(entry["parent"], parent.as_str(), "{id}");
        }
        if let Some(name) = &rule.name {
            assert_eq!(entry["name"], name.as_str(), "{id}");
        }
        if let Some(quantity) = rule.quantity {
            assert_eq!(entry["quantity"], quantity, "{id}");
        }
        for (key, value) in &rule.facts {
            let field = &entry["fields"][key];
            assert_eq!(field["status"], "proposed", "{id} {key}");
            assert_eq!(&field["selected"]["value"], value, "{id} {key}");
        }
        for key in &rule.open {
            assert!(entry["fields"][key]["selected"].is_null(), "{id} {key}");
        }
    }
}

fn item<'a>(preview: &'a Value, key: &str) -> &'a Value {
    let entry = preview["items"].as_array().unwrap().iter().find(|x| x["id"] == key).unwrap_or_else(|| panic!("Missing item {key}"));
    &entry["item"]
}

#[test]
fn five_briefs_preserve_unknowns_and_local_exceptions() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _file, _firm) = open("public-briefs");
    let t = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap().ctx_page = 102;
    let name = "engineering_planning";
    let base = w.ai_tool(t, name, &json!({})).unwrap().0;
    let standard = company();
    let mut expected: Expectations = serde_json::from_str(include_str!("expectations.json")).unwrap();
    assert_eq!((standard.name, standard.version), (expected.standard, expected.version));
    for (brief, owner, count) in [
        (include_str!("heating.json"), "H01", 5),
        (include_str!("ventilation.json"), "L01", 8),
        (include_str!("cooling.json"), "K01", 4),
        (include_str!("rooms.json"), "R01", 2),
        (include_str!("combined.json"), "H02", 7),
    ] {
        let mut input: Value = serde_json::from_str(brief).unwrap();
        input["revision"] = base["planning_revision"].clone();
        let result = w.ai_tool(t, name, &input).unwrap_or_else(|e| panic!("{owner}: {e}")).0;
        assert_eq!(result["total"], count, "{owner}");
        check_items(&result, &expected.cases.remove(owner).unwrap());
        for row in input["rows"].as_array().unwrap() {
            let entry = item(&result, row["id"].as_str().unwrap());
            if let Some(key) = row["key"].as_str() {
                let field = &entry["fields"][key];
                assert_eq!(field["status"], "proposed");
                assert_eq!(field["selected"]["value"], row["value"]);
                assert_eq!(field["selected"]["source"]["location"], row["location"]);
            }
            assert!(entry["binding"].is_null());
        }
        if owner == "H01" {
            let mut exact = input.clone();
            exact["rows"][2]["key"] = json!("actuation");
            exact["rows"][2]["value"] = json!("2-10V");
            match w.ai_tool(t, name, &exact) {
                Err(e) => assert!(e.contains("Wert oder Einheit"), "{e}"),
                Ok((proposal, _)) => assert_eq!(item(&proposal, "H01.V01")["fields"]["actuation"]["selected"]["value"], "2-10V"),
            }
        }
        input["rows"][1]["parent"] = json!("missing");
        assert!(w.ai_tool(t, name, &input).is_err(), "orphan or malformed evidence for {owner}");
    }
    assert!(expected.cases.is_empty());
    let after = w.ai_tool(t, name, &json!({})).unwrap().0;
    assert_eq!(after["planning_revision"], base["planning_revision"]);
    assert_eq!(after["total"], 0);
}

#[test]
fn sheet_profiles_reserve_existing_numbers_and_keep_unbound_equipment_visible() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _file, _firm) = open("public-sheet-profiles");
    for code in ["H02", "H01"] {
        let plant = NewPlantIn { plant_type: "plant.heating".into(), code: code.into(), name: String::new(), options: [("pump".into(), "wired".into())].into() };
        w.doc.engineering_plant_make(&plant).unwrap();
    }
    let project = &w.doc.project.as_ref().unwrap().project;
    let standard = company();
    let regular: SheetStructure = serde_json::from_value(standard.values["generation.sheet_structure"].clone()).unwrap();
    let compact: SheetStructure = serde_json::from_str(include_str!("compact.json")).unwrap();
    for (rules, first, second, existing) in [(regular, 100, 200, 300), (compact, 500, 550, 600)] {
        let plan = plan_sheets(project, &[], &rules, &[first], &default_width).unwrap();
        assert!(!plan.unplaced.is_empty());
        assert_eq!(plan, plan_sheets(project, &[], &rules, &[first], &default_width).unwrap());
        assert!(plan.sheets.iter().all(|s| s.number != first));
        let covers: Vec<_> = plan.sheets.iter().filter(|s| s.role == SheetRole::PlantCover).map(|s| (s.plant.as_str(), s.number)).collect();
        assert_eq!(covers, [("H01", first + 1), ("H02", second), ("L01", existing)]);
    }
}
