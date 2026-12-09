//! Changing existing objects: move, delete, locked parts, stable handles.

use super::fx::Fx;
use serde_json::json;

#[test]
fn existing_objects_move_snapped_and_delete_with_counts() {
    let mut fx = Fx::new_a3("at-edit");
    let (v, _) = fx.ok("get_page", json!({}));
    let wire = |i: usize| v["wires"][i]["handle"].as_u64().unwrap();
    let (w0, w1) = (wire(0), wire(1));
    let before_line = fx.session.as_ref().unwrap().doc(10).unwrap().objects[fx.slot(w0)].raw_nums("line").unwrap();
    let (v, line) = fx.ok("move_objects", json!({"handles": [w0], "dx": 13, "dy": -7}));
    assert_eq!((v, line.as_str()), (json!({"ok": true, "dx": 10.0, "dy": -10.0}), "1 verschoben (10, -10)"));
    let after_line = fx.session.as_ref().unwrap().doc(10).unwrap().objects[fx.slot(w0)].raw_nums("line").unwrap();
    // moved like the arrow keys move it: snapped down by one grid step, its ends stay connected by following wires
    assert_eq!((after_line[1], after_line[3]), (before_line[1] - 10.0, before_line[3] - 10.0));
    let count = fx.proposal.as_ref().unwrap().count(fx.session.as_ref().unwrap());
    assert!(count.changed >= 1 && count.removed == 0, "{count:?}");
    assert!(fx.changed && !fx.cleared);

    let n = fx.objects();
    let (v, line) = fx.ok("delete_objects", json!({"handles": [w1]}));
    assert_eq!(line, "1 gelöscht (1 Objekte)");
    assert_eq!(v["removed_objects"], 1);
    assert!(v.get("note").is_none(), "the other handles stay valid");
    assert_eq!(fx.objects(), n - 1);
    assert!(fx.cleared && fx.changed);
    let c = fx.proposal.as_ref().unwrap().count(fx.session.as_ref().unwrap());
    assert_eq!((c.removed, c.changed, c.added), (1, count.changed, count.added), "the move as before, one wire deleted");
}

#[test]
fn deleting_new_objects_keeps_the_boundary_and_counts_no_removal() {
    let mut fx = Fx::new_a3("at-delnew");
    let n = fx.objects();
    let (v, _) = fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 300, "y": 400}));
    let h = v["handle"].as_u64().unwrap();
    let size = fx.objects() - n;
    let (v, line) = fx.ok("delete_objects", json!({"handles": [h]}));
    assert_eq!(v["removed_objects"], size);
    assert_eq!(line, format!("1 gelöscht ({size} Objekte)"));
    assert_eq!(fx.objects(), n);
    let c = fx.proposal.as_ref().unwrap().count(fx.session.as_ref().unwrap());
    assert_eq!((c.added, c.removed), (0, 0), "placed and deleted again: nothing new, nothing gone");
}

#[test]
fn locked_or_missing_handles_are_refused() {
    let mut fx = Fx::new_a3("at-locked");
    let n = fx.objects();
    let form = fx.handle_at(0);
    assert_eq!(fx.err("move_objects", json!({"handles": [form], "dx": 10, "dy": 0})), format!("Handle {form} ist ein gesperrtes Formularteil und darf nicht geändert werden"));
    assert_eq!(fx.err("move_objects", json!({"handles": [], "dx": 10, "dy": 0})), "Keine Handles angegeben");
    assert_eq!(fx.err("move_objects", json!({"handles": [99999], "dx": 10, "dy": 0})), "Handle 99999 gibt es auf Blatt 10 nicht (gelöscht oder von einem anderen Blatt)");
    assert_eq!(fx.err("move_objects", json!({"handles": [0], "dx": 10, "dy": 0})), "Handle 0 gibt es auf Blatt 10 nicht (gelöscht oder von einem anderen Blatt)");
    assert_eq!(fx.err("move_objects", json!({"handles": ["a"], "dx": 10, "dy": 0})), "Falscher Wert (string \"a\"), erwartet eine ganze Zahl");
    assert_eq!(fx.err("delete_objects", json!({})), "Parameter 'handles' fehlt");
    assert_eq!(fx.err("delete_objects", json!({"handles": [form]})), format!("Handle {form} ist ein gesperrtes Formularteil und darf nicht geändert werden"));
    assert_eq!(fx.objects(), n);
    assert!(!fx.changed && !fx.cleared);
}

#[test]
fn handles_stay_valid_when_objects_before_them_are_deleted() {
    let mut fx = Fx::sample("at-ids", 102);
    let (v, _) = fx.ok("get_page", json!({}));
    let wires = v["wires"].as_array().unwrap().clone();
    assert!(wires.len() >= 3);
    let (first, last) = (wires[0]["handle"].as_u64().unwrap(), wires[wires.len() - 1]["handle"].as_u64().unwrap());
    let x0 = wires[wires.len() - 1]["line"][0].as_f64().unwrap();
    let dev = v["devices"][0]["handle"].as_u64().unwrap();
    let tag = v["devices"][0]["tag"].clone();
    // delete a wire earlier on the sheet: the other objects move up, their handles stay
    fx.ok("delete_objects", json!({"handles": [first]}));
    fx.ok("move_objects", json!({"handles": [last], "dx": 10, "dy": 0}));
    let (v, _) = fx.ok("get_page", json!({}));
    let w = v["wires"].as_array().unwrap().iter().find(|w| w["handle"] == last).expect("the same wire under the same handle");
    assert_eq!(w["line"][0].as_f64().unwrap(), x0 + 10.0);
    assert!(v["devices"].as_array().unwrap().iter().any(|d| d["handle"] == dev && d["tag"] == tag));
    assert!(!v["wires"].as_array().unwrap().iter().any(|w| w["handle"] == first));
    assert_eq!(fx.err("delete_objects", json!({"handles": [first]})), format!("Handle {first} gibt es auf Blatt 102 nicht (gelöscht oder von einem anderen Blatt)"));
    // a new text gets a new handle that did not exist before
    fx.ok("add_link", json!({"x": 200, "y": 300, "url": "https://example.com"}));
    let (v, _) = fx.ok("get_page", json!({}));
    let link = v["texts"].as_array().unwrap().iter().find(|t| t["text"] == "https://example.com").expect("the link")["handle"].as_u64().unwrap();
    assert!(wires.iter().all(|w| w["handle"].as_u64() != Some(link)));
    fx.ok("set_text", json!({"handle": link, "text": "https://example.org"}));
}
