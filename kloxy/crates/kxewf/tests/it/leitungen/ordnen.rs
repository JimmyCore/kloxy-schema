//! "Leitungen ordnen": straighten, merge, remove doubles, fix dots.

use crate::common::*;
use kxewf::session::default_line_style;
use kxewf::session::Session;

fn open(name: &str) -> Option<(std::path::PathBuf, Session)> {
    let (base, dir) = setup(name)?;
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(11).unwrap();
    Some((base, s))
}

fn lines(s: &Session, page: i64) -> Vec<[f64; 4]> {
    let d = s.doc(page).unwrap();
    d.objects.iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line")).filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[2], v[3]]).collect()
}

fn dots(s: &Session, page: i64) -> Vec<[f64; 2]> {
    let d = s.doc(page).unwrap();
    d.objects.iter().filter(|o| o.raw_kind() == "Point").filter_map(|o| o.raw_nums("pt")).map(|v| [v[0], v[1]]).collect()
}

#[test]
fn crooked_run_becomes_straight_and_merged() {
    let (_b, mut s) = open("td_crooked").expect("Testprojekt oder Bibliothek fehlt");
    let st = default_line_style();
    // nearly horizontal, then a collinear continuation: a free wire
    let a = s.add_line(11, [2000.0, 700.0], [2050.0, 703.0], &st).unwrap();
    let b = s.add_line(11, [2050.0, 703.0], [2100.0, 703.0], &st).unwrap();
    let r = s.tidy_wires(11, Some(&[a, b]), 6.0);
    assert!(r.straightened >= 1, "{r:?}");
    assert_eq!(r.merged, 1, "{r:?}");
    let l = lines(&s, 11);
    assert!(l.iter().any(|x| (x[1] - x[3]).abs() < 0.01 && x[0].min(x[2]) == 2000.0 && x[0].max(x[2]) == 2100.0), "{:?}", &l[l.len() - 3..]);
}

#[test]
fn doubles_and_lonely_dots_go() {
    let (_b, mut s) = open("td_doubles").expect("Testprojekt oder Bibliothek fehlt");
    let st = default_line_style();
    let a = s.add_line(11, [2000.0, 760.0], [2100.0, 760.0], &st).unwrap();
    let b = s.add_line(11, [2100.0, 760.0], [2000.0, 760.0], &st).unwrap();
    s.add_point(11, [2050.0, 760.0]);
    let before = dots(&s, 11).len();
    let r = s.tidy_wires(11, Some(&[a, b]), 6.0);
    assert_eq!(r.removed, 1, "{r:?}");
    assert_eq!(r.dots_removed, 1, "{r:?}");
    assert_eq!(dots(&s, 11).len(), before - 1);
}

#[test]
fn missing_junction_dot_is_added() {
    let (_b, mut s) = open("td_tdot").expect("Testprojekt oder Bibliothek fehlt");
    let st = default_line_style();
    let a = s.add_line(11, [2000.0, 800.0], [2100.0, 800.0], &st).unwrap();
    let b = s.add_line(11, [2040.0, 800.0], [2040.0, 860.0], &st).unwrap();
    let r = s.tidy_wires(11, Some(&[a, b]), 6.0);
    assert_eq!(r.dots_added, 1, "{r:?}");
    assert!(dots(&s, 11).contains(&[2040.0, 800.0]));
}

#[test]
fn diagonal_wires_stay() {
    let (_b, mut s) = open("td_diag").expect("Testprojekt oder Bibliothek fehlt");
    let st = default_line_style();
    let a = s.add_line(11, [2000.0, 900.0], [2040.0, 940.0], &st).unwrap();
    let r = s.tidy_wires(11, Some(&[a]), 6.0);
    assert_eq!(r.straightened, 0);
    assert!(lines(&s, 11).contains(&[2000.0, 900.0, 2040.0, 940.0]));
}

#[test]
fn the_plan_reads_the_model_and_leaves_the_sheet_alone() {
    let (_b, mut s) = open("td_plan").expect("test data");
    let st = default_line_style();
    let a = s.add_line(11, [2000.0, 700.0], [2050.0, 703.0], &st).unwrap();
    let b = s.add_line(11, [2050.0, 703.0], [2100.0, 703.0], &st).unwrap();
    let before = lines(&s, 11);
    let model = s.model(11).unwrap();
    let plan = kxmodel::tidy::plan_tidy(&model, Some(&[a, b]), 6.0);
    assert!(plan.report.straightened >= 1 && plan.report.merged == 1, "{:?}", plan.report);
    assert_eq!(lines(&s, 11), before, "planning writes nothing");
    let done = s.tidy_wires(11, Some(&[a, b]), 6.0);
    assert_eq!(done, plan.report, "the session does what the plan says");
}
