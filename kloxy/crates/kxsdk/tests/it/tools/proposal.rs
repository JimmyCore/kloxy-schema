//! The proposal: who owns it, what the gate reports, discarding.

use super::fx::Fx;
use serde_json::json;

#[test]
fn a_foreign_proposal_blocks_other_sessions() {
    let mut fx = Fx::new_a3("at-foreign");
    fx.ok("add_junction", json!({"x": 300, "y": 500}));
    let r = fx.call_as(2, "Prüfer", "add_junction", json!({"x": 310, "y": 500}));
    assert_eq!(r.err().unwrap(), "Ein anderer Vorschlag (Zeichner) ist offen. Der Nutzer muss ihn zuerst übernehmen oder verwerfen.");
    // reading is still allowed for everyone
    assert!(fx.call_as(2, "Prüfer", "get_page", json!({})).is_ok());
}

#[test]
fn check_consistency_reports_only_new_findings_while_a_proposal_is_open() {
    let mut fx = Fx::new_a3("at-check");
    // a lone junction on no wire is a new finding of the connection check (the gate before accepting)
    fx.ok("add_junction", json!({"x": 300, "y": 500}));
    let (v, line) = fx.ok("check_consistency", json!({}));
    assert_eq!(v["new_findings"], json!(["Verbindung Blatt 10: Verbindungspunkt liegt auf keiner Leitung"]));
    assert_eq!(v["total_findings"], fx.proposal.as_ref().unwrap().base_findings.len() + 1);
    assert_eq!(line, "Konsistenz geprüft: 1 neuer Befund");
    // nothing changed: no proposal, nothing new
    let mut fx = Fx::new_a3("at-check2");
    fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 300, "y": 400}));
    let (v, line) = fx.ok("check_consistency", json!({}));
    assert_eq!(v["new_findings"], json!([]));
    assert_eq!(line, "Konsistenz geprüft: ok");
}

#[test]
fn discarding_restores_the_document_exactly() {
    let mut fx = Fx::new_a3("at-discard");
    let n = fx.objects();
    let before = fx.ok("get_page", json!({})).0;
    let (a, b) = (fx.handle_at(120), fx.handle_at(121));
    fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 300, "y": 400, "tag": "-Q1"}));
    fx.ok("draw_wire", json!({"points": [[300, 400], [300, 500]]}));
    fx.ok("move_objects", json!({"handles": [a], "dx": 20, "dy": 0}));
    fx.ok("delete_objects", json!({"handles": [b]}));
    assert_ne!(fx.ok("get_page", json!({})).0, before);
    let p = fx.proposal.take().unwrap();
    assert_eq!(p.discard(fx.session.as_mut().unwrap()), 0);
    assert_eq!(fx.objects(), n);
    assert_eq!(fx.ok("get_page", json!({})).0, before);
}
