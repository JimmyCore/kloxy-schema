use super::check::ref_point;
use super::{apply_looks_and_moves, check_pages, learn_models, standard_dir, PageInput, Standard, StdFinding, StdFix, StdRule, FILE, TEXT_KINDS};
use crate::testutil;
use kxewf::session::designation::Profile;
use kxewf::session::Session;
use kxmodel::{Class, Sheet};

/// The standard taken from the loaded sheets of an EWF session.
fn learn(base: &Standard, s: &Session) -> Standard {
    let sheets: Vec<(std::sync::Arc<Sheet>, bool)> = s.page_list().into_iter().filter_map(|(n, _)| Some((s.doc(n).and(s.model(n))?, s.is_principle_sheet(n)))).collect();
    learn_models(base, &sheets)
}

/// The findings over the loaded sheets and the tagging of an EWF session (without symbol style).
fn check(std: &Standard, s: &Session) -> Vec<StdFinding> {
    let sheets: Vec<(i64, std::sync::Arc<Sheet>)> = s.page_list().into_iter().filter_map(|(n, _)| s.doc(n).and(s.model(n)).map(|m| (n, m))).collect();
    let pages: Vec<PageInput> =
        sheets.iter().map(|(n, m)| PageInput { page: *n, sheet: m, outline: Box::new(|id| s.doc(*n).and_then(|d| d.obj(id)).and_then(|o| o.bbox())), principle: s.is_principle_sheet(*n) }).collect();
    let issues = if std.check_tags && s.project().is_some() { s.check_designations(std.profile()) } else { vec![] };
    check_pages(std, &pages, &s.devices(), &issues, &|_| vec![])
}

/// Carries out the looks, moves and the tag profile of `fixes` on an EWF session.
fn apply_fixes(s: &mut Session, fixes: &[StdFix], auto_dots: bool) -> std::io::Result<usize> {
    let plugged = s.router.is_none();
    if plugged {
        s.router = Some(std::sync::Arc::new(crate::wiring::follow::Routing));
    }
    let mut n = apply_looks_and_moves(s, fixes, auto_dots);
    if plugged {
        s.router = None;
    }
    if let Some(id) = fixes.iter().find_map(|f| if let StdFix::TagProfile(p) = f { Some(p.clone()) } else { None }) {
        n += s.apply_designation_profile(Profile::from_id(&id))?;
    }
    Ok(n)
}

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
