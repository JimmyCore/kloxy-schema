//! Reading tools: they change nothing, describe symbols and pages, and fail politely.

use super::fx::Fx;
use kxsdk::tools::{cached_symbol, sym_index};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

#[test]
fn reading_tools_change_nothing() {
    let mut fx = Fx::new_a3("at-read");
    let (v, line) = fx.ok("list_pages", json!({}));
    assert_eq!(line, "Blattliste gelesen");
    assert!(v.as_array().unwrap().iter().any(|p| p["page"] == 10 && p["title"] == "Einspeisung"));
    let (v, line) = fx.ok("get_page", json!({}));
    assert_eq!(line, "Blatt 10 gelesen");
    assert_eq!(v["page"], 10);
    assert!(!v["devices"].as_array().unwrap().is_empty());
    assert!(v["wires_total"].as_u64().unwrap() > 0);
    assert_eq!(v["paper"].as_array().unwrap().len(), 4);
    let (_, line) = fx.ok("get_page", json!({"page": 2}));
    assert_eq!(line, "Blatt 2 gelesen");
    let (v, _) = fx.ok("check_consistency", json!({}));
    assert_eq!(v["new_findings"], json!([]));
    assert!(fx.proposal.is_none(), "reading opens no proposal");
    assert!(!fx.changed && !fx.cleared);
}

#[test]
fn symbols_are_described() {
    let mut fx = Fx::new_a3("at-sym");
    let (v, line) = fx.ok("get_symbol", json!({"symbol_id": "etk001"}));
    assert_eq!(line, "Symbol ETK001 gelesen");
    assert_eq!(v["kind"], "MKon_K");
    assert_eq!(v["pins"][1], json!({"text": "A2", "dx": 0.0, "dy": -40.0}));
    assert_eq!(fx.err("get_symbol", json!({"symbol_id": "NOPE"})), "Symbol 'NOPE' nicht gefunden");
    assert!(fx.index.is_some(), "the symbol index is built once and kept");
}

#[test]
fn without_document_everything_fails_politely() {
    let mut fx = Fx::new_a3("at-nodoc");
    fx.session = None;
    assert_eq!(fx.err("list_pages", json!({})), "Kein Dokument geöffnet");
    assert_eq!(fx.err("get_page", json!({})), "Kein Dokument geöffnet");
    assert_eq!(fx.err("check_consistency", json!({})), "Kein Dokument geöffnet");
    assert_eq!(fx.err("add_junction", json!({"x": 10, "y": 10})), "Kein Dokument geöffnet");
    assert!(fx.proposal.is_none());
}

#[test]
fn unknown_tool_is_named() {
    let mut fx = Fx::new_a3("at-unknown");
    assert_eq!(fx.err("frobnicate", json!({})), "Unbekanntes Werkzeug 'frobnicate'");
}

#[test]
fn symbol_index_follows_the_cache_until_it_is_reset() {
    let mut fx = Fx::new_a3("at-index");
    let a = sym_index(&mut fx.index, &fx.libs);
    let b = sym_index(&mut fx.index, &fx.libs);
    assert!(Rc::ptr_eq(&a, &b));
    assert!(a.iter().any(|s| s.id == "ETK001" && s.group.starts_with("Elektrotechnik")));
    fx.index = None;
    assert!(!Rc::ptr_eq(&a, &sym_index(&mut fx.index, &fx.libs)));
    let p = a.iter().find(|s| s.id == "ETK001").unwrap().path.clone();
    let c1 = cached_symbol(&mut fx.symbols, &p).unwrap();
    let c2 = cached_symbol(&mut fx.symbols, &p).unwrap();
    assert!(Rc::ptr_eq(&c1, &c2));
    assert!(cached_symbol(&mut fx.symbols, Path::new("/gibt/es/nicht.ewl")).is_none());
}

/// `get_page` names per wire what its conductor hangs on.
#[test]
fn get_page_says_what_each_wire_connects() {
    let mut fx = Fx::sample("at-ends", 101);
    let (v, _) = fx.ok("get_page", json!({}));
    let wires = v["wires"].as_array().unwrap();
    let ends = |w: &Value| w["ends"].as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect::<Vec<_>>());
    // the supply: terminal L1 to the motor protection switch
    assert!(wires.iter().any(|w| ends(w).is_some_and(|e| e.contains(&"-101X1:L1".to_string()) && e.contains(&"-101Q1:1".to_string()))), "{v}");
    // a bent conductor: each of its pieces names the same ends
    let mut seen: HashMap<Vec<String>, usize> = HashMap::new();
    for e in wires.iter().filter_map(ends) {
        *seen.entry(e).or_default() += 1;
    }
    assert!(seen.iter().any(|(e, n)| *n >= 2 && e.iter().any(|x| x.contains(':'))), "{seen:?}");
    // every wire of the circuit diagram names two ends
    assert!(wires.iter().filter(|w| w["ends"].is_null()).count() < wires.len() / 4, "{v}");
    assert!(wires.iter().filter_map(ends).all(|e| e.len() == 2 && e.iter().all(|x| !x.is_empty())));
}
