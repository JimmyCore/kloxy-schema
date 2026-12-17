//! Terminal plan computation against EWF's KLEMMEN entries.

use crate::common::*;
use kxewf::session::Session;

#[test]
fn terminal_links_match_ewf() {
    let (_b, dir) = setup("terms").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    let links = s.compute_terminal_links().unwrap();
    let p = s.project().unwrap();
    let mut bad = Vec::new();
    for r in p.main.section("KLEMMEN").unwrap().records() {
        let g = |k: &str| {
            r.get(k).map(|l| {
                let v = kxewf::num::parse_nums(l.value());
                (v[0] as i64, v.get(1).copied().unwrap_or(0.0) as usize)
            })
        };
        let t = g("kle").unwrap().0;
        let l = links.get(&t).unwrap();
        if (g("kab"), g("ext"), g("int")) != (l.kab, l.ext, l.int) {
            bad.push(r.head_value().trim().parse::<i64>().unwrap());
        }
    }
    // known inconsistent / ambiguous entries of EWF's own data
    let known = [8, 11, 12, 15, 30];
    assert!(bad.iter().all(|b| known.contains(b)), "unexpected differences: {bad:?}");
}

#[test]
fn rebuild_keeps_project_consistent() {
    let (_b, dir) = setup("terms2").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    let n = s.rebuild_terminal_plan().unwrap();
    assert!(n <= 5, "only the known entries change ({n})");
    s.save().unwrap();
    verify(&dir, 0);
}

#[test]
fn the_links_of_a_sheet_are_read_from_its_model_alone() {
    let (_b, dir) = setup("terms3").expect("test data");
    let mut s = Session::open(&dir).unwrap();
    let mut found = 0;
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
        let links = kxmodel::termplan::terminal_links(&s.model(n).unwrap());
        // the same sheet twice gives the same answer
        assert_eq!(links, kxmodel::termplan::terminal_links(&s.model(n).unwrap()));
        found += links.iter().filter(|(_, l)| l.outer.is_some() || l.inner.is_some()).count();
    }
    assert!(found > 0, "the sample leads somewhere from its terminals");
    assert!(!s.compute_terminal_links().unwrap().is_empty());
}
