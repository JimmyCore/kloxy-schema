//! Placing symbols and setting device tags.

use super::fx::Fx;
use serde_json::json;

#[test]
fn place_symbol_opens_the_proposal_and_snaps_to_the_grid() {
    let mut fx = Fx::new_a3("at-place");
    let before = fx.objects();
    let (v, line) = fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 303, "y": 397, "tag": "Q5"}));
    assert!(fx.changed && !fx.cleared);
    // grid of the sheet: 10 pt from its origin (40, 114), like the devices already on it
    assert_eq!(line, "ETK001 -Q5 platziert (300, 394)");
    assert_eq!(v["tag"], "-Q5");
    assert_eq!(v["handle"], fx.handle_at(before));
    assert_eq!(v["pins"][0], json!({"text": "A1", "x": 300.0, "y": 394.0}));
    assert_eq!(v["pins"][1], json!({"text": "A2", "x": 300.0, "y": 354.0}));
    assert!(v.get("moved").is_none(), "without a sheet layout the given height stays");
    let p = fx.proposal.take().expect("proposal opened");
    assert_eq!((p.session_id, p.agent.as_str(), p.page), (1, "Zeichner", 10));
    assert!(fx.objects() > before);
    let s = fx.session.as_mut().unwrap();
    assert!(v["handle"].as_u64().unwrap() >= kxewf::model::handle(p.new_from(s, 10)), "the new device is new for the proposal");
    // one device, however many objects it has
    let adds: Vec<kxmodel::op::Op> = p
        .changes(s)
        .into_iter()
        .flat_map(|c| match c {
            kxmodel::op::Change::Page { page: 10, ops } => ops,
            _ => Vec::new(),
        })
        .filter(|o| o.act == kxmodel::op::Act::Add)
        .collect();
    assert_eq!(adds.iter().filter(|o| matches!(&o.elem, kxmodel::op::Elem::Device { tag, .. } if tag == "-Q5")).count(), 1, "{adds:?}");
    assert!(p.new_findings(s, None, &fx.libs).is_empty(), "a clean placement is acceptable");
}

#[test]
fn place_symbol_checks_its_input() {
    let mut fx = Fx::new_a3("at-place-err");
    assert_eq!(fx.err("place_symbol", json!({"symbol_id": "ETK001", "y": 400})), "Parameter 'path' oder 'x' fehlt");
    assert_eq!(fx.err("place_symbol", json!({"x": 1, "y": 400})), "Parameter 'symbol_id' fehlt");
    assert_eq!(fx.err("place_symbol", json!({"symbol_id": "NOPE", "x": 300, "y": 400})), "Symbol 'NOPE' nicht gefunden. Erst search_symbols verwenden.");
    assert_eq!(fx.err("place_symbol", json!({"symbol_id": "ETK001", "x": 5000, "y": 400})), "Punkt (5000, 404) liegt ausserhalb des Blatts (x 0..1680, y 0..1188)");
    assert!(!fx.changed);
    // the failed calls still opened the proposal: nothing was drawn
    assert!(fx.proposal.as_ref().unwrap().count(fx.session.as_ref().unwrap()).is_empty());
}

#[test]
fn tag_prefix_is_kept_and_set_device_tag_changes_it() {
    let mut fx = Fx::new_a3("at-tag");
    let (v, _) = fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 300, "y": 400, "tag": "=A+B-Q7"}));
    assert_eq!(v["tag"], "=A+B-Q7");
    let h = v["handle"].as_u64().unwrap();
    let (v, line) = fx.ok("set_device_tag", json!({"handle": h, "tag": "-K9"}));
    assert_eq!((v, line.as_str()), (json!({"ok": true}), "Kennzeichen -K9"));
    let (v, _) = fx.ok("get_page", json!({}));
    assert!(v["devices"].as_array().unwrap().iter().any(|d| d["handle"] == h && d["tag"] == "-K9"));
    assert_eq!(fx.err("set_device_tag", json!({"handle": 99999, "tag": "K10"})), "Handle ist kein Gerät");
    assert_eq!(fx.err("set_device_tag", json!({"tag": "K10"})), "Parameter 'handle' fehlt");
}
