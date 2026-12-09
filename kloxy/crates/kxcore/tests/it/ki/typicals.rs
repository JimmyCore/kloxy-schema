//! Typicals: eine Gruppe in einem Werkzeugaufruf, an Kopien von Mehrzweckhalle Nord, ohne Modell.

use kxagents::agents::Store;
use kxcore::Workspace;
use kxtest::Projekt;
use serde_json::json;

/// Arbeitskopie (als `_p` halten) und der Kern darauf, mit den mitgelieferten Agenten.
fn open_copy(p: Projekt) -> (Projekt, Workspace) {
    let mut w = Workspace::open(p.path());
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(p.dir().join("auftraege"));
    (p, w)
}

fn open(tag: &str) -> (Projekt, Workspace) {
    open_copy(Projekt::mehrzweckhalle(&format!("typicals-{tag}")))
}

#[test]
fn a_heating_group_on_a_new_page_in_one_call() {
    let (_p, mut w) = open("group");
    let first = w.doc.session.as_ref().unwrap().page_list()[0].0;
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = first;
    let (list, _) = w.ai_tool(z, "list_typicals", &json!({})).unwrap();
    println!("{}", list);
    let pages_before = w.doc.session.as_ref().unwrap().page_list().len();
    let t0 = std::time::Instant::now();
    let (v, line) = w
        .ai_tool(z, "build_typicals", &json!({ "new_page": "Heizgruppe 1", "items": [{ "typical": "Pumpe 3~", "label": "Vorlaufpumpe" }, { "typical": "Fühler PT100", "label": "Vorlauf" }, { "typical": "Abgang 1~", "label": "Stellantrieb" }] }))
        .unwrap();
    println!("{line}\n{v:#}\n{:?}", t0.elapsed());
    assert_eq!(w.doc.session.as_ref().unwrap().page_list().len(), pages_before + 1, "neues Blatt");
    assert_eq!(v["placed"].as_array().unwrap().len(), 3);
    assert!(v["errors"].as_array().unwrap().is_empty(), "{v}");
    assert!(w.doc.proposal.current.is_some(), "ein Vorschlag");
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
    let (_p, mut w) = open("copy");
    let pages = w.doc.session.as_ref().unwrap().page_list();
    let src = pages.iter().find(|p| p.0 >= 10).unwrap().0;
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = src;
    let (v, line) = w.ai_tool(z, "copy_pages", &json!({ "pages": [src] })).unwrap();
    println!("{line}\n{v}");
    let to = v["copied"][0]["to"].as_i64().unwrap();
    assert_eq!(w.doc.session.as_ref().unwrap().page_list().len(), pages.len() + 1);
    assert!(w.doc.proposal.current.is_some());
    assert!(w.gate_state().is_ok(), "eine Kopie bringt keine neuen Befunde: {:?}", w.gate_state());
    let (_, l) = w.ai_tool(z, "delete_pages", &json!({ "pages": [to] })).unwrap();
    assert!(l.contains(&to.to_string()));
    assert_eq!(w.doc.session.as_ref().unwrap().page_list().len(), pages.len());
    let (pl, _) = w.ai_tool(z, "list_plants", &json!({})).unwrap();
    assert!(pl["plants"].is_array());
    // verwerfen bringt alles zurück
    w.discard_proposal();
    assert_eq!(w.doc.session.as_ref().unwrap().page_list(), pages);
}

/// Ein Feldgerät nach Rolle: „Stellventil“ heisst in der Bibliothek anders, build_typicals nimmt das Ventil
/// und sagt, welches (Messlatte Heizgruppe: bisher 13 Einzelsymbole von Hand).
#[test]
fn a_field_device_is_found_by_its_role() {
    let (_p, mut w) = open_copy(Projekt::mehrzweckhalle("typicals-rolle"));
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = 1;
    let (v, line) = w
        .ai_tool(
            z,
            "build_typicals",
            &json!({ "new_page": "H01 Heizgruppe", "items": [{ "typical": "Pumpe 3~", "label": "Umwälzpumpe" }, { "typical": "Vorlauffühler PT100" }, { "typical": "Stellventil" }] }),
        )
        .unwrap();
    assert_eq!(v["placed"].as_array().map(|a| a.len()), Some(3), "{v}");
    assert!(v["errors"].as_array().is_some_and(|a| a.is_empty()), "{v}");
    assert_eq!(v["placed"][2]["typical"], "Stellventil → Magnetventil ext.", "das Modell sieht, welches Gerät es wurde: {v}");
    assert!(line.contains("3 Typicals"), "{line}");
    assert!(w.gate_state().is_ok(), "{:?}", w.gate_state());
}
