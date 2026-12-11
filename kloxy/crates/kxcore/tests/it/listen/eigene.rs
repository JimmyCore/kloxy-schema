//! Own lists of the company and the project: saved from a preset, shown as a table, CSV and Excel, read by the AI,
//! a project list replacing the company's, removing one brings back what it replaced.

use kxagents::agents::Store;
use kxcore::Workspace;
use kxdocs::lists::{self as li, Origin};
use serde_json::json;

#[test]
fn a_company_list_from_a_preset_shows_like_a_shipped_one_and_the_project_can_replace_it() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-own-lists");
    let firma = p.firma();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firma);
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);

    let lib = w.doc.list_library();
    assert!(lib.has_project);
    assert_eq!(lib.entries.len(), li::shipped().len(), "nothing own yet");
    let mut parts = lib.presets.iter().find(|d| d.id == "stueckliste_iec62027").unwrap().clone();
    parts.id = "stueck_firma".into();
    let preview = w.doc.list_preview(&parts).unwrap();
    assert!(!preview.data.rows.is_empty());

    let seen = w.doc.list_def_save(&parts, Origin::Company).unwrap();
    assert!(firma.join("listen").join("stueck_firma.json").is_file());
    assert_eq!(seen.iter().find(|e| e.def.id == "stueck_firma").map(|e| e.origin), Some(Origin::Company));
    let table = w.doc.table_data("stueck_firma").unwrap();
    assert_eq!(table.rows, preview.data.rows, "the grid shows what the preview showed");
    let xlsx = p.dir().join("eigene.xlsx");
    assert_eq!(w.doc.list_export_xlsx(&["stueck_firma".into()], &xlsx).unwrap(), table.rows.len());

    // the company replaces the shipped device list, the project its own list
    let mut devices = li::shipped_def("geraete").unwrap().clone();
    devices.columns.truncate(2);
    w.doc.list_def_save(&devices, Origin::Company).unwrap();
    assert_eq!(w.doc.table_data("geraete").unwrap().headers.len(), 2);
    let mut short = parts.clone();
    short.title = "Stückliste der Baustelle".into();
    short.columns.truncate(3);
    w.doc.list_def_save(&short, Origin::Project).unwrap();
    assert!(p.dir().join("listen").join("stueck_firma.json").is_file(), "next to the schematic");
    let t = w.doc.table_data("stueck_firma").unwrap();
    assert_eq!((t.title.as_str(), t.headers.len()), ("Stückliste der Baustelle", 3));

    // the AI sees the own lists and reads them with their definition
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(p.dir().join("auftraege"));
    let z = w.ai_new_task(1).unwrap();
    let (ov, _) = w.ai_tool(z, "read_list", &json!({})).unwrap();
    assert!(ov["own_lists"].as_array().unwrap().iter().any(|l| l["kind"] == "stueck_firma" && l["of"] == "Projekt"), "{ov}");
    let (read, _) = w.ai_tool(z, "read_list", &json!({ "kind": "stueck_firma", "definition": true })).unwrap();
    assert_eq!(read["definition"]["title"], "Stückliste der Baustelle");
    assert_eq!(read["total"].as_u64().unwrap() as usize, t.rows.len());

    // removing the project's list brings back the company's, removing that one the shipped list
    w.doc.list_def_remove("stueck_firma", Origin::Project).unwrap();
    assert_eq!(w.doc.table_data("stueck_firma").unwrap().headers.len(), parts.columns.len());
    w.doc.list_def_remove("geraete", Origin::Company).unwrap();
    assert_eq!(w.doc.table_data("geraete").unwrap().headers, li::headers("geraete"));
    assert!(w.doc.list_def_remove("geraete", Origin::Company).unwrap_err().contains("gibt es"));
    assert!(w.doc.list_def_save(&parts, Origin::Shipped).unwrap_err().contains("nicht ändern"));
}
