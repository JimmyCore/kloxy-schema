//! The own versions of base symbols in the company library.

use kxsdk::api::symbols::libs::own_versions;

/// On the base symbols: what the own electrical library replaces, and what stays.
#[test]
fn the_company_library_replaces_its_counterparts_among_the_shipped_symbols() {
    let lib = crate::domain::library();
    let dir = kxtest::Temp::new("symlibs");
    let fe = kxsdk::api::library::electrical::create_electro_library(dir.path(), kxadapter::ewf::write_library).unwrap();
    let idx = kxsdk::api::tools::build_sym_index(&[kxmodel::library::Library::open(&fe), lib], crate::domain::read_symbol);
    let mine: Vec<bool> = idx.iter().map(|s| s.path.starts_with(&fe)).collect();
    let v = own_versions(&idx, &mine);
    let by = |id: &str| idx.iter().position(|s| s.id == id).and_then(|i| v[i]).map(|j| idx[j].id.clone());
    for (base, own) in [("ETM005", "FEM001"), ("ETM019", "FEM001"), ("ETK001", "FEK001"), ("ETK003", "FEK002"), ("ETX001", "FEX001"), ("ETF007", "FEF002"), ("ET1001", "FE1001")] {
        assert_eq!(by(base).as_deref(), Some(own), "{base}");
    }
    for keep in ["ETK002", "ETF006", "ETK009", "ETK005", "ETM006", "ETM001"] {
        assert_eq!(by(keep), None, "{keep} hat keine eigene Fassung");
    }
    let n = v.iter().flatten().count();
    assert!((20..=60).contains(&n), "{n} doppelt");
}
