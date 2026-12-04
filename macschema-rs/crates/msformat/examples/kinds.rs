//! kinds <ewf> <page>: object kinds of a page (count, locked?)
use msformat::session::Session;
use std::collections::BTreeMap;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = Session::open(std::path::Path::new(&a[1])).unwrap();
    let n: i64 = a[2].parse().unwrap();
    s.ensure_loaded(n).unwrap();
    let d = s.doc(n).unwrap();
    let groups = d.groups();
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    for (i, o) in d.objects.iter().enumerate() {
        let g = groups.iter().any(|(a, b)| *a <= i && i <= *b);
        *m.entry(format!("{}{}", o.raw_kind(), if g { " (Gerät)" } else { "" })).or_default() += 1;
    }
    for (k, v) in m {
        println!("{k:20} {v}");
    }
}
