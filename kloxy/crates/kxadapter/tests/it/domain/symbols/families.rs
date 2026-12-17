//! Families among the base symbols.

use super::shipped_index;
use kxsdk::api::symbols::family::families;
use kxsdk::api::symbols::groups::Einordnung;

/// On the base symbols: the known families form, none grows unwieldy (skipped without `vendor/`).
#[test]
fn the_shipped_symbols_form_the_expected_families() {
    let idx = shipped_index();
    let ein = Einordnung::default();
    let fach: Vec<&str> = idx.iter().map(|s| ein.fach_of(s)).collect();
    let f = families(&idx, &ein, &fach);
    let fam = |id: &str| idx.iter().position(|s| s.id == id).and_then(|i| f[i].clone());
    let same = |a: &str, b: &str| fam(a).zip(fam(b)).is_some_and(|(x, y)| x.head == y.head);
    assert!(same("ETK001", "ETK003") && same("ETK001", "ETK002"), "Schütz -10/-01/-11");
    assert!(same("ETF005", "ETF009"), "LS 1L … 3LN");
    assert!(same("ETM005", "ETM006"), "Drehstrom-Motor 3~ / Y∆");
    assert!(!same("ETK001", "ETK004"), "Hilfsschütz ist eine eigene Familie");
    let max = f.iter().flatten().map(|m| m.count).max().unwrap_or(0);
    let n = f.iter().flatten().filter(|m| m.pos == 0).count();
    let inside = f.iter().flatten().count();
    if std::env::var_os("KLOXY_SHOW").is_some() {
        for (i, m) in f.iter().enumerate().filter_map(|(i, m)| m.as_ref().map(|m| (i, m))) {
            println!("{} | {} | {} | {}/{} | {}", m.title, m.label, idx[i].id, m.pos + 1, m.count, idx[i].group);
        }
    }
    // die grösste: 31 gleich benannte Verteildosen (Sicherheitstechnik), im Explorer eine Zeile statt 31
    assert!(max <= 40, "grösste Familie {max}");
    assert!(n > 40 && inside > 2 * n, "{n} Familien mit {inside} Symbolen");
}
