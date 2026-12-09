//! Company standard tools and the gate that counts new deviations.

use super::fx::{with_kasten_a3, Fx};
use kxsdk::standard::drawing::Standard;
use serde_json::json;

fn only_wires(width: f64) -> Standard {
    Standard { check_texts: false, check_grid: false, check_terminals: false, check_bands: false, check_symbols: false, wire_width: width, ..Default::default() }
}

#[test]
fn standard_tools_find_and_fix_and_the_gate_counts_new_deviations() {
    let mut fx = Fx::new_a3("at-std");
    assert_eq!(fx.err("check_standard", json!({})), "Kein Firmenstandard eingerichtet (Einstellungen › Firmenstandard)");
    fx.standard = Some(only_wires(2.0));
    let (v, line) = fx.ok("check_standard", json!({}));
    let f = v["findings"].as_array().unwrap();
    assert!(!f.is_empty() && f[0]["rule"] == "Leitungen" && f[0]["fixable"] == true, "{v}");
    assert!(line.contains("Abweichung"), "{line}");
    // a proposal starts; one more 1 pt wire of the AI is a new deviation, the gate says so (drawn by the tool: what
    // happens beside the AI's tools is the user's work and does not count)
    fx.ok("place_symbol", json!({"symbol_id": "ETK001", "x": 300, "y": 400}));
    fx.ok("draw_wire", json!({"points": [[100, 100], [100, 160]]}));
    let std = fx.standard.clone();
    let s = fx.session.as_mut().unwrap();
    let p = fx.proposal.take().unwrap();
    let nf = p.new_findings(s, std.as_ref(), &fx.libs);
    assert!(nf.iter().any(|x| x.starts_with("Standard Leitungen Blatt 10: ") && x.contains("statt")), "{nf:?}");
    fx.proposal = Some(p);
    // fixing counts as an improvement: no new standard deviation any more
    let (v, line) = fx.ok("fix_standard", json!({"rule": "Leitungen"}));
    assert!(v["applied"].as_u64().unwrap() > 0 && line.starts_with("Standard angewendet"), "{v}");
    assert!(fx.cleared);
    let s = fx.session.as_mut().unwrap();
    let p = fx.proposal.take().unwrap();
    assert!(p.new_findings(s, std.as_ref(), &fx.libs).iter().all(|x| !x.starts_with("Standard")), "{:?}", p.new_findings(s, std.as_ref(), &fx.libs));
    let (v, _) = {
        fx.proposal = Some(p);
        fx.ok("check_standard", json!({}))
    };
    assert_eq!(v["findings"], json!([]));
    assert_eq!(fx.ok("fix_standard", json!({})).1, "Standard: nichts zu korrigieren");
}

#[test]
fn the_feeders_texts_follow_the_standard_sizes() {
    // the old box library (cable cores, terminals, devices) carries 12 pt tags and 9 pt other texts: chosen through the
    // roles of the company standard, the feeder adds no new text deviation
    let mut fx = with_kasten_a3("at-fd-texts");
    let mut std = Standard { check_wires: false, check_grid: false, check_terminals: false, check_bands: false, check_symbols: false, ..Default::default() };
    for t in std.texts.iter_mut() {
        t.size = Some(if t.kind == "sKen" { 12.0 } else { 9.0 });
    }
    for (role, id) in [("klemme.erste", "FKX001"), ("klemme.folgende", "FKX002"), ("klemme.pe", "FKX004"), ("klemme.n", "FKX003"), ("leiter.erste", "FKW001"), ("leiter.folgende", "FKW002")] {
        std.symbol_roles.insert(role.into(), id.into());
    }
    fx.standard = Some(std);
    fx.ok("place_field_feeder", json!({"device": "Pumpe 3~", "x": 1480, "y": 704}));
    let (v, _) = fx.ok("check_consistency", json!({}));
    assert_eq!(v["new_findings"], json!([]), "{v}");
}
