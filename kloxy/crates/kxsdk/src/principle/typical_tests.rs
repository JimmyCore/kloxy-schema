//! The typicals as data.

use super::*;
use kxcatalog::Catalog;

#[test]
fn the_typical_is_data_that_fits_together() {
    // every part uses a company symbol with the ports the pipes ask for
    for t in all() {
        for p in symbol_parts(&t) {
            assert!(company_symbol(p.symbol).is_some(), "{}", p.symbol);
        }
        for pipe in &t.pipes {
            for end in [&pipe.from, &pipe.to] {
                if let PipeEnd::Port { part: key, port: k } = end {
                    let part = symbol_parts(&t).find(|p| p.key == key.as_str()).unwrap_or_else(|| panic!("no part {key}"));
                    assert!(ports_of(part.symbol).len() > *k, "{} has no port {k}", part.symbol);
                }
            }
            assert!(MediaTable::default().media.iter().any(|m| m.name == pipe.medium), "{}", pipe.medium);
        }
    }
}

#[test]
fn the_principle_typicals_are_catalog_entries_that_pass_the_check() {
    let cat = Catalog::open(std::path::Path::new("no such catalog folder"));
    for t in all() {
        let issues = cat.check_typical(&t);
        assert!(issues.iter().all(|i| i.severity != kxcatalog::Severity::Error), "{}: {issues:?}", t.name);
        // the entry survives being written and read like any catalog entry
        let text = serde_json::to_string(&t).unwrap();
        assert_eq!(serde_json::from_str::<Typical>(&text).unwrap(), t);
    }
    assert_eq!(aggregates_of(&heating_group_mixed()), [("RV".to_string(), "Mischventil".to_string()), ("PU".to_string(), "Heizgruppenpumpe".to_string())]);
}
