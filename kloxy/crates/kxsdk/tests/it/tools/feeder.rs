//! Field devices and the field feeder tool.

use super::fx::with_kasten_a3;
use kxsdk::standard::drawing::Standard;
use serde_json::json;

#[test]
fn field_devices_are_listed_from_the_company_library() {
    let mut fx = with_kasten_a3("at-fd-list");
    let (v, _) = fx.ok("list_field_devices", json!({}));
    let names: Vec<&str> = v["devices"].as_array().unwrap().iter().map(|d| d["device"].as_str().unwrap()).collect();
    assert!(names.contains(&"Pumpe 3~") && names.contains(&"Fühler 2-Leiter passiv"), "{names:?}");
    assert!(!names.contains(&"Drehstrom-Motor 3~") || names.len() >= 8);
    assert_eq!(v["bands"]["cable_below_terminals"], 40.0);
    let pump = v["devices"].as_array().unwrap().iter().find(|d| d["device"] == "Pumpe 3~").unwrap();
    assert_eq!(pump["conductors"], 4);
    assert_eq!(pump["pins"][3], json!({"name": "PE", "dx": 60.0}));
}

#[test]
fn the_feeder_tool_draws_terminals_cable_and_device_in_their_bands() {
    let mut fx = with_kasten_a3("at-fd-place");
    assert!(fx.err("place_field_feeder", json!({"device": "Gibt es nicht", "x": 1480, "y": 704})).contains("Verfügbar: "));
    let (v, line) = fx.ok("place_field_feeder", json!({"device": "Pumpe 3~", "x": 1480, "y": 704}));
    assert!(fx.changed && !fx.cleared);
    assert!(line.starts_with("Feldabgang Pumpe 3~ gesetzt (Klemmenlinie y 704)"), "{line}");
    assert_eq!(v["terminal_line_y"], 704.0);
    assert_eq!(v["terminals"].as_array().unwrap().len(), 4);
    assert_eq!(v["conductors"][0], json!({"name": "U1", "x": 1480.0, "stub_top_y": 724.0}));
    assert!(v["cable"].as_str().unwrap().starts_with("-W") && v["device_tag"].as_str().unwrap().starts_with("-M"), "{v}");
    // the bands: terminals 704, cable 664, device pins 644
    let s = fx.session.as_ref().unwrap();
    let rows = kxsdk::wiring::feeder::terminal_rows(s.doc(11).unwrap());
    assert!(rows.iter().any(|r| r.0 == 704.0 && r.1.len() == 4 && r.1[0] == 1480.0), "{rows:?}");
    assert!(kxsdk::wiring::feeder::check_bands(s.doc(11).unwrap(), &Default::default()).is_empty());
    assert!(fx.proposal.is_some(), "the feeder is part of a proposal");
    // not on the sheet
    assert!(fx.err("place_field_feeder", json!({"device": "Pumpe 3~", "x": 5000, "y": 704})).contains("ausserhalb"));
}

#[test]
fn a_placed_feeder_passes_the_gate_and_the_standard() {
    let mut fx = with_kasten_a3("at-fd-gate");
    fx.standard = Some(Standard { check_texts: false, ..Default::default() });
    fx.ok("place_field_feeder", json!({"device": "Pumpe 1~", "x": 1480, "y": 704}));
    let (v, line) = fx.ok("check_consistency", json!({}));
    assert_eq!(v["new_findings"], json!([]), "{v}");
    assert_eq!(line, "Konsistenz geprüft: ok");
    // grid, bands, terminals: the standard has nothing to say about the new feeder
    let (v, _) = fx.ok("check_standard", json!({}));
    assert_eq!(v["findings"], json!([]), "{v}");
}
