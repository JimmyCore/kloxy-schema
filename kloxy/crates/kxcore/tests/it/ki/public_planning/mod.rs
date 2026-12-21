//! Public synthetic briefs go through the same proposal preview as an agent request.
use crate::listen::engineering_plants::open;
use kxcore::engineering_plants::NewPlantIn;
use kxsdk::api::plant::sheet_plan::{default_width, plan_sheets};
use kxsdk::api::standard::sheet_structure::{SheetRole, SheetStructure};
use serde_json::{json, Value};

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
        match owner {
            "H01" => {
                assert!(item(&result, "H01.PU001")["fields"]["power"]["selected"]["value"].is_null());
                assert!(item(&result, "H01.V01")["fields"]["actuation"]["selected"]["value"].is_null());
                assert_eq!(item(&result, "H01.T01")["parent"], "H01");
            }
            "L01" => {
                assert_eq!(item(&result, "L01.F01")["name"], "Zuluftventilator");
                assert_eq!(item(&result, "L01.F02")["name"], "Abluftventilator");
            }
            "K01" => {
                assert_eq!(item(&result, "K01.T02")["name"], "Rücklauf Register");
                assert_eq!(item(&result, "K01.V01")["kind"], "valve");
            }
            "R01" => {
                assert_eq!(item(&result, "R01")["quantity"], 24);
                assert_eq!(item(&result, "R01")["fields"]["cooling"]["selected"]["value"], true);
                assert_eq!(item(&result, "R01.07")["fields"]["cooling"]["selected"]["value"], false);
                assert_eq!(item(&result, "R01.07")["parent"], "R01");
            }
            "H02" => {
                assert_eq!(item(&result, "H02.T01")["parent"], "H02");
                assert_eq!(item(&result, "L02.T01")["parent"], "L02");
                assert_eq!(item(&result, "H02.PU001")["fields"]["communication"]["selected"]["value"], "bus");
            }
            _ => unreachable!(),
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
    for (file, first, second, existing) in [(include_str!("standard.json"), 100, 200, 300), (include_str!("compact.json"), 500, 550, 600)] {
        let rules: SheetStructure = serde_json::from_str(file).unwrap();
        let plan = plan_sheets(project, &[], &rules, &[first], &default_width).unwrap();
        assert!(!plan.unplaced.is_empty());
        assert_eq!(plan, plan_sheets(project, &[], &rules, &[first], &default_width).unwrap());
        assert!(plan.sheets.iter().all(|s| s.number != first));
        let covers: Vec<_> = plan.sheets.iter().filter(|s| s.role == SheetRole::PlantCover).map(|s| (s.plant.as_str(), s.number)).collect();
        assert_eq!(covers, [("H01", first + 1), ("H02", second), ("L01", existing)]);
    }
}
