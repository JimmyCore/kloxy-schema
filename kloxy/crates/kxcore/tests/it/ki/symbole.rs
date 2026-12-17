//! AI tools for importing and exporting symbols, without a model, on the sample project Mehrzweckhalle Nord (own
//! project): the project's symbols into a new library, list, output a group as a package, read in again
//! (equal = skip, replace only on request), and in mode "Fragen" only the preview.

use kxagents::agents::Store;
use kxagents::flow::Mode;
use kxcore::Workspace;
use serde_json::{json, Value};
use std::path::Path;

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn ids(v: &Value, key: &str) -> Vec<String> {
    v[key].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_agent_takes_project_symbols_into_a_library_exports_a_group_and_reads_it_back_without_replacing() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = std::env::temp_dir().join(format!("kxcore-ai-symbols-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.kx.json"), dir.join("Mehrzweckhalle_Nord.kx.json")).unwrap();
    let mut w = Workspace::open(&dir.join("Mehrzweckhalle_Nord.ewf"));
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(dir.join("auftraege"));
    // every kind of work, signed in as someone who keeps the catalogue
    let _who = kxcore::users::SignedInHere::enter(kxcore::users::SignedIn::named("anna", "Anna Muster", &[kxcore::users::Role::Draw, kxcore::users::Role::Catalog]));
    let z = w.ai_new_task(7).unwrap();

    // paths must be whole
    assert!(w.ai_tool(z, "import_symbols", &json!({ "source": "Kunde.ewl" })).unwrap_err().contains("ganzen Pfad"));

    // the project's symbols into a new library: ids stay
    let halle = dir.join("Bibliothek").join("Halle.ewl");
    let target = halle.display().to_string();
    let (plan, _) = w.ai_tool(z, "preview_symbol_import", &json!({ "source": "projekt", "library": target })).unwrap();
    assert_eq!(plan["new_library"], true, "{plan}");
    let all = ids(&plan, "symbols");
    assert!(!all.is_empty(), "{plan}");
    let (done, line) = w.ai_tool(z, "import_symbols", &json!({ "source": "projekt", "library": target })).unwrap();
    assert_eq!(done["written"].as_array().unwrap().len(), all.len(), "{done}");
    assert!(done["written"].as_array().unwrap().iter().all(|r| r["from"] == r["id"]), "{done}");
    assert!(line.contains("Halle"), "{line}");

    // list: the new library is loaded and writable
    let (libs, _) = w.ai_tool(z, "list_symbol_libraries", &json!({})).unwrap();
    let lib = libs["libraries"].as_array().unwrap().iter().find(|l| l["name"] == "Halle").cloned().unwrap_or_else(|| panic!("{libs}"));
    assert_eq!(lib["writable"], true);
    assert_eq!(lib["count"].as_u64().unwrap() as usize, all.len());
    let sector = lib["sectors"][0]["code"].as_str().unwrap().to_string();
    let group = lib["sectors"][0]["groups"][0]["code"].as_str().unwrap().to_string();
    let in_group = lib["sectors"][0]["groups"][0]["count"].as_u64().unwrap() as usize;

    // a group as a package, by library name; a second time do not overwrite
    let pkg = dir.join("aus").join("Gruppe.kloxysym");
    let out = json!({ "library": "Halle", "sector": sector, "group": group, "to": pkg.display().to_string() });
    let (r, _) = w.ai_tool(z, "export_symbols", &out).unwrap();
    assert_eq!(r["symbols"].as_u64().unwrap() as usize, in_group, "{r}");
    assert!(pkg.is_file());
    assert!(w.ai_tool(z, "export_symbols", &out).unwrap_err().contains("gibt es schon"));
    assert!(w.ai_tool(z, "export_symbols", &json!({ "library": "Gibtsnicht", "to": pkg.display().to_string() })).unwrap_err().contains("Halle"));

    // read in again: all equal, so skip; replace only with 'replace'
    let back = json!({ "source": pkg.display().to_string(), "library": "Halle" });
    let (plan, _) = w.ai_tool(z, "preview_symbol_import", &back).unwrap();
    let rows = plan["symbols"].as_array().unwrap();
    assert_eq!(rows.len(), in_group);
    assert!(rows.iter().all(|r| r["same"] == true && r["action"] == "überspringen"), "{plan}");
    let first = rows[0]["id"].as_str().unwrap().to_string();
    let (r, _) = w.ai_tool(z, "import_symbols", &json!({ "source": pkg.display().to_string(), "library": "Halle", "replace": [first] })).unwrap();
    assert_eq!(r["written"], json!([{ "from": first, "id": first }]), "{r}");
    assert_eq!(r["skipped"].as_u64().unwrap() as usize, in_group - 1);
    // an id that does not exist in the source
    assert!(w.ai_tool(z, "import_symbols", &json!({ "source": pkg.display().to_string(), "library": "Halle", "replace": ["ZZZ999"] })).unwrap_err().contains("ZZZ999"));

    // in mode "Fragen": read and preview yes, write no
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().mode = Mode::Ask;
    assert!(w.ai_tool(z, "preview_symbol_import", &back).is_ok());
    assert!(w.ai_tool(z, "list_symbol_libraries", &json!({})).is_ok());
    assert!(w.ai_tool(z, "import_symbols", &back).unwrap_err().contains("wird nichts gezeichnet"));
    assert!(w.ai_tool(z, "export_symbols", &out).is_err());

    // the tools are in the drawer's list
    let specs = w.ai_tool_names(z);
    for t in ["list_symbol_libraries", "preview_symbol_import", "import_symbols", "export_symbols"] {
        assert!(specs.iter().any(|s| s == t), "{t} fehlt");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
