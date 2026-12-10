//! drawprobe <ewf>: which drawing details occur (temporary)
use kxewf::style::Attr;
use std::collections::BTreeMap;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = kxewf::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let pages: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    let mut add = |k: String| *m.entry(k).or_default() += 1;
    for p in &pages {
        if s.ensure_loaded(*p).is_err() {
            continue;
        }
        let d = s.doc(*p).unwrap();
        let groups = d.groups();
        for (i, o) in d.objects.iter().enumerate() {
            let g = if groups.iter().any(|(a, b)| *a <= i && i <= *b) { "dev" } else { "free" };
            let kind = o.raw_kind();
            let base = kxewf::style::base_kind(&kind).to_string();
            add(format!("kind {g} {base}"));
            let st = &o.style;
            if o.text().is_some_and(|t| !t.is_empty()) {
                if st.rotate() != 0.0 {
                    add(format!("text {g} rotate {}", st.rotate()));
                }
                if st.tline() != 1.0 {
                    add(format!("text {g} tline {}", st.tline()));
                }
                if st.tkern() != 0.0 {
                    add(format!("text {g} tkern {}", st.tkern()));
                }
                if let Some(r) = o.raw_nums("rect") {
                    if r.len() >= 4 && (r[2] < 0.0 || r[3] < 0.0) {
                        add(format!("text {g} negative box"));
                    }
                }
            }
            if let Some(f) = st.get(Attr::Fkind) {
                add(format!("fkind {g} {base} {}", f.trim()));
            }
            if base == "Arc" {
                add(format!("arc {g} ang {:?} arc {:?}", o.raw_int("ang"), o.raw_int("arc")));
            }
            if base == "Point" {
                add(format!("point lsize {}", st.lsize()));
            }
        }
    }
    for (k, v) in m {
        println!("{k:50} {v}");
    }
}
