//! Reading tools: they fail politely without a document, and the symbol index is kept.

use super::fx::Fx;
use kxsdk::api::tools::{cached_symbol, sym_index};
use serde_json::json;
use std::path::Path;
use std::rc::Rc;

#[test]
fn without_document_everything_fails_politely() {
    let mut fx = Fx::new();
    assert_eq!(fx.err("list_pages", json!({})), "Kein Dokument geöffnet");
    assert_eq!(fx.err("get_page", json!({})), "Kein Dokument geöffnet");
    assert_eq!(fx.err("check_consistency", json!({})), "Kein Dokument geöffnet");
    assert_eq!(fx.err("add_junction", json!({"x": 10, "y": 10})), "Kein Dokument geöffnet");
    assert!(fx.proposal.is_none());
}

#[test]
fn unknown_tool_is_named() {
    let mut fx = Fx::new();
    assert_eq!(fx.err("frobnicate", json!({})), "Unbekanntes Werkzeug 'frobnicate'");
}

#[test]
fn symbol_index_follows_the_cache_until_it_is_reset() {
    let mut fx = Fx::new();
    let a = sym_index(&mut fx.index, &fx.libs, crate::read_symbol);
    let b = sym_index(&mut fx.index, &fx.libs, crate::read_symbol);
    assert!(Rc::ptr_eq(&a, &b));
    assert!(a.iter().any(|s| s.id == "ETK001" && s.group.starts_with("Elektrotechnik")));
    fx.index = None;
    assert!(!Rc::ptr_eq(&a, &sym_index(&mut fx.index, &fx.libs, crate::read_symbol)));
    let p = a.iter().find(|s| s.id == "ETK001").unwrap().path.clone();
    let c1 = cached_symbol(&mut fx.symbols, crate::read_symbol, &p).unwrap();
    let c2 = cached_symbol(&mut fx.symbols, crate::read_symbol, &p).unwrap();
    assert!(Rc::ptr_eq(&c1, &c2));
    assert!(cached_symbol(&mut fx.symbols, crate::read_symbol, Path::new("/gibt/es/nicht.ewl")).is_none());
}
