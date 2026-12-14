//! Typicals: a group in one tool call, on copies of Mehrzweckhalle Nord, without a model.

use super::both::on_both;
use serde_json::{json, Value};

/// What was set, by typical and how many steps each took. The tags in the lines differ: the kloxy twin numbers by path.
fn placed(v: &Value) -> Value {
    json!(v["placed"].as_array().unwrap().iter().map(|p| (p["typical"].clone(), p["done"].as_array().map_or(0, |d| d.len()))).collect::<Vec<_>>())
}

/// The same on an EWF project and on its kloxy twin: what the tool gives and what is on the sheets afterwards.
fn same_on_both(tag: &str, body: impl Fn(kxcore::Workspace) -> Vec<Value>) {
    let (ewf, kloxy) = on_both(tag, body);
    assert_eq!(ewf, kloxy);
}

#[test]
fn a_heating_group_on_a_new_page_in_one_call() {
    same_on_both("gruppe", |mut w| {
        let first = w.doc.page_nums()[0];
        let z = w.ai_new_task(1).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = first;
        let (list, _) = w.ai_tool(z, "list_typicals", &json!({})).unwrap();
        let pages_before = w.doc.page_nums().len();
        let (v, line) = w
            .ai_tool(z, "build_typicals", &json!({ "new_page": "Heizgruppe 1", "items": [{ "typical": "Pumpe 3~", "label": "Vorlaufpumpe" }, { "typical": "Fühler PT100", "label": "Vorlauf" }, { "typical": "Abgang 1~", "label": "Stellantrieb" }] }))
            .unwrap();
        assert_eq!(w.doc.page_nums().len(), pages_before + 1, "neues Blatt");
        assert_eq!(v["placed"].as_array().unwrap().len(), 3);
        assert!(v["errors"].as_array().unwrap().is_empty(), "{v}");
        assert!(w.doc.proposal.current.is_some(), "ein Vorschlag");
        assert!(w.gate_state().is_ok(), "Prüf-Tor frei: übernimmt im Modus Automatisch selbst");
        // unknown: error with the list, nothing drawn
        let e = w.ai_tool(z, "build_typicals", &json!({ "items": ["Kaffeemaschine"] })).unwrap_err();
        assert!(e.contains("Pumpe 3~"), "{e}");
        // discarding takes the sheet and everything on it back
        w.discard_proposal();
        assert_eq!(w.doc.page_nums().len(), pages_before);
        vec![list, placed(&v), json!(line)]
    });
}

#[test]
fn a_drafter_copies_and_deletes_sheets_in_one_call() {
    same_on_both("kopie", |mut w| {
        let pages = w.doc.book_pages();
        let src = pages.iter().find(|p| p.0 >= 10).unwrap().0;
        let z = w.ai_new_task(1).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = src;
        let (v, _) = w.ai_tool(z, "copy_pages", &json!({ "pages": [src] })).unwrap();
        let to = v["copied"][0]["to"].as_i64().unwrap();
        assert_eq!(w.doc.book_pages().len(), pages.len() + 1);
        assert!(w.doc.proposal.current.is_some());
        assert!(w.gate_state().is_ok(), "eine Kopie bringt keine neuen Befunde: {:?}", w.gate_state());
        let (_, l) = w.ai_tool(z, "delete_pages", &json!({ "pages": [to] })).unwrap();
        assert!(l.contains(&to.to_string()));
        assert_eq!(w.doc.book_pages().len(), pages.len());
        let (pl, _) = w.ai_tool(z, "list_plants", &json!({})).unwrap();
        assert!(pl["plants"].is_array());
        // discarding brings everything back
        w.discard_proposal();
        assert_eq!(w.doc.book_pages(), pages);
        vec![v, pl]
    });
}

/// A field device by role: "Stellventil" is called something else in the library, build_typicals takes the valve
/// and says which one.
#[test]
fn a_field_device_is_found_by_its_role() {
    same_on_both("rolle", |mut w| {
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
        vec![placed(&v)]
    });
}
