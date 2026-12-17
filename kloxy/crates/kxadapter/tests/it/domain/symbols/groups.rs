//! Discipline groups of the base symbols.

use super::shipped_index;
use kxsdk::api::symbols::groups::classify;
use kxsdk::api::tools::SymInfo;
use std::collections::BTreeMap;

/// The base symbols of EWF almost all land in a discipline group; «Weitere» stays small (skipped without `vendor/`).
#[test]
fn the_shipped_symbols_mostly_find_a_group() {
    let idx = shipped_index();
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for s in &idx {
        *count.entry(classify(s)).or_default() += 1;
    }
    let elektro: Vec<&SymInfo> = idx.iter().filter(|s| s.group.starts_with("Elektrotechnik")).collect();
    let rest = elektro.iter().filter(|s| classify(s) == "weitere").count();
    if std::env::var_os("KLOXY_SHOW").is_some() {
        println!("{count:#?}");
        for s in elektro.iter().filter(|s| classify(s) == "weitere").take(80) {
            println!("weitere: {} | {} | {} | {}", s.id, s.name, s.kind, s.group);
        }
        for f in ["antriebe", "schutz", "feld", "melder", "einspeisung", "verbraucher"] {
            for s in idx.iter().filter(|s| classify(s) == f).take(25) {
                println!("{f}: {} | {} | {} | {}", s.id, s.name, s.kind, s.group);
            }
        }
    }
    assert!(rest * 4 < elektro.len(), "{rest} von {} Elektro-Symbolen ohne Fachgruppe", elektro.len());
    let motors = idx.iter().filter(|s| s.group == "Elektrotechnik Motoren").collect::<Vec<_>>();
    assert!(!motors.is_empty() && motors.iter().all(|s| classify(s) == "antriebe"), "Motoren");
}
