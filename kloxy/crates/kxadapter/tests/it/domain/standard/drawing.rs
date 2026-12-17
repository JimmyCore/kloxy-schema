//! The drawing standard learned from, checked on and applied to the sheets of an EWF project.

use crate::domain::{sample, Scratch};
use kxewf::session::Session;
use kxmodel::designation::Profile;
use kxmodel::{Class, Sheet};
use kxsdk::api::standard::drawing::{apply_looks_and_moves, check_pages, learn_models, PageInput, Standard, StdFinding, StdFix, StdRule};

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
        s.router = Some(std::sync::Arc::new(kxsdk::api::wiring::follow::Routing));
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

/// A router that lays following wires straight from the fixed end to the new place.
struct Straight;

impl kxmodel::edit::Router for Straight {
    fn follow<'a>(&'a self, _: &Sheet, _: &[kxmodel::ElementId], _: kxmodel::P, _: f64) -> kxmodel::edit::FollowFn<'a> {
        Box::new(|a, c, _| vec![a, c])
    }
}

fn straight(a: [f64; 2], b: [f64; 2], _: bool) -> Vec<[f64; 2]> {
    vec![a, b]
}

fn open_all_sample(name: &str) -> (Scratch, Session) {
    load_all(sample(name))
}

fn load_all((base, dir): (Scratch, std::path::PathBuf)) -> (Scratch, Session) {
    let mut s = Session::open(&dir).unwrap();
    for (n, _) in s.page_list() {
        s.ensure_loaded(n).unwrap();
    }
    (base, s)
}

#[test]
fn learned_standard_fixes_its_own_findings() {
    let (_b, mut s) = open_all_sample("std-learn");
    let std = learn(&Standard::default(), &s);
    assert_eq!(std.text("sAns").and_then(|t| t.size), Some(12.0));
    let pin = s.model(102).unwrap().devices.iter().flat_map(|d| &d.pins).next().expect("connection").id;
    s.set_obj_style(102, pin, kxewf::style::Attr::Tsize, "17");
    let f = check(&std, &s);
    assert!(f.iter().any(|x| x.rule == StdRule::Text && x.page == 102 && x.text.contains("Anschlüsse")), "{f:#?}");
    let fixes: Vec<StdFix> = f.iter().filter_map(|x| x.fix.clone()).collect();
    s.router = Some(std::sync::Arc::new(Straight));
    assert!(apply_fixes(&mut s, &fixes, false).unwrap() > 0);
    let again = check(&std, &s);
    assert!(again.iter().all(|x| x.rule != StdRule::Text), "{again:#?}");
    // die Datei bleibt lesbar und zeigt die neuen Grössen
    let dir = s.project().unwrap().dir.clone();
    s.save().unwrap();
    let mut s2 = Session::open(&dir).unwrap();
    s2.ensure_loaded(102).unwrap();
    assert!(check(&std, &s2).iter().all(|x| !(x.rule == StdRule::Text && x.page == 102)));
}

#[test]
fn device_off_grid_is_found_and_moved_back() {
    let (_b, mut s) = crate::domain::open_sample("std-grid");
    let std = Standard::default();
    s.router = Some(std::sync::Arc::new(Straight));
    let initial: Vec<_> = check(&std, &s).into_iter().filter(|x| x.rule == StdRule::Grid).filter_map(|x| x.fix).collect();
    apply_fixes(&mut s, &initial, false).unwrap();
    assert!(check(&std, &s).iter().all(|x| x.rule != StdRule::Grid), "the baseline is on the grid");
    // ein Gerät auf Blatt 102 um 3 pt nach rechts schieben
    let m = s.model(102).unwrap();
    let d = m.devices.iter().find(|d| d.role == kxmodel::Role::Main && d.class != Class::Terminal && !d.class.is_reference() && !d.pins.is_empty()).unwrap();
    s.move_with_wires(102, &d.members, [3.0, 0.0], &straight, false);
    let f = check(&std, &s);
    let g: Vec<&StdFinding> = f.iter().filter(|x| x.rule == StdRule::Grid).collect();
    assert_eq!(g.len(), 1, "{f:#?}");
    assert!(g[0].text.starts_with("1 Geräte"));
    s.router = Some(std::sync::Arc::new(Straight));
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
