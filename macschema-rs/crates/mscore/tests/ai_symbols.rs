//! Werkzeuge der KI für Symbole ein- und ausgeben (S7), ohne Modell, am Beispielprojekt Mehrzweckhalle Nord (eigenes
//! Projekt): die Symbole des Projekts in eine neue Bibliothek, auflisten, eine Gruppe als Paket ausgeben, wieder einlesen
//! (gleich = überspringen, ersetzen nur auf Verlangen), und im Modus „Fragen“ nur die Vorschau.

use mscore::ai::agents::Store;
use mscore::ai::flow::Mode;
use mscore::Workspace;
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
    let dir = std::env::temp_dir().join(format!("mscore-ai-symbols-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.schemagpt.json"), dir.join("Mehrzweckhalle_Nord.schemagpt.json")).unwrap();
    let mut w = Workspace::open(&dir.join("Mehrzweckhalle_Nord.ewf"));
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(dir.join("auftraege"));
    let z = w.ai_new_task(1).unwrap();

    // Pfade müssen ganz sein
    assert!(w.ai_tool(z, "import_symbols", &json!({ "source": "Kunde.ewl" })).unwrap_err().contains("ganzen Pfad"));

    // die Symbole des Projekts in eine neue Bibliothek: Kennungen bleiben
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

    // auflisten: die neue Bibliothek ist geladen und beschreibbar
    let (libs, _) = w.ai_tool(z, "list_symbol_libraries", &json!({})).unwrap();
    let lib = libs["libraries"].as_array().unwrap().iter().find(|l| l["name"] == "Halle").cloned().unwrap_or_else(|| panic!("{libs}"));
    assert_eq!(lib["writable"], true);
    assert_eq!(lib["count"].as_u64().unwrap() as usize, all.len());
    let sector = lib["sectors"][0]["code"].as_str().unwrap().to_string();
    let group = lib["sectors"][0]["groups"][0]["code"].as_str().unwrap().to_string();
    let in_group = lib["sectors"][0]["groups"][0]["count"].as_u64().unwrap() as usize;

    // eine Gruppe als Paket, nach Name der Bibliothek; ein zweites Mal nicht überschreiben
    let pkg = dir.join("aus").join("Gruppe.kloxysym");
    let out = json!({ "library": "Halle", "sector": sector, "group": group, "to": pkg.display().to_string() });
    let (r, _) = w.ai_tool(z, "export_symbols", &out).unwrap();
    assert_eq!(r["symbols"].as_u64().unwrap() as usize, in_group, "{r}");
    assert!(pkg.is_file());
    assert!(w.ai_tool(z, "export_symbols", &out).unwrap_err().contains("gibt es schon"));
    assert!(w.ai_tool(z, "export_symbols", &json!({ "library": "Gibtsnicht", "to": pkg.display().to_string() })).unwrap_err().contains("Halle"));

    // wieder einlesen: alles gleich, also überspringen; ersetzen nur mit 'replace'
    let back = json!({ "source": pkg.display().to_string(), "library": "Halle" });
    let (plan, _) = w.ai_tool(z, "preview_symbol_import", &back).unwrap();
    let rows = plan["symbols"].as_array().unwrap();
    assert_eq!(rows.len(), in_group);
    assert!(rows.iter().all(|r| r["same"] == true && r["action"] == "überspringen"), "{plan}");
    let first = rows[0]["id"].as_str().unwrap().to_string();
    let (r, _) = w.ai_tool(z, "import_symbols", &json!({ "source": pkg.display().to_string(), "library": "Halle", "replace": [first] })).unwrap();
    assert_eq!(r["written"], json!([{ "from": first, "id": first }]), "{r}");
    assert_eq!(r["skipped"].as_u64().unwrap() as usize, in_group - 1);
    // eine Kennung, die es in der Quelle nicht gibt
    assert!(w.ai_tool(z, "import_symbols", &json!({ "source": pkg.display().to_string(), "library": "Halle", "replace": ["ZZZ999"] })).unwrap_err().contains("ZZZ999"));

    // im Modus „Fragen“: lesen und Vorschau ja, schreiben nein
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().mode = Mode::Ask;
    assert!(w.ai_tool(z, "preview_symbol_import", &back).is_ok());
    assert!(w.ai_tool(z, "list_symbol_libraries", &json!({})).is_ok());
    assert!(w.ai_tool(z, "import_symbols", &back).unwrap_err().contains("wird nichts gezeichnet"));
    assert!(w.ai_tool(z, "export_symbols", &out).is_err());

    // die Werkzeuge stehen in der Liste des Zeichners
    let specs = mscore::ai::prompt::tool_specs(&w.ai.agents.get(1).unwrap().perms, mscore::ai::prompt::Role::Solo);
    for t in ["list_symbol_libraries", "preview_symbol_import", "import_symbols", "export_symbols"] {
        assert!(specs.iter().any(|s| s.name == t), "{t} fehlt");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
