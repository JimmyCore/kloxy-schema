//! The agent reads and changes the project file (parties, plants, attribute values, offers) in its proposal, on the
//! sample project Mehrzweckhalle Nord (own project): discarding takes the project file back, accepting keeps it as
//! one undo step with the schematic's, and sending an offer stays with the user.

use kxagents::agents::Store;
use kxcore::Workspace;
use kxproject::addressbook::BookCompany;
use kxproject::{AttributeDef, Company, ObjectKind, Project, ValueType};
use serde_json::{json, Value};

fn file_project(file: &std::path::Path) -> Project {
    Project::read(file).unwrap()
}

fn plant_names(file: &std::path::Path) -> Vec<String> {
    file_project(file).objects().plants.iter().map(|(_, p)| format!("{} {}", p.code, p.name)).collect()
}

#[test]
fn the_agent_changes_the_project_file_in_its_proposal() {
    let p = kxtest::Projekt::mehrzweckhalle("ai-project");
    let dir = p.dir().to_path_buf();
    let firma = p.firma();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firma);
    let mut w = Workspace::open(p.path());
    assert!(w.project_create().ok);
    let file = p.path().with_extension("kxp");
    w.address_book_set("", BookCompany { company: Company { name: "Elektro Muster AG".into(), ..Company::default() }, ..BookCompany::default() }).unwrap();
    w.company_attribute_set(None, AttributeDef { key: "warranty_until".into(), label: "Garantie bis".into(), applies_to: ObjectKind::Plant.into(), value_type: ValueType::Date, required: false })
        .unwrap();
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(dir.join("auftraege"));
    // the lead does every kind of work, parties and offers too
    let z = w.ai_new_task(7).unwrap();
    let (pages, _) = w.ai_tool(z, "list_pages", &json!({})).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = pages[0]["page"].as_i64().unwrap();

    // reading changes nothing and opens no proposal
    let (ov, _) = w.ai_tool(z, "read_project", &json!({})).unwrap();
    assert_eq!(ov["new_schematic_format"], "kloxy");
    assert!(ov["plants"].as_u64().unwrap() >= 1, "{ov}");
    assert!(!w.proposal_open());
    let (plants, _) = w.ai_tool(z, "read_project", &json!({ "what": "plants" })).unwrap();
    let first = plants["plants"][0]["code"].as_str().unwrap().to_string();
    assert!(w.ai_tool(z, "read_project", &json!({ "what": "gibtsnicht" })).is_err());

    // party, plant, attribute value and an offer in one proposal
    let before = plant_names(&file);
    w.ai_tool(z, "add_party", &json!({ "role": "installer", "company": "elektro muster ag" })).unwrap();
    assert!(w.proposal_open(), "the change lies in the proposal");
    w.ai_tool(z, "set_plant", &json!({ "code": "ZZ9", "name": "Probeanlage", "progress": "in-progress" })).unwrap();
    w.ai_tool(z, "set_plant", &json!({ "code": first, "name": "Umbenannt" })).unwrap();
    let (_, line) = w.ai_tool(z, "set_attribute_value", &json!({ "of": format!("={first}"), "attribute": "Garantie bis", "value": "30.6.28" })).unwrap();
    assert!(line.contains("Garantie"), "{line}");
    w.ai_tool(z, "create_offer", &json!({ "customer": "Elektro Muster AG", "from_model": true })).unwrap();
    assert_eq!(w.project_parties().len(), 1);
    assert_eq!(w.offers().offers.len(), 1);
    assert!(plant_names(&file).iter().any(|n| n == "ZZ9 Probeanlage") && plant_names(&file).iter().any(|n| n.ends_with("Umbenannt")));
    let (read, _) = w.ai_tool(z, "read_project", &json!({ "what": "attributes", "of": format!("={first}") })).unwrap();
    assert_eq!(read["values"][0]["text"], "30.06.2028", "{read}");

    // a wrong name says what is possible
    let e = w.ai_tool(z, "add_party", &json!({ "role": "installer", "company": "Nichts AG" })).unwrap_err();
    assert!(e.contains("Adressbuch"), "{e}");
    let e = w.ai_tool(z, "add_party", &json!({ "role": "chef", "company": "Elektro Muster AG" })).unwrap_err();
    assert!(e.contains("installer"), "{e}");

    // discarding takes all of it back, in the file too
    w.discard_proposal().expect("discarded");
    assert!(w.project_parties().is_empty() && w.offers().offers.is_empty());
    assert_eq!(plant_names(&file), before, "the project file is as before");
    assert!(file_project(&file).objects().companies.iter().next().is_none());

    // accepting keeps it; undo takes the whole proposal back, redo does it again
    w.ai_tool(z, "add_party", &json!({ "role": "installer", "company": "Elektro Muster AG" })).unwrap();
    w.ai_tool(z, "set_plant", &json!({ "code": "ZZ9", "name": "Probeanlage" })).unwrap();
    w.accept_proposal().expect("accepted");
    assert!(!w.proposal_open());
    assert_eq!(w.project_parties().len(), 1);
    assert!(plant_names(&file).iter().any(|n| n == "ZZ9 Probeanlage"));
    assert!(w.undo());
    assert!(w.project_parties().is_empty());
    assert_eq!(plant_names(&file), before, "undo takes the project changes of the proposal back");
    assert!(w.redo());
    assert_eq!(w.project_parties().len(), 1);
    assert!(plant_names(&file).iter().any(|n| n == "ZZ9 Probeanlage"));

    // the user decides on offers: no tool sends one
    let (all, _) = w.ai_tool(z, "read_project", &json!({ "what": "offers" })).unwrap();
    assert_eq!(all["offers"].as_array().map(Vec::len), Some(0), "{all}");
    for tool in ["offer_send", "offer_decide", "order_from_offer"] {
        assert!(w.ai_tool(z, tool, &Value::Null).is_err(), "{tool} is no tool");
    }
}
