//! Compares computed terminal links with the KLEMMEN entries.
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let mut s = msformat::session::Session::open(std::path::Path::new(&dir)).unwrap();
    let links = s.compute_terminal_links().unwrap();
    let p = s.project().unwrap();
    let (mut ok, mut bad) = (0, 0);
    for r in p.main.section("KLEMMEN").unwrap().records() {
        let g = |k: &str| {
            r.get(k).map(|l| {
                let v = msformat::num::parse_nums(l.value());
                (v[0] as i64, v.get(1).copied().unwrap_or(0.0) as usize)
            })
        };
        let t = g("kle").unwrap().0;
        let l = links.get(&t);
        let have = (g("kab"), g("ext"), g("int"));
        let want = l.map(|l| (l.kab, l.ext, l.int));
        if Some(have) == want {
            ok += 1
        } else {
            bad += 1;
            println!("{} kle {t}: EWF kab/ext/int {:?}  berechnet {:?}", r.head_value(), have, want);
        }
    }
    println!("gleich {ok}, verschieden {bad}");
}
