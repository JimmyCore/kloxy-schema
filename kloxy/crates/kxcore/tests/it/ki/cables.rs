//! The AI adds, renames and deletes cables without a symbol through the functions of the cable list, inside its
//! proposal; an EWF project refuses with the reason. On the sample project Mehrzweckhalle Nord.

use super::both::{ai_task, on_both};
use kxcore::{exec, Workspace};
use serde_json::{json, Value};

fn cable_rows(w: &mut Workspace, z: u64, query: &str) -> Vec<Value> {
    let (v, _) = w.ai_tool(z, "read_list", &json!({ "kind": "kabel", "query": query })).unwrap();
    v["rows"].as_array().cloned().unwrap_or_default()
}

#[test]
fn the_agent_adds_renames_and_deletes_cables_in_its_proposal() {
    let (ewf, kloxy) = on_both("ai-cables", |mut w| {
        let z = ai_task(&mut w);
        let add = json!({ "cables": [{ "page": 104, "data": [{ "field": "cable_length", "value": "18 m" }, { "field": "cable_laying", "value": "Trasse" }] }] });
        let r = w.ai_tool(z, "add_cables", &add);
        if w.doc.kloxy.is_none() {
            assert!(!w.proposal_open(), "a refused step leaves no proposal");
            return r.map(|(_, m)| m);
        }
        let (v, line) = r.expect("added");
        assert_eq!(line, "Kabel -W1 angelegt.");
        assert!(w.proposal_open(), "in the proposal");
        let id = v["cables"][0].clone();
        let row = cable_rows(&mut w, z, "W1").into_iter().find(|r| r["cable"] == id).expect("its row");
        assert!(row["cells"].as_array().unwrap().iter().any(|c| c == "18"), "the length in its row: {row}");

        let (_, line) = w.ai_tool(z, "rename_cable", &json!({ "cable": id, "tag": "W9" })).unwrap();
        assert_eq!(line, "Kabel -W1 heisst jetzt -W9.");
        assert!(w.ai_tool(z, "add_cables", &json!({ "cables": [{ "page": 104, "data": [{ "field": "cable_length", "value": "lang" }] }] })).is_err());

        let drawn = cable_rows(&mut w, z, "104W2").first().map(|r| r["cable"].clone()).expect("a drawn cable");
        let (_, line) = w.ai_tool(z, "delete_cables", &json!({ "cables": [drawn] })).unwrap();
        assert!(line.contains("Mit Kabelsymbol und Adern auf den Blättern: -104W2"), "{line}");

        w.discard_proposal();
        assert!(cable_rows(&mut w, z, "W9").is_empty(), "discarding takes the new cable back");
        assert_eq!(cable_rows(&mut w, z, "104W2").len(), 1, "and the deleted one");

        w.ai_tool(z, "add_cables", &add).unwrap();
        w.accept_proposal().unwrap();
        assert_eq!(cable_rows(&mut w, z, "W1").len(), 1);
        assert!(exec(&mut w, "edit.undo").ok);
        assert!(cable_rows(&mut w, z, "W1").is_empty(), "accepting is one undo step");
        Ok(line)
    });
    assert_eq!(ewf, Err(kxewf::session::store::EWF_CABLES.to_string()));
    assert!(kloxy.is_ok(), "{kloxy:?}");
}
