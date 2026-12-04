//! Typicals (Z2): eine Gruppe in einem Werkzeugaufruf, an einer Kopie von testdata/Schema_A3.ewf, ohne Modell.

use mscore::ai::agents::Store;
use mscore::Workspace;
use serde_json::json;

fn copy_dir(src: &std::path::Path, dst: &std::path::Path) {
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

fn open(tag: &str) -> Workspace {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    let dst = std::env::temp_dir().join(format!("mscore-typicals-{tag}-{}", std::process::id())).join("Schema_A3.ewf");
    let _ = std::fs::remove_dir_all(dst.parent().unwrap());
    copy_dir(&src, &dst);
    let mut w = Workspace::open(&dst);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(dst.parent().unwrap().join("auftraege"));
    w
}

#[test]
fn a_heating_group_on_a_new_page_in_one_call() {
    let mut w = open("group");
    let first = w.session.as_ref().unwrap().page_list()[0].0;
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = first;
    let (list, _) = w.ai_tool(z, "list_typicals", &json!({})).unwrap();
    println!("{}", list);
    let pages_before = w.session.as_ref().unwrap().page_list().len();
    let t0 = std::time::Instant::now();
    let (v, line) = w
        .ai_tool(z, "build_typicals", &json!({ "new_page": "Heizgruppe 1", "items": [{ "typical": "Pumpe 3~", "label": "Vorlaufpumpe" }, { "typical": "Fühler PT100", "label": "Vorlauf" }, { "typical": "Abgang 1~", "label": "Stellantrieb" }] }))
        .unwrap();
    println!("{line}\n{v:#}\n{:?}", t0.elapsed());
    assert_eq!(w.session.as_ref().unwrap().page_list().len(), pages_before + 1, "neues Blatt");
    assert_eq!(v["placed"].as_array().unwrap().len(), 3);
    assert!(v["errors"].as_array().unwrap().is_empty(), "{v}");
    assert!(w.ai.proposal.is_some(), "ein Vorschlag");
    assert!(w.gate_state().is_ok(), "Prüf-Tor frei: übernimmt im Modus Automatisch selbst");
    match w.gate_state() {
        Ok(()) => println!("Prüf-Tor: ok"),
        Err(f) => println!("Prüf-Tor: {f:?}"),
    }
    // unbekannt: Fehler mit der Liste, nichts gezeichnet
    let e = w.ai_tool(z, "build_typicals", &json!({ "items": ["Kaffeemaschine"] })).unwrap_err();
    assert!(e.contains("Pumpe 3~"), "{e}");
}

#[test]
fn a_drafter_copies_and_deletes_sheets_in_one_call() {
    let mut w = open("copy");
    let pages = w.session.as_ref().unwrap().page_list();
    let src = pages.iter().find(|p| p.0 >= 10).unwrap().0;
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = src;
    let (v, line) = w.ai_tool(z, "copy_pages", &json!({ "pages": [src] })).unwrap();
    println!("{line}\n{v}");
    let to = v["copied"][0]["to"].as_i64().unwrap();
    assert_eq!(w.session.as_ref().unwrap().page_list().len(), pages.len() + 1);
    assert!(w.ai.proposal.is_some());
    assert!(w.gate_state().is_ok(), "eine Kopie bringt keine neuen Befunde: {:?}", w.gate_state());
    let (_, l) = w.ai_tool(z, "delete_pages", &json!({ "pages": [to] })).unwrap();
    assert!(l.contains(&to.to_string()));
    assert_eq!(w.session.as_ref().unwrap().page_list().len(), pages.len());
    let (pl, _) = w.ai_tool(z, "list_plants", &json!({})).unwrap();
    assert!(pl["plants"].is_array());
    // verwerfen bringt alles zurück
    w.discard_proposal();
    assert_eq!(w.session.as_ref().unwrap().page_list(), pages);
}
