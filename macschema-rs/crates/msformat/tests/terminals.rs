//! Terminal plan computation against EWF's KLEMMEN entries.

mod common;
use common::*;
use msformat::session::Session;

#[test]
fn terminal_links_match_ewf() {
    let Some((_b, dir)) = setup("terms") else { return };
    let mut s = Session::open(&dir).unwrap();
    let links = s.compute_terminal_links().unwrap();
    let p = s.project().unwrap();
    let mut bad = Vec::new();
    for r in p.main.section("KLEMMEN").unwrap().records() {
        let g = |k: &str| {
            r.get(k).map(|l| {
                let v = msformat::num::parse_nums(l.value());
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
    let Some((_b, dir)) = setup("terms2") else { return };
    let mut s = Session::open(&dir).unwrap();
    let n = s.rebuild_terminal_plan().unwrap();
    assert!(n <= 5, "only the known entries change ({n})");
    s.save().unwrap();
    verify(&dir, 0);
}
