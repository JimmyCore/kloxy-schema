//! The typicals as data.

use super::*;

#[test]
fn the_typical_is_data_that_fits_together() {
    // every part uses a company symbol with the ports the pipes ask for
    for t in all() {
        for p in &t.parts {
            assert!(company_symbol(p.symbol).is_some(), "{}", p.symbol);
        }
        for pipe in &t.pipes {
            for end in [pipe.from, pipe.to] {
                if let End::Port(key, k) = end {
                    let part = t.parts.iter().find(|p| p.key == key).unwrap_or_else(|| panic!("no part {key}"));
                    assert!(ports_of(part.symbol).len() > k, "{} has no port {k}", part.symbol);
                }
            }
            assert!(MediaTable::default().media.iter().any(|m| m.name == pipe.medium), "{}", pipe.medium);
        }
    }
}
