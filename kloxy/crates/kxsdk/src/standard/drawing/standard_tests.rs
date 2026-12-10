use super::check::ref_point;
use super::{apply_fixes, check, learn, standard_dir, Standard, StdFinding, StdFix, StdRule, FILE, TEXT_KINDS};
use crate::testutil;
use kxewf::session::Session;
use kxmodel::Class;

fn straight(a: [f64; 2], b: [f64; 2], _: bool) -> Vec<[f64; 2]> {
    vec![a, b]
}

fn open_all_a3(name: &str) -> (testutil::Scratch, Session) {
    load_all(testutil::setup_a3(name))
}

fn open_all_sample(name: &str) -> (testutil::Scratch, Session) {
    load_all(testutil::sample(name))
}

fn load_all((base, dir): (testutil::Scratch, std::path::PathBuf)) -> (testutil::Scratch, Session) {
    let mut s = Session::open(&dir).unwrap();
    for (n, _) in s.page_list() {
        s.ensure_loaded(n).unwrap();
    }
    (base, s)
}

#[test]
fn learned_standard_fixes_its_own_findings() {
    let (_b, mut s) = open_all_a3("std-learn");
    let std = learn(&Standard::default(), &s);
    assert_eq!(std.text("sAns").and_then(|t| t.size), Some(9.0));
    let f = check(&std, &s);
    assert!(f.iter().any(|x| x.rule == StdRule::Text && x.page == 11 && x.text.contains("Anschlüsse")), "{f:#?}");
    let fixes: Vec<StdFix> = f.iter().filter_map(|x| x.fix.clone()).collect();
    s.router = Some(std::sync::Arc::new(crate::wiring::follow::Straight));
    assert!(apply_fixes(&mut s, &fixes, false).unwrap() > 0);
    let again = check(&std, &s);
    assert!(again.iter().all(|x| x.rule != StdRule::Text), "{again:#?}");
    // die Datei bleibt lesbar und zeigt die neuen Grössen
    let dir = s.project().unwrap().dir.clone();
    s.save().unwrap();
    let mut s2 = Session::open(&dir).unwrap();
    s2.ensure_loaded(11).unwrap();
    assert!(check(&std, &s2).iter().all(|x| !(x.rule == StdRule::Text && x.page == 11)));
}

#[test]
fn device_off_grid_is_found_and_moved_back() {
    let (_b, mut s) = open_all_a3("std-grid");
    let std = Standard::default();
    assert!(check(&std, &s).iter().all(|x| x.rule != StdRule::Grid), "the original is on the grid");
    // ein Gerät auf Blatt 12 um 3 pt nach rechts schieben
    let m = s.model(12).unwrap();
    let d = m.devices.iter().find(|d| d.role == kxmodel::Role::Main && d.class != Class::Terminal && !d.class.is_reference() && ref_point(d).is_some()).unwrap();
    s.move_with_wires(12, &d.members, [3.0, 0.0], &straight, false);
    let f = check(&std, &s);
    let g: Vec<&StdFinding> = f.iter().filter(|x| x.rule == StdRule::Grid).collect();
    assert_eq!(g.len(), 1, "{f:#?}");
    assert!(g[0].text.starts_with("1 Geräte"));
    s.router = Some(std::sync::Arc::new(crate::wiring::follow::Straight));
    apply_fixes(&mut s, &[g[0].fix.clone().unwrap()], false).unwrap();
    assert!(check(&std, &s).iter().all(|x| x.rule != StdRule::Grid));
}

#[test]
fn wire_width_rule() {
    let (_b, s) = open_all_sample("std-wire");
    let std = Standard { wire_width: 2.0, check_texts: false, ..Default::default() };
    let f = check(&std, &s);
    assert!(f.iter().any(|x| x.rule == StdRule::Wire && x.text.contains("statt 2 pt")));
    // dünner als 1 pt wäre keine Leitung mehr: Regel greift dann nicht
    let thin = Standard { wire_width: 0.5, ..Default::default() };
    assert!(check(&thin, &s).iter().all(|x| x.rule != StdRule::Wire));
}

#[test]
fn save_versions_and_refuse_stale() {
    let dir = std::env::temp_dir().join(format!("sg-std-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(Standard::load(&dir).is_none());
    let mut a = Standard::default();
    assert_eq!(a.save_new_version(&dir, 0, "Erste Fassung", "2026-11-24").unwrap(), 1);
    let mut b = Standard::load(&dir).unwrap();
    b.grid = 5.0;
    assert_eq!(b.save_new_version(&dir, 1, "Raster 5", "2026-11-24").unwrap(), 2);
    // a hat Version 1 gelesen, inzwischen gibt es 2
    a.grid = 2.5;
    assert!(a.save_new_version(&dir, 1, "", "2026-11-24").is_err());
    let c = Standard::load(&dir).unwrap();
    assert_eq!((c.version, c.grid, c.log.len()), (2, 5.0, 2));
    assert_eq!(c.log[1].note, "Raster 5");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn older_file_gets_all_text_kinds() {
    let dir = std::env::temp_dir().join(format!("sg-std-old-{}", std::process::id()));
    std::fs::create_dir_all(standard_dir(&dir)).unwrap();
    std::fs::write(standard_dir(&dir).join(FILE), r#"{"version":3,"texts":[{"kind":"sKen","size":8}]}"#).unwrap();
    let s = Standard::load(&dir).unwrap();
    assert_eq!(s.version, 3);
    assert_eq!(s.text("sKen").unwrap().size, Some(8.0));
    assert_eq!(s.texts.len(), TEXT_KINDS.len());
    assert!(s.check_grid && s.grid == 10.0, "missing fields get defaults");
    let _ = std::fs::remove_dir_all(&dir);
}
