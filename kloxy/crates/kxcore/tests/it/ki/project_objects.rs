//! The agent adds project articles and data points to the project file of the sample project Mehrzweckhalle Nord (own
//! project), reads them in their lists, changes and deletes them there, all in its proposal: discarding takes the
//! project file back.

use kxagents::agents::Store;
use kxcore::Workspace;
use kxproject::Project;
use serde_json::json;

#[test]
fn the_agent_adds_project_articles_and_data_points_in_its_proposal() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("ai-project-objects");
    let mut w = Workspace::open(p.path());
    assert!(w.project_create().ok);
    let file = p.path().with_extension("kxp");
    let plant = Project::read(&file).unwrap().objects().plants.iter().map(|(_, x)| x.code.clone()).next().expect("a plant of the sample");
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(p.dir().join("auftraege"));
    let z = w.ai_new_task(1).unwrap();
    let (pages, _) = w.ai_tool(z, "list_pages", &json!({})).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = pages[0]["page"].as_i64().unwrap();

    // articles and points, each call one step of the proposal
    let (out, _) = w
        .ai_tool(
            z,
            "add_project_articles",
            &json!({ "articles": [{ "article": "PG16", "quantity": 12, "purpose": "gland", "plant": format!("={plant}") }, { "text": "Kabelbinder", "purpose": "small-material" }] }),
        )
        .unwrap();
    assert_eq!(out["objects"].as_array().map(Vec::len), Some(2), "{out}");
    assert!(w.proposal_open());
    let (out, _) = w
        .ai_tool(
            z,
            "add_data_points",
            &json!({ "points": [{ "plant": plant, "aggregate": "pu001", "function": "X", "signal": "Pt1000", "text": "Vorlauf" }, { "plant": plant, "aggregate": "PU001", "function": "X" }] }),
        )
        .unwrap();
    assert!(out["message"].as_str().unwrap().contains("X02"), "the second takes the next number: {out}");
    let e = w.ai_tool(z, "add_data_points", &json!({ "points": [{ "plant": "ZZ99", "aggregate": "PU001", "function": "S" }] })).unwrap_err();
    assert!(e.contains("ZZ99"), "{e}");
    let e = w.ai_tool(z, "add_project_articles", &json!({ "articles": [{ "article": "PG16", "quantity": 0 }] })).unwrap_err();
    assert!(e.contains("Menge"), "{e}");

    // read in their lists, changed and deleted through the objects of the rows
    let (bom, _) = w.ai_tool(z, "read_list", &json!({ "kind": "stueck", "query": "PG16" })).unwrap();
    assert_eq!(bom["rows"][0]["cells"][1], "12", "{bom}");
    let (points, _) = w.ai_tool(z, "read_list", &json!({ "kind": "datenpunkte", "query": "PU001" })).unwrap();
    assert_eq!(points["found"], 2, "{points}");
    let x01 = points["rows"].as_array().unwrap().iter().find(|r| r["cells"].as_array().unwrap().iter().any(|c| c == "X01")).expect("X01").clone();
    let objects = x01["objects"].clone();
    w.ai_tool(z, "set_list_cells", &json!({ "field": "alarm_class", "objects": objects, "value": "B" })).unwrap();
    let saved = Project::read(&file).unwrap();
    assert!(saved.objects().data_points.iter().any(|(_, d)| d.code() == "X01" && d.alarm_class == "B" && d.signal == "Pt1000"));
    let (arts, _) = w.ai_tool(z, "read_list", &json!({ "kind": "projektartikel", "query": "Kabelbinder" })).unwrap();
    w.ai_tool(z, "delete_project_objects", &json!({ "objects": arts["rows"][0]["objects"] })).unwrap();
    assert_eq!(Project::read(&file).unwrap().objects().articles.len(), 1);
    assert!(w.ai_tool(z, "delete_project_objects", &json!({ "objects": ["plant:1"] })).is_err(), "only project articles and data points");

    // discarding takes the project file back
    w.discard_proposal().expect("discarded");
    let back = Project::read(&file).unwrap();
    assert_eq!((back.objects().articles.len(), back.objects().data_points.len()), (0, 0));
}

#[test]
fn without_a_project_the_agent_keeps_its_data_points_in_the_schematic() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("ai-own-objects");
    let mut w = Workspace::open(p.path());
    let plant = w.doc.page_nums().into_iter().map(|n| w.doc.plant_and_place(n).0).find(|c| !c.is_empty()).expect("a sheet of the sample names its plant");
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(p.dir().join("auftraege"));
    let z = w.ai_new_task(1).unwrap();
    let (pages, _) = w.ai_tool(z, "list_pages", &json!({})).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = pages[0]["page"].as_i64().unwrap();

    // a plant the schematic draws is enough; one it does not know is refused
    let (out, _) = w.ai_tool(z, "add_data_points", &json!({ "points": [{ "plant": plant, "aggregate": "PU001", "function": "S", "text": "Pumpe Ein" }] })).unwrap();
    assert!(out["message"].as_str().unwrap().contains("S01"), "{out}");
    let e = w.ai_tool(z, "add_data_points", &json!({ "points": [{ "plant": "ZZ99", "aggregate": "PU001", "function": "S" }] })).unwrap_err();
    assert!(e.contains("ZZ99"), "{e}");
    assert!(w.doc.project.is_none() && !p.path().with_extension("kxp").exists(), "no project file");
    let (points, _) = w.ai_tool(z, "read_list", &json!({ "kind": "datenpunkte", "query": "Pumpe Ein" })).unwrap();
    assert_eq!(points["found"], 1, "{points}");

    // discarding takes them back
    w.discard_proposal().expect("discarded");
    assert!(w.doc.kloxy.as_ref().unwrap().own_objects().trim().is_empty());
}
